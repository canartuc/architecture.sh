use crate::{model::*, process::*, state::*};
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn git(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            c.env_remove(k);
        }
    }
    c.current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_AUTHOR_NAME", "archsh")
        .env("GIT_AUTHOR_EMAIL", "local@archsh.invalid")
        .env("GIT_COMMITTER_NAME", "archsh")
        .env("GIT_COMMITTER_EMAIL", "local@archsh.invalid")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.attributesFile=/dev/null",
        ])
        .args(args);
    c
}
pub fn command(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(run(&mut git(dir, args), b"", 60)?.trim_end().into())
}
pub fn root() -> Result<PathBuf> {
    let mut cmd = git(Path::new("."), &["rev-parse", "--show-toplevel"]);
    let out = run(&mut cmd, b"", 60)
        .context("Open a Git repository with a commit, or use archsh demo")?;
    // A directory name can end in whitespace. Remove only Git's own newline.
    PathBuf::from(out.strip_suffix('\n').unwrap_or(&out))
        .canonicalize()
        .context("Cannot locate the repository directory")
}
pub fn head(dir: &Path) -> Result<String> {
    command(dir, &["rev-parse", "--verify", "HEAD^{commit}"])
}
/// Committed blobs in request order, read by one Git process.
fn blobs(repo: &Path, base: &str, wanted: &[(&str, usize)]) -> Result<Vec<Vec<u8>>> {
    let request: String = wanted
        .iter()
        .map(|(p, _)| format!("{base}:{p}\n"))
        .collect();
    let cap = wanted.iter().map(|(_, size)| size + 128).sum();
    let out = invoke(
        &mut git(repo, &["cat-file", "--batch"]),
        request.as_bytes(),
        30,
        cap,
    )?;
    ensure!(out.ok, "Cannot read committed files");
    let mut rest = &out.stdout[..];
    let mut list = vec![];
    for _ in wanted {
        // Each record is "<object> blob <size>", the bytes, then a newline.
        let end = rest.iter().position(|b| *b == b'\n');
        let end = end.context("Incomplete Git object")?;
        let header = String::from_utf8_lossy(&rest[..end]);
        let size: usize = header.rsplit(' ').next().unwrap_or_default().parse()?;
        let body = rest.get(end + 1..end + 1 + size);
        list.push(body.context("Incomplete Git object")?.to_vec());
        rest = rest
            .get(end + 2 + size..)
            .context("Incomplete Git object")?;
    }
    Ok(list)
}
/// The entries of a commit, each as mode, type, object and size, a tab and
/// the path. A name that is not UTF-8 arrives as a lossy copy, which is never
/// a safe path.
fn entries(repo: &Path, base: &str, paths: &[String]) -> Result<String> {
    let mut args = vec!["ls-tree", "-rzl", base, "--"];
    args.extend(paths.iter().map(String::as_str));
    // A large tree is sampled for planning, never refused.
    let listing = invoke(&mut git(repo, &args), b"", 60, 64 << 20)?;
    ensure!(listing.ok, "Cannot list {base}: {}", listing.stderr);
    Ok(String::from_utf8_lossy(&listing.stdout).into_owned())
}
/// Read the candidates in order until 64 files or 96,000 bytes are used. A
/// worker needs every file complete. Planning skips what it cannot share.
fn contents(
    repo: &Path,
    base: &str,
    wanted: &[(&str, usize)],
    planning: bool,
) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    let mut left = 96000usize;
    // Read in batches so a tree full of small binary files costs a few Git
    // processes, not one for each file. Planning stops after a bounded sample.
    let mut batches = wanted.chunks(128).take(32);
    while files.len() < 64
        && let Some(batch) = batches.next()
    {
        for (&(path, size), blob) in batch.iter().zip(blobs(repo, base, batch)?) {
            if size > left || files.len() >= 64 {
                ensure!(planning, "Input exceeds the worker file budget at {path}");
                continue;
            }
            if let Ok(text) = String::from_utf8(blob)
                && shareable_file(&text)
            {
                left -= size;
                files.insert(path.into(), text);
            } else {
                ensure!(
                    planning,
                    "Cannot share binary, private or incomplete input at {path}"
                );
            }
        }
    }
    Ok(files)
}
/// The exact files of one assignment, complete and unmodified.
pub fn snapshot(repo: &Path, base: &str, paths: &[String]) -> Result<BTreeMap<String, String>> {
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let listing = entries(repo, base, paths)?;
    let mut wanted = vec![];
    for line in listing.split_terminator('\0') {
        let (meta, path) = line.split_once('\t').context("Invalid Git tree record")?;
        let scoped = meta.starts_with("100") && safe_path(path) && paths.iter().any(|p| p == path);
        ensure!(scoped, "Expected safe regular files in scope, found {path}");
        let size = meta.split_whitespace().last().unwrap().parse::<usize>()?;
        ensure!(
            size <= 32768,
            "Input exceeds the worker file budget at {path}"
        );
        wanted.push((path, size));
    }
    contents(repo, base, &wanted, false)
}
/// What planning sees of a commit.
pub struct Survey {
    /// Safe regular files with their sizes in bytes. A long list is cut off.
    /// A file in `withheld` is left out.
    pub paths: BTreeMap<String, usize>,
    /// Listed files of a size a job could read, whose content is not shared:
    /// binary data, a likely secret or a control character.
    pub withheld: Vec<String>,
    /// How many such files the commit has.
    pub total: usize,
    /// The contents of a sample.
    pub files: BTreeMap<String, String>,
}
/// List the committed files and sample their contents for the architect.
/// Files that the request names come first, then a README at the top. The
/// other files take turns by directory, smallest first, so one large file or
/// an early directory cannot use up the sample.
pub fn survey(repo: &Path, base: &str, feature: &str) -> Result<Survey> {
    let listing = entries(repo, base, &[])?;
    let mut all = vec![];
    for line in listing.split_terminator('\0') {
        let (meta, path) = line.split_once('\t').context("Invalid Git tree record")?;
        if meta.starts_with("100") && safe_path(path) {
            let size = meta.split_whitespace().last().unwrap().parse::<usize>()?;
            let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
            all.push((dir, size, path));
        }
    }
    all.sort_unstable();
    let mut turn = 0;
    let mut order = vec![];
    for (i, &(dir, size, path)) in all.iter().enumerate() {
        turn = if i > 0 && all[i - 1].0 == dir {
            turn + 1
        } else {
            0
        };
        let readme = dir.is_empty() && path.to_lowercase().starts_with("readme");
        let rank = if feature.contains(path) {
            0
        } else {
            2 - usize::from(readme)
        };
        order.push((rank, turn, path, size));
    }
    order.sort_unstable();
    let wanted: Vec<_> = order
        .iter()
        .filter(|entry| entry.3 <= 32768)
        .map(|entry| (entry.2, entry.3))
        .collect();
    let mut room = 48000usize;
    let listed = order.iter().take(1000).take_while(|entry| {
        room = room.saturating_sub(entry.2.len() + 8);
        room > 0
    });
    let mut paths: BTreeMap<String, usize> = listed.map(|e| (e.2.into(), e.3)).collect();
    // A plan must not depend on a file that no job can receive. Such a job
    // would stop only after approval, when its input is prepared.
    let small = paths.iter().filter(|(_, size)| **size <= 32768);
    let small: Vec<_> = small.map(|(path, size)| (path.as_str(), *size)).collect();
    let mut withheld = vec![];
    for batch in small.chunks(128) {
        for (&(path, _), blob) in batch.iter().zip(blobs(repo, base, batch)?) {
            if !String::from_utf8(blob).is_ok_and(|text| shareable_file(&text)) {
                withheld.push(path.to_owned());
            }
        }
    }
    paths.retain(|path, _| !withheld.contains(path));
    Ok(Survey {
        paths,
        withheld,
        total: order.len(),
        files: contents(repo, base, &wanted, true)?,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub path: String,
    pub content: String,
}
#[derive(Clone)]
pub struct Repo {
    pub dir: PathBuf,
}
impl Repo {
    pub fn path(state: &Path, r: &Run) -> Self {
        Self {
            dir: state.join(&r.id).join(r.revision.to_string()),
        }
    }
    pub fn init(&self, root: &Path, r: &Run) -> Result<()> {
        ensure!(
            head(root)? == r.plan.base,
            "Repository HEAD changed. Replan first."
        );
        fs::create_dir_all(&self.dir)?;
        if !self.dir.join("HEAD").exists() {
            // A fetch between stores with different object formats cannot
            // preserve the exact commit approved by the user.
            let format = command(root, &["rev-parse", "--show-object-format"])?;
            command(
                &self.dir,
                &[
                    "init",
                    "--bare",
                    "--quiet",
                    &format!("--object-format={format}"),
                ],
            )?;
        }
        // Only the approved commit is needed. A shallow copy also works when
        // the parent is itself a shallow or partial clone.
        command(
            &self.dir,
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-write-fetch-head",
                "--depth=1",
                "--",
                root.to_str().context("Non-UTF8 repo")?,
                &format!("{}:refs/archsh/base", r.plan.base),
            ],
        )?;
        let held = command(&self.dir, &["rev-parse", "--verify", "refs/archsh/base"])?;
        ensure!(held == r.plan.base, "The private store lacks the base");
        Ok(())
    }
    pub fn worktree(&self, key: &str) -> PathBuf {
        self.dir.join("runs").join(key)
    }
    pub fn integrate(&self, r: &Run, keys: &[String]) -> Result<String> {
        let mut rev = r.plan.base.clone();
        let mut sorted = keys.to_vec();
        sorted.sort();
        for key in sorted {
            let task = r.tasks.get(&key).context("Unknown predecessor")?;
            ensure!(
                task.status == Status::Passed && !task.result.is_empty(),
                "Unverified predecessor {key}"
            );
            let other = &task.result;
            if rev == *other {
                continue;
            }
            if rev == r.plan.base {
                rev = other.clone();
                continue;
            }
            if invoke(
                &mut git(&self.dir, &["merge-base", "--is-ancestor", other, &rev]),
                b"",
                20,
                4096,
            )?
            .ok
            {
                continue;
            }
            if invoke(
                &mut git(&self.dir, &["merge-base", "--is-ancestor", &rev, other]),
                b"",
                20,
                4096,
            )?
            .ok
            {
                rev = other.clone();
                continue;
            }
            let out = invoke(
                &mut git(
                    &self.dir,
                    &["merge-tree", "--write-tree", "--name-only", &rev, other],
                ),
                b"",
                30,
                65536,
            )?;
            let report = String::from_utf8(out.stdout)?;
            ensure!(
                out.ok,
                "Integration conflict: {} {}",
                clean(&report),
                out.stderr
            );
            let tree = report.lines().next().context("Missing tree")?;
            rev = command(
                &self.dir,
                &[
                    "commit-tree",
                    tree,
                    "-p",
                    &rev,
                    "-p",
                    other,
                    "-m",
                    "archsh integration",
                ],
            )?;
        }
        Ok(rev)
    }
    pub fn prepare(&self, r: &Run, j: &Job) -> Result<String> {
        let t = &r.tasks[&j.id];
        let path = self.worktree(&j.id);
        if !t.source.is_empty() {
            ensure!(
                head(&path)? == t.source && command(&path, &["status", "--porcelain"])?.is_empty(),
                "Worker checkout drift"
            );
            return Ok(t.source.clone());
        }
        let source = self.integrate(r, &j.needs)?;
        command(
            &self.dir,
            &[
                "worktree",
                "add",
                "--quiet",
                "--detach",
                path.to_str().context("Bad path")?,
                &source,
            ],
        )?;
        Ok(source)
    }
    pub fn apply(&self, j: &Job, source: &str, edits: &[Edit]) -> Result<(String, Vec<String>)> {
        let dir = self.worktree(&j.id);
        ensure!(
            head(&dir)? == source && command(&dir, &["status", "--porcelain"])?.is_empty(),
            "Worktree changed externally"
        );
        ensure!(
            j.writes == !edits.is_empty(),
            "Expected scoped edits for a writer and no edits for a reviewer"
        );
        let mut changed = vec![];
        for edit in edits {
            ensure!(
                safe_path(&edit.path)
                    && j.paths.contains(&edit.path)
                    && !changed.contains(&edit.path),
                "Out-of-scope edit: {}",
                edit.path
            );
            ensure!(
                edit.content.len() <= 32768 && shareable_file(&edit.content),
                "Oversized, private or binary edit"
            );
            let path = dir.join(&edit.path);
            ensure!(
                !path
                    .ancestors()
                    .take_while(|p| *p != dir)
                    .any(|p| p.is_symlink()),
                "Symlink in scope"
            );
            changed.push(edit.path.clone());
        }
        if edits.is_empty() {
            return Ok((source.into(), vec![]));
        }
        for e in edits {
            let path = dir.join(&e.path);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, e.content.as_bytes())?;
            // The approved scope decides what is written, not an ignore rule.
            command(&dir, &["add", "--force", "--", &e.path])?;
        }
        command(&dir, &["diff", "--cached", "--check"])?;
        let paths = command(&dir, &["diff", "--cached", "--name-only", "--no-renames"])?;
        ensure!(
            !paths.is_empty() && paths.lines().all(|p| changed.contains(&p.to_string())),
            "Missing or unexpected changes"
        );
        command(
            &dir,
            &["commit", "--quiet", "-m", &format!("archsh {}", j.id)],
        )?;
        Ok((head(&dir)?, paths.lines().map(String::from).collect()))
    }
    pub fn diff(&self, r: &Run, key: Option<&str>) -> Result<String> {
        let (a, b) = match key {
            Some(k) => {
                let t = r.tasks.get(k).context("Unknown job")?;
                (&t.source, &t.result)
            }
            None => (&r.plan.base, &r.integrated),
        };
        ensure!(!a.is_empty() && !b.is_empty(), "No verified diff yet");
        // A trailing space can be a patch context line. Do not trim it.
        let mut cmd = git(
            &self.dir,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--binary",
                a,
                b,
                "--",
            ],
        );
        run(&mut cmd, b"", 60)
    }
}
