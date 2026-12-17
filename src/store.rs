use crate::{model::*, options::Draft, state::*};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

pub fn home() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("ARCHSH_HOME") {
        let path = PathBuf::from(p);
        // The dashboard, its runner and the CLI can start in different folders.
        ensure!(path.is_absolute(), "ARCHSH_HOME must be an absolute path");
        return Ok(path);
    }
    Ok(
        PathBuf::from(std::env::var_os("HOME").context("HOME is unset")?)
            .join("Library/Application Support/architecture.sh"),
    )
}
pub fn private(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    ensure!(
        !dir.is_symlink() && dir.is_dir(),
        "State must be a private directory"
    );
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
pub struct Store {
    db: Connection,
    pub dir: PathBuf,
}
impl Store {
    pub fn version(&self) -> Result<u64> {
        Ok(self
            .db
            .query_row("PRAGMA data_version", [], |row| row.get(0))?)
    }
    pub fn open(root: &Path) -> Result<Self> {
        let dir = home()?
            .join("projects")
            .join(hash(root.as_os_str().as_encoded_bytes()));
        private(&dir)?;
        let db = Connection::open(dir.join("history.sqlite"))?;
        db.busy_timeout(Duration::from_secs(5))?;
        ensure!(
            db.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))? <= 1,
            "Newer database"
        );
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
            BEGIN IMMEDIATE;
            CREATE TABLE IF NOT EXISTS revisions(id TEXT,rev INTEGER,digest TEXT,state TEXT,updated INTEGER,PRIMARY KEY(id,rev));
            CREATE TABLE IF NOT EXISTS drafts(id TEXT PRIMARY KEY,state TEXT,updated INTEGER);
            CREATE TABLE IF NOT EXISTS messages(feature TEXT,rev INTEGER,id INTEGER,sender TEXT,recipient TEXT,thread INTEGER,ikey TEXT,record TEXT,PRIMARY KEY(feature,rev,id),UNIQUE(feature,rev,sender,ikey));
            PRAGMA user_version=1; COMMIT;")?;
        Ok(Self { db, dir })
    }
    pub fn list(&self) -> Result<Vec<(String, u32, String)>> {
        // Recent revisions, and always the current one of every feature. A
        // feature with many revisions must not push the others out of sight.
        // Options without a plan are listed as revision 0.
        let mut q=self.db.prepare("SELECT id,rev,name FROM (SELECT id,rev,json_extract(state,'$.plan.feature') AS name,updated,rowid AS n FROM revisions AS r WHERE rev=(SELECT MAX(rev) FROM revisions WHERE id=r.id) OR rowid IN (SELECT rowid FROM revisions ORDER BY updated DESC,rowid DESC LIMIT 100) UNION ALL SELECT id,0,json_extract(state,'$.feature'),updated,rowid FROM drafts WHERE id NOT IN (SELECT id FROM revisions)) ORDER BY updated DESC,n DESC")?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn load(&self, id: &str, rev: Option<u32>) -> Result<Run> {
        read(&self.db, id, rev)
    }
    /// The options of a request. They stay readable after a plan exists.
    pub fn draft(&self, id: &str) -> Result<Draft> {
        let sql = "SELECT state FROM drafts WHERE id=?";
        let row = self.db.query_row(sql, [id], |r| r.get::<_, String>(0));
        let state = row.optional()?.context("No options with this ID")?;
        let draft: Draft = serde_json::from_str(&state)?;
        draft.validate()?;
        ensure!(draft.id == id, "Options integrity check failed");
        Ok(draft)
    }
    pub fn save_draft(&mut self, draft: &Draft) -> Result<()> {
        draft.validate()?;
        let sql = "INSERT INTO drafts VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET state=excluded.state,updated=excluded.updated";
        let state = serde_json::to_string(draft)?;
        self.db.execute(sql, params![draft.id, state, now()])?;
        Ok(())
    }
    pub fn insert(&mut self, r: &Run) -> Result<()> {
        self.insert_after(r, None)
    }
    pub fn insert_after(&mut self, r: &Run, prior: Option<&Run>) -> Result<()> {
        r.plan.validate()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let latest: u32 = tx.query_row(
            "SELECT COALESCE(MAX(rev),0) FROM revisions WHERE id=?",
            [&r.id],
            |row| row.get(0),
        )?;
        ensure!(
            r.revision == latest + 1 && r.phase == Phase::Review && r.approval.is_empty(),
            "Stale or pre-approved revision"
        );
        if latest != 0 {
            let mut old = read(&tx, &r.id, None)?;
            if let Some(expected) = prior {
                ensure!(
                    old.phase == expected.phase && old.digest() == expected.digest(),
                    "Run changed while revising. Reopen the current plan."
                );
            }
            ensure!(
                !old.tasks.values().any(|t| t.status == Status::Running),
                "Pause and wait for active attempts"
            );
            if old.phase != Phase::Ready {
                old.phase = Phase::Cancelled;
            }
            old.event("Archived on replan");
            write(&tx, &old)?;
        }
        write(&tx, r)?;
        tx.commit()?;
        Ok(())
    }
    pub fn change<T>(
        &mut self,
        id: &str,
        rev: u32,
        f: impl FnOnce(&mut Run) -> Result<T>,
    ) -> Result<T> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut r = read(&tx, id, None)?;
        ensure!(r.revision == rev, "Archived revision");
        let digest = r.digest();
        let value = f(&mut r)?;
        ensure!(r.digest() == digest, "Edit requires a new revision");
        write(&tx, &r)?;
        tx.commit()?;
        Ok(value)
    }
    pub fn lock(&self, id: &str) -> Result<fs::File> {
        ensure!(crate::model::id(id), "Invalid ID");
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(format!("{id}.lock")))?;
        fs2::FileExt::try_lock_exclusive(&f).context("Feature already has a runner")?;
        Ok(f)
    }
}
fn read(db: &Connection, id: &str, rev: Option<u32>) -> Result<Run> {
    let (s,h):(String,String)=db.query_row("SELECT state,digest FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",params![id,rev],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.context("Unknown feature or revision")?;
    let run: Run = serde_json::from_str(&s)?;
    ensure!(
        run.digest() == h && run.id == id,
        "Revision integrity check failed"
    );
    Ok(run)
}
fn write(db: &Connection, r: &Run) -> Result<()> {
    db.execute("INSERT INTO revisions VALUES(?,?,?,?,?) ON CONFLICT(id,rev) DO UPDATE SET state=excluded.state,updated=excluded.updated",params![r.id,r.revision,r.digest(),serde_json::to_string(r)?,now()])?;
    for m in &r.messages {
        db.execute(
            "INSERT OR REPLACE INTO messages VALUES(?,?,?,?,?,?,?,?)",
            params![
                r.id,
                r.revision,
                m.id,
                m.from,
                m.request.to,
                m.thread,
                m.request.key,
                serde_json::to_string(m)?
            ],
        )?;
    }
    Ok(())
}
