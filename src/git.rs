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
    let path = PathBuf::from(
        command(Path::new("."), &["rev-parse", "--show-toplevel"])
            .context("Open a Git repository with a commit, or use archsh demo")?,
    );
    path.canonicalize()
        .context("Cannot locate the repository directory")
}
pub fn head(dir: &Path) -> Result<String> {
    command(dir, &["rev-parse", "--verify", "HEAD^{commit}"])
}
pub fn snapshot(repo: &Path, base: &str, paths: &[String]) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    let mut left = 96000usize;
    let planning = paths.is_empty();
    let mut args = vec!["ls-tree", "-rzl", base, "--"];
    args.extend(paths.iter().map(String::as_str));
    for line in command(repo, &args)?.split_terminator('\0') {
        let (meta, path) = line.split_once('\t').context("Invalid Git tree record")?;
        if !meta.starts_with("100")
            || !safe_path(path)
            || (!planning && !paths.iter().any(|p| p == path))
        {
            ensure!(
                planning,
                "Expected safe regular files in scope, found {path}"
            );
            continue;
        }
        let size = meta.split_whitespace().last().unwrap().parse::<usize>()?;
        if size > left || size > 32768 || files.len() >= 64 {
            ensure!(planning, "Input exceeds the worker file budget at {path}");
            continue;
        }
        let output = invoke(
            &mut git(repo, &["cat-file", "blob", &format!("{base}:{path}")]),
            b"",
            10,
            32768,
        )?;
        if let Ok(text) = String::from_utf8(output.stdout)
            && output.ok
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
    Ok(files)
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
        command(
            &self.dir,
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-write-fetch-head",
                "--",
                root.to_str().context("Non-UTF8 repo")?,
                &format!("{}:refs/archsh/base", r.plan.base),
            ],
        )?;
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
            command(&dir, &["add", "--", &e.path])?;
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
