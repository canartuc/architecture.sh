use super::{demo::*, model::*, options::Origin, state::*, store::*};
use anyhow::Result;
fn approved() -> Run {
    let mut r = sample().unwrap();
    r.approve(&r.digest()).unwrap();
    r
}
#[test]
fn first_slice() -> Result<()> {
    let mut r = sample()?;
    assert!(r.ready().is_empty());
    assert!(r.approve("stale").is_err());
    let old = r.digest();
    r.plan.proposal.jobs[1].cli = Cli::Codex;
    r.plan.sync();
    assert!(r.approve(&old).is_err());
    r.approve(&r.digest())?;
    step(&mut r)?;
    assert_eq!(
        r.tasks
            .values()
            .filter(|a| a.status == Status::Running)
            .count(),
        2
    );
    step(&mut r)?;
    step(&mut r)?;
    step(&mut r)?;
    assert!(step(&mut r).is_err());
    r.human("write", "main".into(), 3)?;
    for _ in 0..3 {
        step(&mut r)?;
    }
    assert_eq!(r.phase, Phase::Blocked);
    assert!(r.ready().is_empty());
    r.revision += 1;
    r.phase = Phase::Review;
    r.approve(&r.digest())?;
    step(&mut r)?;
    step(&mut r)?;
    assert_eq!(r.phase, Phase::Ready);
    Ok(())
}
#[test]
fn graph_and_template() -> Result<()> {
    let mut r = sample()?;
    r.plan.template = "{{{feature}}}".into();
    r.plan.feature = "{steps}".into();
    assert_eq!(r.plan.render()?, "{{steps}}");
    for t in ["{", "}", "{shell}"] {
        r.plan.template = t.into();
        assert!(r.plan.render().is_err());
    }
    for path in [
        "",
        ".git/config",
        "../foo",
        "/.env",
        "-x",
        "a//b",
        "a/../b",
        "x:config",
        "lib/secret.pem",
    ] {
        assert!(!safe_path(path));
    }
    let mut p = sample()?.plan;
    p.proposal.jobs[0].needs.push("audit".into());
    assert!(p.validate().is_err());
    p.proposal.jobs[0].needs.clear();
    p.proposal.jobs[0].paths = vec!["SUMMARY.md".into()];
    assert!(p.validate().is_err());
    p.proposal.jobs[0].paths = vec!["new.md".into()];
    p.proposal.jobs[1].id = "design".into();
    assert!(p.validate().is_err());
    Ok(())
}
#[test]
fn direct() -> Result<()> {
    let mut r = approved();
    let msg = send(
        "write",
        "k",
        Kind::Question,
        "Include headers?",
        "yes or no",
        0,
    );
    assert_eq!(r.send("assemble", msg.clone())?, 1);
    assert_eq!(r.send("assemble", msg.clone())?, 1);
    assert!(r.send("forged", msg).is_err());
    r.send(
        "write",
        send(
            "assemble",
            "loop",
            Kind::Question,
            "Need approval?",
            "approval",
            0,
        ),
    )?;
    assert_eq!(r.messages[1].escalated, 1);
    r.expire(now() + 4000);
    assert_eq!(r.messages[1].escalated, 2);
    r.send("write", send("assemble", "a", Kind::Answer, "Yes", "", 1))?;
    assert!(r.resolve("assemble", 1).is_err());
    r.ack("assemble", &[3]);
    r.resolve("assemble", 1)?;
    assert!(r.resolve("assemble", 1).is_err());
    assert!(
        r.send("write", send("bad", "no", Kind::Note, "ok", "", 0))
            .is_err()
    );
    assert_eq!(r.approval, r.digest());
    Ok(())
}
#[test]
fn transport_fixture() -> Result<()> {
    use std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
    };
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let mut db = Store::open(root)?;
    for (index, (a, b)) in [
        (Cli::Claude, Cli::Codex),
        (Cli::Codex, Cli::Claude),
        (Cli::Codex, Cli::Codex),
    ]
    .into_iter()
    .enumerate()
    {
        let mut r = sample()?;
        r.id = format!("pair{index}");
        r.plan.proposal.jobs[1].cli = a;
        r.plan.proposal.jobs[3].cli = b;
        r.plan.sync();
        db.insert(&r)?;
        assert!(super::transport::Endpoint::bind(root, &r, "write").is_err());
        db.change(&r.id, 1, |r| {
            r.approve(&r.digest())?;
            step(r)
        })?;
        let live = db.load(&r.id, None)?;
        let mut socket = super::transport::Endpoint::bind(root, &live, "assemble")?;
        let req = send(
            "write",
            "check",
            Kind::Question,
            "Should empty exports include headers?",
            "yes or no",
            0,
        );
        let rpc = |args: serde_json::Value| -> Result<serde_json::Value> {
            let mut s = UnixStream::connect(&socket.path)?;
            let request = serde_json::json!({"id":1,"method":"tools/call","params":{"name":"send","arguments":args}});
            writeln!(s, "{request}")?;
            let mut buf = String::new();
            s.read_to_string(&mut buf)?;
            Ok(serde_json::from_str(&buf)?)
        };
        let mut v = serde_json::to_value(req)?;
        assert!(rpc(v.clone())?.get("result").is_some());
        assert!(rpc(v.clone())?.get("result").is_some());
        v["sender"] = "architect".into();
        assert!(rpc(v)?.get("error").is_some());
        socket.shutdown();
        assert!(UnixStream::connect(&socket.path).is_err());
        let restarted = Store::open(root)?;
        let fresh = restarted.load(&r.id, None)?;
        assert_eq!(fresh.inbox("write").len(), 1);
        assert_eq!(fresh.messages[0].from, "assemble");
        assert_eq!(fresh.tasks["assemble"].status, Status::Waiting);
        assert_eq!(fresh.tasks["write"].status, Status::Running);
        let _lock = db.lock(&r.id)?;
        assert!(restarted.lock(&r.id).is_err());
        db.change(&r.id, 1, |r| {
            r.recover();
            Ok(())
        })?;
        assert_eq!(db.load(&r.id, None)?.tasks["write"].status, Status::Unknown);
        r.revision = 2;
        db.insert(&r)?;
        let update = |s: &mut Run| {
            s.event("Only on the latest revision");
            Ok(())
        };
        assert!(db.change(&r.id, 1, update).is_err());
        db.change(&r.id, 2, update)?;
        assert!(
            db.load(&r.id, None)?
                .events
                .last()
                .unwrap()
                .ends_with("Only on the latest revision")
        );
        assert!(db.load(&r.id, None)?.messages.is_empty());
    }
    Ok(())
}

#[test]
fn rejection_matrix() {
    fn reject(edit: impl FnOnce(&mut Plan)) {
        let mut p = sample().unwrap().plan;
        edit(&mut p);
        assert!(p.validate().is_err());
    }
    reject(|p| p.feature.clear());
    reject(|p| p.template.clear());
    reject(|p| p.template = "{feature} {feature".into());
    reject(|p| p.template = "a".repeat(32769));
    reject(|p| p.base = "HEAD".into());
    reject(|p| p.proposal.jobs.clear());
    reject(|p| p.proposal.plan = "api_key=example".into());
    reject(|p| p.max_messages = 0);
    reject(|p| p.proposal.jobs[2].needs.clear());
    reject(|p| p.proposal.jobs[2].paths = vec!["summary.md".into()]);
    // Two writers of one file are named, so the human can repair the plan.
    let mut twice = sample().unwrap().plan;
    twice.proposal.jobs[3].paths.push("summary.md".into());
    let error = twice.validate().unwrap_err().to_string();
    let jobs = "The jobs write and assemble both write there, and each file has one writer";
    assert_eq!(error, format!("Overlapping writes at summary.md. {jobs}"));
    reject(|p| p.proposal.jobs[3].references.push("SUMMARY.md".into()));
    reject(|p| p.proposal.parts[0].name.clear());
    reject(|p| p.proposal.parts[0].id = "architect".to_string());
    reject(|p| p.skills.clear());
    reject(|p| p.skills.get_mut("template").unwrap().clear());
    reject(|p| p.skills.get_mut("summary").unwrap()[0].text.clear());
    reject(|p| p.proposal.jobs[0].role.clear());
    reject(|p| p.proposal.jobs[0].paths[0] = "../outside".into());
    reject(|p| p.settings.get_mut("assemble").unwrap().cli = Cli::Claude);
    reject(|p| p.proposal.jobs[2].needs = vec!["write".into(), "write".into()]);
    reject(|p| p.proposal.jobs[2].needs = vec!["missing".into()]);
    reject(|p| p.proposal.edges[0].relation.clear());
    reject(|p| p.denied.push(["unknown".into(), "write".into()]));
    reject(|p| p.architect.effort = "xhigh".into());
    assert_eq!(Cli::Claude.other().other(), Cli::Claude);
    assert!(!public("secret=1234"));
    assert_eq!(flaw("secret=1234"), "a value that looks like a secret");
    assert!(flaw("a\tb").starts_with("a tab"));
    assert!(flaw("my private reasoning").starts_with("a marker"));
    assert_eq!(flaw("plain\ntext"), "");
    assert_eq!(clean("\x1b[0m\r\n"), "[0m\n");
    assert!(!public("private reasoning"));
}

#[test]
fn budget_and_identity() -> Result<()> {
    let mut r = approved();
    for _ in 0..310 {
        r.event("bounded");
    }
    assert_eq!(r.events.len(), 300);
    let digest = r.digest();
    assert!(r.reserve("design", "stale", "a").is_err());
    assert!(r.reserve("design", &digest, "a").is_err());
    r.pending.push("design".into());
    r.reserve(LEAD, &digest, "a")?;
    assert!(r.reserve(LEAD, &digest, "a").is_err());
    r.tasks.get_mut("write").unwrap().status = Status::Running;
    assert!(r.reserve("design", &digest, "a").is_err());
    r.tasks.get_mut("write").unwrap().status = Status::Pending;
    r.reserve("design", &digest, "a")?;
    assert!(r.reserve("inspect", &digest, "b").is_err());
    r.phase = Phase::Cancelled;
    r.block("missing", "late failure");
    assert_eq!(r.phase, Phase::Cancelled);
    let mut idle = sample()?;
    assert!(step(&mut idle).is_err());
    assert!(
        idle.send("write", send("design", "q", Kind::Note, "hi", "", 0))
            .is_err()
    );
    Ok(())
}

#[test]
fn an_artifact_names_a_file_that_each_assignment_can_read() -> Result<()> {
    let mut r = approved();
    let note = |to: &str, key: &str, path: &str| {
        let mut m = send(to, key, Kind::Note, "See the file", "", 0);
        m.artifacts.push(path.into());
        m
    };
    // The architect and the human have no file scope of their own. Only the
    // assignment in the exchange has to read the file.
    assert_eq!(r.send(LEAD, note("write", "a", "SUMMARY.md"))?, 1);
    assert_eq!(r.send("write", note(LEAD, "b", "SUMMARY.md"))?, 2);
    assert_eq!(r.send(HUMAN, note("write", "c", "SUMMARY.md"))?, 3);
    for (from, to, path) in [
        (LEAD, "write", "REVIEW.md"),
        ("write", LEAD, "REVIEW.md"),
        ("write", "assemble", "SUMMARY.md"),
        (LEAD, "write", "../SUMMARY.md"),
    ] {
        let err = r.send(from, note(to, "d", path)).unwrap_err();
        assert_eq!(err.to_string(), "Artifact is outside shared scope");
    }
    assert_eq!(r.messages.len(), 3);
    // A refused delivery names the route, so a wrong address shows.
    let lost = r.send("write", send("claude", "e", Kind::Note, "Hello", "", 0));
    assert_eq!(
        lost.unwrap_err().to_string(),
        "No approved route from write to claude"
    );
    Ok(())
}
#[test]
fn conversations_are_data() -> Result<()> {
    let mut r = approved();
    for body in [
        "",
        "\x1b[2J",
        "secret=1234",
        "<think>",
        "raw transcript",
        &"x".repeat(4097),
    ] {
        assert!(
            r.send("write", send("assemble", "q", Kind::Note, body, "", 0))
                .is_err()
        );
    }
    let mut f = send("write", "a", Kind::Finding, "See evidence", "", 0);
    f.artifacts.push("missing".into());
    assert!(r.send("assemble", f).is_err());
    let ask = send("write", "a", Kind::Question, "ask", "required", 0);
    assert_eq!(r.send("assemble", ask)?, 1);
    assert!(
        r.send("assemble", send("write", "a", Kind::Note, "other", "", 0))
            .is_err()
    );
    assert!(
        r.send(
            "assemble",
            send("write", "b", Kind::Question, "why", "blocking", 0)
        )
        .is_err()
    );
    assert!(
        r.send(
            "assemble",
            send("write", "c", Kind::Note, "why", "blocking", 0)
        )
        .is_err()
    );
    assert!(
        r.send(
            "design",
            send("assemble", "x", Kind::Answer, "forged", "", 1)
        )
        .is_err()
    );
    assert!(
        r.send(
            "design",
            send("assemble", "x", Kind::Answer, "orphan", "", 0)
        )
        .is_err()
    );
    for i in 0..7 {
        r.send(
            "write",
            send("assemble", &format!("k{i}"), Kind::Answer, "text", "", 1),
        )?;
    }
    assert_eq!(r.messages.len(), 7);
    assert_eq!(r.messages[0].escalated, 1);
    for _ in 0..3 {
        r.escalate(1);
    }
    assert_eq!(r.messages[0].escalated, 2);
    r.ack("assemble", &[2]);
    r.resolve("assemble", 1)?;
    assert!(
        r.send(
            "write",
            send("assemble", "late", Kind::Answer, "closed", "", 1)
        )
        .is_err()
    );
    let mut r = sample()?;
    r.plan.max_messages = 1;
    r.approve(&r.digest())?;
    r.human("design", "approved".into(), 0)?;
    assert!(r.human("design", "again".into(), 0).is_err());
    Ok(())
}

#[test]
fn actions_must_match_revision() -> Result<()> {
    use super::{engine::*, provider::*};
    let mut r = approved();
    for actions in [
        vec![],
        vec![Action {
            kind: ActionKind::Summarize,
            assignment: LEAD.into(),
            reason: "premature".into(),
        }],
        vec![Action {
            kind: ActionKind::Hold,
            assignment: "write".into(),
            reason: String::new(),
        }],
        vec![Action {
            kind: ActionKind::Hold,
            assignment: "absent".into(),
            reason: "Unknown assignment".into(),
        }],
    ] {
        assert!(
            apply_actions(
                &mut r,
                Coordination {
                    actions,
                    resolve: vec![],
                    messages: vec![]
                }
            )
            .is_err()
        );
    }
    apply_actions(
        &mut r,
        Coordination {
            resolve: vec![],
            actions: vec![Action {
                kind: ActionKind::RequestRevision,
                assignment: "write".into(),
                reason: "recheck".into(),
            }],
            messages: vec![send("design", "arch", Kind::Decision, "context", "", 0)],
        },
    )?;
    assert_eq!(r.phase, Phase::Paused);
    assert_eq!(r.inbox("design").len(), 1);
    assert!(
        apply_actions(
            &mut r,
            Coordination {
                resolve: vec![],
                actions: vec![],
                messages: vec![]
            }
        )
        .unwrap_err()
        .to_string()
        .contains("No longer active")
    );
    Ok(())
}

#[test]
fn integrity_and_rollback() -> Result<()> {
    use std::{fs, os::unix::fs::symlink};
    let root = tempfile::tempdir()?;
    let link = root.path().join("sym");
    symlink(root.path(), &link)?;
    assert!(private(&link).is_err());
    let mut db = Store::open(root.path())?;
    let mut r = sample()?;
    assert!(Run::new("../other".into(), 1, r.plan.clone()).is_err());
    assert!(db.lock("../other").is_err());
    db.insert(&r)?;
    assert!(db.insert(&r).is_err());
    assert!(
        db.change("demo", 1, |s| {
            s.plan.feature.clear();
            Ok(())
        })
        .is_err()
    );
    db.change("demo", 1, |s| {
        s.approve(&s.digest())?;
        step(s)
    })?;
    r.revision = 2;
    assert!(db.insert(&r).is_err());
    db.change("demo", 1, |s| {
        s.recover();
        s.phase = Phase::Ready;
        Ok(())
    })?;
    db.insert(&r)?;
    let dir = db.dir.clone();
    let sql = rusqlite::Connection::open(dir.join("history.sqlite"))?;
    sql.execute("UPDATE revisions SET digest='stale'", [])?;
    assert!(db.load("demo", None).is_err());
    sql.execute_batch("PRAGMA user_version=9;")?;
    assert!(Store::open(root.path()).is_err());
    assert!(fs::metadata(dir)?.is_dir());
    Ok(())
}

#[test]
fn limits_and_child_failures() -> Result<()> {
    use super::process::*;
    use std::process::Command;
    // A passed limit says so. A requested stop has its own message, which
    // the transitions suite checks with a signal.
    let late = invoke(Command::new("sleep").arg("3"), b"", 0, 16).err();
    assert_eq!(late.unwrap().to_string(), "Timed out after 0 s");
    assert!(invoke(Command::new("printf").arg("too long"), b"", 3, 2).is_err());
    assert!(run(&mut Command::new("false"), b"", 2).is_err());
    assert!(run(&mut Command::new("archsh-does-not-exist"), b"", 2).is_err());
    // Verbose diagnostics are cut short. They never fail a command that worked.
    let script = "yes | head -c 70000 >&2; echo done";
    let noisy = invoke(Command::new("sh").args(["-c", script]), b"", 10, 16)?;
    assert!(noisy.ok && noisy.stdout == b"done\n" && noisy.stderr.len() == 65536);
    Ok(())
}

#[test]
fn private_worktrees_keep_the_parent_object_format() -> Result<()> {
    use super::git::*;
    for (format, length) in [("sha1", 40), ("sha256", 64)] {
        let parent = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let root = parent.path();
        command(root, &["init", "-q", &format!("--object-format={format}")])?;
        command(root, &["commit", "-qm", "base", "--allow-empty"])?;
        let mut r = sample()?;
        r.plan.base = head(root)?;
        r.approve(&r.digest())?;
        assert_eq!(r.plan.base.len(), length);
        let repo = Repo::path(private.path(), &r);
        repo.init(root, &r)?;
        repo.init(root, &r)?;
        assert_eq!(
            command(&repo.dir, &["rev-parse", "--show-object-format"])?,
            format
        );
        let job = r.plan.job("design")?;
        let base = repo.prepare(&r, job)?;
        assert_eq!(base, r.plan.base);
        let edit = Edit {
            path: "template.md".into(),
            content: "# Brief\n".into(),
        };
        let (result, paths) = repo.apply(job, &base, &[edit])?;
        assert_eq!(paths, ["template.md"]);
        assert_eq!(result.len(), length);
        r.integrated = result;
        assert!(repo.diff(&r, None)?.contains("+# Brief"));
        assert_eq!(head(root)?, base);
        assert!(!root.join("template.md").exists());
    }
    Ok(())
}

#[test]
fn worktree_conflicts_and_quarantine() -> Result<()> {
    use super::{engine, git::*};
    use std::{fs, os::unix::fs::symlink};
    let temp = tempfile::tempdir()?;
    let parent = temp.path().join("parent");
    fs::create_dir(&parent)?;
    command(&parent, &["init", "-q"])?;
    fs::write(parent.join("doc.md"), "original\n")?;
    fs::write(parent.join("binary.dat"), [0, 1, 2])?;
    fs::write(parent.join("big.md"), "q".repeat(34_000))?;
    symlink("doc.md", parent.join("sym.md"))?;
    command(&parent, &["add", "."])?;
    command(&parent, &["commit", "-qm", "fixture"])?;
    let mut r = approved();
    let repo = Repo::path(temp.path(), &r);
    assert!(repo.init(&parent, &r).is_err());
    assert!(engine::preflight(&r, &parent).is_err());
    r.plan.base = head(&parent)?;
    r.approval = r.digest();
    let seen = survey(&parent, &r.plan.base, "")?;
    assert_eq!(seen.files.len(), 1);
    // A file that cannot be sent is still listed with its size.
    assert_eq!((seen.total, seen.paths["big.md"]), (3, 34_000));
    assert!(!seen.paths.contains_key("sym.md"));
    fs::write(parent.join("doc.md"), "local")?;
    repo.init(&parent, &r)?;
    assert!(repo.integrate(&r, &["write".into()]).is_err());
    for name in ["write", "assemble"] {
        let mut job = r.plan.job(name)?.clone();
        job.needs.clear();
        job.paths = vec!["doc.md".into(), "sym.md".into()];
        let rev = repo.prepare(&r, &job)?;
        assert!(repo.prepare(&r, &job).is_err());
        let edit = |p: &str, c: &str| Edit {
            path: p.into(),
            content: c.into(),
        };
        assert!(repo.apply(&job, &rev, &[]).is_err());
        assert!(repo.apply(&job, &rev, &[edit("sym.md", "unsafe")]).is_err());
        assert!(repo.apply(&job, &rev, &[edit("doc.md", "\0")]).is_err());
        assert!(
            repo.apply(&job, &rev, &[edit("doc.md", "original\n")])
                .is_err()
        );
        let (result, changed) = repo.apply(&job, &rev, &[edit("doc.md", &format!("{name}\n"))])?;
        assert_eq!(changed, ["doc.md"]);
        let t = r.tasks.get_mut(name).unwrap();
        t.source = rev.clone();
        t.result = result;
        t.status = Status::Passed;
        assert!(repo.apply(&job, &rev, &[]).is_err());
        assert!(repo.prepare(&r, &job).is_err());
        assert!(repo.diff(&r, Some(name))?.contains(name));
    }
    let conflict = repo
        .integrate(&r, &["write".into(), "assemble".into()])
        .unwrap_err();
    assert!(conflict.to_string().contains("doc.md"));
    assert_eq!(fs::read_to_string(parent.join("doc.md"))?, "local");
    Ok(())
}

#[test]
fn snapshot_requires_complete_text() -> Result<()> {
    use crate::git::*;
    use std::{
        fs,
        process::Command,
        time::{Duration, Instant},
    };
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    command(dir, &["init", "-q"])?;
    let tabs = "task-21\n\treturn 42\r\n";
    fs::write(dir.join("ok.txt"), tabs)?;
    fs::write(dir.join("blob"), [0, 1, 2])?;
    fs::write(dir.join("huge"), "a".repeat(34_000))?;
    fs::write(dir.join("conf.json"), r#"{"api_key": "do not log this"}"#)?;
    fs::write(dir.join("id_ed25519"), "private")?;
    command(dir, &["add", "."])?;
    command(dir, &["commit", "-qm", "fixture"])?;
    let base = head(dir)?;
    let preview = survey(dir, &base, "")?.files;
    assert_eq!(preview.len(), 1);
    assert_eq!(preview["ok.txt"], tabs);
    assert!(snapshot(dir, &base, &[])?.is_empty());
    for f in ["blob", "conf.json", "huge", "id_ed25519"] {
        assert!(snapshot(dir, &base, &[f.into()]).is_err());
    }
    assert!(snapshot(dir, &base, &["new.md".into()])?.is_empty());
    assert!(public("task-2026"));
    assert!(!public("sk-test-fixture"));
    assert!(!id("-flag"));
    let t = Instant::now();
    assert!(
        crate::process::invoke(Command::new("sh").args(["-c", "sleep 20 &"]), b"", 1, 16).is_err()
    );
    assert!(t.elapsed() < Duration::from_secs(5));
    Ok(())
}

#[test]
fn transaction_failures_preserve_history() -> Result<()> {
    use rusqlite::Connection;
    let temp = tempfile::tempdir()?;
    let mut store = Store::open(temp.path())?;
    let r = sample()?;
    store.insert(&r)?;
    let writer = Connection::open(store.dir.join("history.sqlite"))?;
    writer.execute_batch("CREATE TRIGGER reject_message BEFORE INSERT ON messages BEGIN SELECT RAISE(FAIL,'blocked insert'); END;")?;
    let result = store.change(&r.id, 1, |s| {
        s.approve(&s.digest())?;
        s.human("design", "hello".into(), 0)
    });
    assert!(result.is_err());
    let restored = store.load(&r.id, None)?;
    assert_eq!(restored.phase, Phase::Review);
    assert!(restored.messages.is_empty());
    writer.execute_batch("UPDATE revisions SET rev='invalid'")?;
    assert!(store.list().is_err());
    assert!(store.insert(&r).is_err());
    Ok(())
}

#[test]
fn the_architect_cannot_answer_for_the_human() -> Result<()> {
    let answer = |key: &str| send("assemble", key, Kind::Answer, "yes", "", 1);
    let mut r = approved();
    let ask = send(
        HUMAN,
        "ask",
        Kind::Question,
        "Drop the old export?",
        "yes or no",
        0,
    );
    r.send("assemble", ask)?;
    assert!(r.send(LEAD, answer("lead")).is_err());
    // Six automated replies escalate a thread, which must not hand it over.
    r.escalate(1);
    assert_eq!(r.messages[0].escalated, 1);
    assert!(r.send(LEAD, answer("lead")).is_err());
    assert!(r.needs_human(&r.messages[0]));
    r.send(HUMAN, answer("me"))?;
    assert!(!r.needs_human(&r.messages[0]));
    // A peer question is the architect's only while it is escalated to it.
    let mut r = approved();
    let ask = send(
        "write",
        "peer",
        Kind::Question,
        "Include headers?",
        "yes or no",
        0,
    );
    r.send("assemble", ask)?;
    assert!(r.send(LEAD, answer("early")).is_err());
    r.escalate(1);
    let mut later = r.clone();
    r.send(LEAD, answer("lead"))?;
    assert!(!r.needs_architect());
    later.escalate(1);
    assert!(later.needs_human(&later.messages[0]));
    assert!(later.send(LEAD, answer("late")).is_err());
    later.send(HUMAN, answer("me"))?;
    Ok(())
}
#[test]
fn a_hold_adds_no_pause_to_a_run_that_waits_for_the_human() -> Result<()> {
    use super::{engine::apply_actions, provider::*};
    let hold = || Coordination {
        actions: vec![Action {
            kind: ActionKind::Hold,
            assignment: "assemble".into(),
            reason: "It waits for a reply".into(),
        }],
        messages: vec![],
        resolve: vec![],
    };
    let mut r = approved();
    for task in r.tasks.values_mut() {
        task.status = Status::Passed;
    }
    // A question to a step that is done goes to the architect.
    let ask = send("write", "q", Kind::Question, "Headers?", "yes or no", 0);
    r.send("assemble", ask)?;
    assert!(r.needs_architect() && r.ready().is_empty());
    let mut busy = r.clone();
    // The architect holds, so the question goes on to the human. The run
    // waits for that answer already, and the human answers with no other key.
    apply_actions(&mut r, hold())?;
    assert_eq!((r.phase, r.messages[0].escalated), (Phase::Running, 2));
    assert!(r.needs_human(&r.messages[0]) && r.decision == "It waits for a reply");
    // With a step that can start, a hold is a pause as before.
    busy.tasks.get_mut("design").unwrap().status = Status::Pending;
    assert_eq!(busy.ready(), ["design"]);
    apply_actions(&mut busy, hold())?;
    assert_eq!(busy.phase, Phase::Paused);
    Ok(())
}

#[test]
fn check_questions_before_dispatch() -> Result<()> {
    use super::{engine::apply_actions, provider::*};
    let mut r = approved();
    let dispatch = Action {
        kind: ActionKind::Dispatch,
        assignment: "design".into(),
        reason: "Ready".into(),
    };
    let hold = Action {
        kind: ActionKind::Hold,
        ..dispatch.clone()
    };
    let actions = |a| Coordination {
        actions: a,
        messages: vec![],
        resolve: vec![],
    };
    assert!(apply_actions(&mut r, actions(vec![dispatch.clone(), hold])).is_err());
    r.pending.push("design".into());
    apply_actions(&mut r, actions(vec![dispatch]))?;
    assert_eq!(r.pending, ["design"]);
    r.tasks.get_mut("write").unwrap().status = Status::Passed;
    r.send(
        "assemble",
        send("write", "gone", Kind::Question, "owner?", "name", 0),
    )?;
    assert!(r.needs_architect());
    r.send(
        LEAD,
        send("assemble", "resolved", Kind::Answer, "Casey", "", 1),
    )?;
    r.review_escalations(&[1]);
    assert_eq!(r.messages[0].escalated, 1);
    assert!(!r.needs_architect());
    r.send(
        "design",
        send(LEAD, "arch", Kind::Question, "review?", "yes/no", 0),
    )?;
    r.expire(now() + 905);
    assert!(r.needs_human(r.messages.last().unwrap()));
    r.phase = Phase::Paused;
    r.awaken();
    assert_eq!(r.tasks["design"].status, Status::Waiting);
    let mut r = approved();
    r.send(
        LEAD,
        send("signoff", "status", Kind::Question, "work?", "name", 0),
    )?;
    assert_eq!(r.messages[0].escalated, 0);
    r.tasks.get_mut("signoff").unwrap().status = Status::Passed;
    r.expire(now());
    assert!(r.needs_human(&r.messages[0]));
    let mut limited = sample()?;
    limited
        .plan
        .denied
        .push(["write".into(), "assemble".into()]);
    limited.approve(&limited.digest())?;
    assert!(
        limited
            .send("write", send("assemble", "deny", Kind::Note, "hi", "", 0))
            .is_err()
    );
    assert!(limited.plan.route("assemble", "write"));
    let recipients = crate::transport::directory(&limited, "write");
    assert!(
        recipients
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["id"] != "assemble")
    );
    let lost: std::thread::Result<Result<()>> = Err(Box::new("panic"));
    assert!(
        crate::process::joined(lost, "Worker")
            .unwrap_err()
            .to_string()
            .contains("Worker interrupted")
    );
    Ok(())
}

#[test]
fn integration_keeps_fast_forwards_and_duplicate_tips() -> Result<()> {
    use crate::git::*;
    let root = tempfile::tempdir()?;
    let parent = root.path().join("parent");
    std::fs::create_dir(&parent)?;
    command(&parent, &["init", "-q"])?;
    let mut r = approved();
    for key in ["baseline", "design", "write"] {
        command(&parent, &["commit", "--allow-empty", "-qm", key])?;
        let rev = head(&parent)?;
        if key == "baseline" {
            r.plan.base = rev;
        } else {
            let t = r.tasks.get_mut(key).unwrap();
            t.result = rev;
            t.status = Status::Passed;
        }
    }
    let repo = Repo {
        dir: parent.clone(),
    };
    let names = vec!["design".into(), "write".into()];
    assert_eq!(repo.integrate(&r, &names)?, head(&parent)?);
    let first = r.tasks["design"].result.clone();
    r.tasks.get_mut("design").unwrap().result = head(&parent)?;
    assert_eq!(repo.integrate(&r, &names)?, head(&parent)?);
    r.tasks.get_mut("write").unwrap().result = first;
    assert_eq!(repo.integrate(&r, &names)?, head(&parent)?);
    let broken = Repo::path(root.path(), &r);
    r.plan.base = head(&parent)?;
    std::fs::create_dir_all(&broken.dir)?;
    std::fs::write(broken.dir.join("HEAD"), "broken")?;
    assert!(broken.init(&parent, &r).is_err());
    Ok(())
}

#[test]
fn revision_preserves_human_choices_by_id() -> Result<()> {
    let mut before = sample()?.plan;
    before.template = "# {feature}".into();
    before.skills.get_mut("template").unwrap()[0].enabled = false;
    before.denied.push(["write".into(), "audit".into()]);
    before.max_turns = 20;
    before.max_messages = 11;
    before.settings.get_mut("write").unwrap().model = "previous".into();
    let mut after = sample()?.plan;
    after.proposal.jobs[1].cli = Cli::Codex;
    after.proposal.parts[0].id = "replacement".into();
    after.proposal.jobs[0].part = "replacement".into();
    after.proposal.edges[0].from = "replacement".into();
    after.sync();
    // A revision by the architect keeps the architecture that the human chose.
    before.option = Some(crate::options::sample()?.choices.get("A")?.clone());
    assert!(after.option.is_none());
    after.inherit_preferences(&before);
    after.validate()?;
    assert_eq!(after.option, before.option);
    assert_eq!(after.max_turns, 20);
    assert_eq!(after.max_messages, 11);
    assert_eq!(after.template, "# {feature}");
    assert_eq!(after.settings["write"].model, "default");
    assert_eq!(after.denied, before.denied);
    assert!(after.skills["replacement"][0].enabled);
    Ok(())
}

#[test]
fn turn_budget_fits_the_plan() -> Result<()> {
    assert_eq!(default_turns(6), 48);
    assert_eq!(default_turns(30), 90);
    assert_eq!(default_turns(usize::MAX), 256);
    // Six assignments, the longest chain has five, then one summary.
    let mut small = sample()?.plan;
    small.max_turns = 11;
    let refused = small.validate().unwrap_err().to_string();
    assert!(refused.contains("at least 12 turns"), "{refused}");
    small.max_turns = 12;
    small.validate()?;
    // A default follows the size of the plan. An explicit budget is kept.
    let mut next = sample()?.plan;
    next.max_turns = 90;
    next.inherit_preferences(&sample()?.plan);
    assert_eq!(next.max_turns, 90);
    next.inherit_preferences(&small);
    assert_eq!(next.max_turns, 12);
    // An explicit budget that no longer covers the plan gives way to its default.
    small.max_turns = 11;
    next.max_turns = 48;
    next.inherit_preferences(&small);
    assert_eq!(next.max_turns, 48);
    next.proposal.jobs[0].needs = vec!["signoff".into()];
    next.inherit_preferences(&small);
    assert!(next.validate().unwrap_err().to_string().contains("cycle"));
    Ok(())
}

#[test]
fn proposal_text_is_checked_as_written() -> Result<()> {
    for hidden in [
        "Define\tthe template",
        "Define \u{1b}[2J",
        "Define\u{e0041}",
    ] {
        let mut p = sample()?.plan;
        p.proposal.jobs[0].task = hidden.into();
        assert!(p.validate().is_err(), "{hidden:?}");
    }
    let mut p = sample()?.plan;
    p.proposal.questions = vec!["q".repeat(2048)];
    p.validate()?;
    p.proposal.questions = vec!["q".repeat(2049)];
    assert!(p.validate().is_err());
    assert_eq!(clean("a\u{e0041}\u{e0100}b"), "ab");
    assert!(!public("Approve\u{e0020}\u{e0041}"));
    assert_eq!(printable("-\tgo build\u{1b}"), "-    go build");
    Ok(())
}

#[test]
fn an_answer_read_without_resolving_reopens_the_question() -> Result<()> {
    let mut r = approved();
    let ask = send("write", "q", Kind::Question, "Headers?", "yes or no", 0);
    r.send("assemble", ask)?;
    r.send("write", send("assemble", "a", Kind::Answer, "Yes", "", 1))?;
    assert!(r.answered(1) && r.question(1).is_none());
    r.ack("assemble", &[2]);
    // The requester may acknowledge the answer before its turn ends.
    r.tasks.get_mut("assemble").unwrap().status = Status::Running;
    assert!(r.answered(1) && r.expired(now() + 905).is_empty());
    r.tasks.get_mut("assemble").unwrap().status = Status::Waiting;
    assert!(!r.answered(1));
    assert_eq!(r.question(1).unwrap().from, "assemble");
    assert_eq!(r.expired(now() + 905), [1]);
    // An answer to someone else in the thread does not answer the requester.
    r.send("write", send("assemble", "c", Kind::Note, "Which?", "", 1))?;
    r.escalate(1);
    r.send(LEAD, send("write", "l", Kind::Answer, "SUMMARY.md", "", 3))?;
    assert!(!r.answered(1));
    r.human("assemble", "Yes, always".into(), 1)?;
    assert!(r.answered(1));
    Ok(())
}

#[test]
fn a_step_that_waits_on_a_plain_question_waits_for_its_answer() -> Result<()> {
    let mut r = approved();
    // A step that sent no question has nothing to wait for. A note is none.
    assert!(!r.require("assemble"));
    r.send(
        "assemble",
        send("write", "n", Kind::Note, "Headers stay.", "", 0),
    )?;
    assert!(!r.require("assemble"));
    // Its newest question with no wanted answer becomes the one it waits for.
    r.send(
        "assemble",
        send("write", "q", Kind::Question, "Headers?", "", 0),
    )?;
    assert!(r.outstanding().next().is_none());
    assert!(r.require("assemble"));
    let q = r.question(2).unwrap();
    assert_eq!((q.request.required.as_str(), q.escalated), (ANY_ANSWER, 0));
    assert!(r.events.last().unwrap().ends_with("assemble repaired #2"));
    assert!(!r.require("assemble"));
    // A question to a step that cannot run goes to the architect at once.
    let mut r = approved();
    r.tasks.get_mut("write").unwrap().status = Status::Passed;
    r.send(
        "assemble",
        send("write", "q", Kind::Question, "Headers?", "", 0),
    )?;
    assert!(r.require("assemble"));
    assert_eq!(r.messages[0].escalated, 1);
    // A reply that says a sent message again, in other words, adds nothing.
    let again = send(
        "write",
        "q",
        Kind::Question,
        "Do the headers stay?",
        "yes or no",
        0,
    );
    r.post("assemble", vec![again]);
    assert!(r.messages.len() == 1 && r.messages[0].request.body == "Headers?");
    assert!(r.events.last().unwrap().ends_with("assemble repeated #1"));
    // The same message again is no repeat: it is the message that exists.
    let same = send("write", "q", Kind::Question, "Headers?", ANY_ANSWER, 0);
    let events = r.events.len();
    r.post("assemble", vec![same]);
    assert_eq!((r.messages.len(), r.events.len()), (1, events));
    // A step waits for one answer at a time. With no answer to its first
    // question, a second one goes out as a message that needs no answer.
    let second = send(
        LEAD,
        "q2",
        Kind::Question,
        "And the footers?",
        "yes or no",
        0,
    );
    r.post("assemble", vec![second.clone()]);
    assert_eq!(r.messages[1].request.required, "");
    assert!(
        r.events
            .iter()
            .any(|e| e.ends_with("assemble eased a message"))
    );
    // A note cannot make a step wait, so it loses its wanted answer too.
    let note = send("write", "n", Kind::Note, "Thanks.", "an answer", 0);
    r.post("design", vec![note]);
    assert_eq!(r.messages[2].request.required, "");
    assert!(
        r.events
            .last()
            .unwrap()
            .contains("Message #3 design → write")
    );
    // After an answer to the first question, the new question takes its place.
    r.send(
        LEAD,
        send("assemble", "a", Kind::Answer, "They stay.", "", 1),
    )?;
    r.ack("assemble", &[4]);
    let third = send(LEAD, "q3", Kind::Question, "And the title?", "a title", 0);
    r.post("assemble", vec![third]);
    assert!(r.messages[0].resolved && r.messages[4].request.required == "a title");
    assert_eq!(r.outstanding().map(|m| m.id).collect::<Vec<_>>(), [5]);
    // A message that cannot go out is left out, and the rest still counts.
    let lost = send("nobody", "x", Kind::Note, "Hello", "", 0);
    let kept = send("write", "y", Kind::Note, "Hello", "", 0);
    r.post("assemble", vec![lost, kept]);
    assert_eq!(r.messages.len(), 6);
    let said = "assemble lost a message · No approved route from assemble to nobody";
    assert!(r.events.iter().any(|e| e.ends_with(said)));
    let mut r = approved();
    r.tasks.get_mut("write").unwrap().status = Status::Passed;
    r.send(
        "assemble",
        send("write", "q", Kind::Question, "Headers?", "", 0),
    )?;
    assert!(r.require("assemble"));
    // A reply that closes a thread of another sender, or one with no
    // answer, keeps the thread open and says so.
    r.settle(LEAD, &[1]);
    r.settle("assemble", &[1, 7]);
    assert!(!r.messages[0].resolved);
    let kept: Vec<_> = (r.events.iter().rev().take(3).rev())
        .map(|event| event.split_once("  ").unwrap().1)
        .collect();
    assert_eq!(
        kept,
        ["architect kept #1", "assemble kept #1", "assemble kept #7"]
    );
    r.send(
        LEAD,
        send("assemble", "a", Kind::Answer, "They stay.", "", 1),
    )?;
    r.ack("assemble", &[2]);
    r.settle("assemble", &[1]);
    assert!(r.messages[0].resolved);
    // A question of an earlier turn stays as it is.
    let mut r = approved();
    r.send(
        "assemble",
        send("write", "q", Kind::Question, "Headers?", "", 0),
    )?;
    r.tasks.get_mut("assemble").unwrap().turns += 1;
    assert!(!r.require("assemble"));
    Ok(())
}

#[test]
fn pause_and_cancel_keep_their_meaning() -> Result<()> {
    // A turn that was running when the user paused may still report.
    let mut r = approved();
    r.phase = Phase::Paused;
    r.send(
        "write",
        send("assemble", "n", Kind::Note, "Heads up", "", 0),
    )?;
    assert!(r.human("write", "Continue first".into(), 0).is_err());
    r.phase = Phase::Blocked;
    let late = send("assemble", "m", Kind::Note, "Late", "", 0);
    assert!(r.send("write", late).is_err());
    // An interrupted turn does not turn a cancelled run into a blocked one.
    let mut r = approved();
    r.tasks.get_mut("design").unwrap().status = Status::Running;
    r.phase = Phase::Cancelled;
    r.recover();
    assert!(r.phase == Phase::Cancelled && r.tasks["design"].status == Status::Unknown);
    // The message budget never stops the human from answering a question.
    let mut r = sample()?;
    r.plan.max_messages = 1;
    r.approve(&r.digest())?;
    r.send(
        "write",
        send(HUMAN, "ask", Kind::Question, "Base?", "branch", 0),
    )?;
    assert!(r.human("write", "A note".into(), 0).is_err());
    r.human("write", "main".into(), 1)?;
    Ok(())
}

#[test]
fn quiet_coordination_is_allowed_when_nothing_is_ready() -> Result<()> {
    use super::{engine::apply_actions, provider::Coordination};
    let quiet = || Coordination {
        actions: vec![],
        messages: vec![],
        resolve: vec![],
    };
    let mut r = approved();
    assert!(apply_actions(&mut r, quiet()).is_err());
    r.tasks.get_mut("design").unwrap().status = Status::Waiting;
    apply_actions(&mut r, quiet())?;
    for task in r.tasks.values_mut() {
        task.status = Status::Passed;
    }
    assert!(apply_actions(&mut r, quiet()).is_err());
    Ok(())
}

#[test]
fn history_lists_every_feature() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut db = Store::open(temp.path())?;
    let first = sample()?;
    db.insert(&first)?;
    for rev in 1..=101 {
        db.insert(&Run::new("busy".into(), rev, first.plan.clone())?)?;
    }
    let list = db.list()?;
    assert_eq!(list.len(), 101);
    assert_eq!((list[0].0.as_str(), list[0].1), ("busy", 101));
    assert!(list.iter().any(|(id, rev, _)| id == "demo" && *rev == 1));
    Ok(())
}

#[test]
fn private_store_accepts_shallow_parents_and_ignored_paths() -> Result<()> {
    use super::git::*;
    use std::fs;
    let temp = tempfile::tempdir()?;
    let origin = temp.path().join("origin");
    fs::create_dir(&origin)?;
    command(&origin, &["init", "-q"])?;
    fs::write(origin.join(".gitignore"), "notes/\n")?;
    command(&origin, &["add", "."])?;
    command(&origin, &["commit", "-qm", "first"])?;
    command(&origin, &["commit", "-qm", "second", "--allow-empty"])?;
    // A shallow parent has no history below the approved commit.
    let url = format!("file://{}", origin.display());
    command(temp.path(), &["clone", "-q", "--depth=1", &url, "shallow"])?;
    let parent = temp.path().join("shallow");
    let mut r = sample()?;
    r.plan.base = head(&parent)?;
    r.approve(&r.digest())?;
    let repo = Repo::path(&temp.path().join("state"), &r);
    repo.init(&parent, &r)?;
    let count = command(&repo.dir, &["rev-list", "--count", "refs/archsh/base"])?;
    assert_eq!(count, "1");
    // The approved scope decides what is written, not an ignore rule.
    let mut job = r.plan.job("design")?.clone();
    job.paths = vec!["notes/design.md".into()];
    let base = repo.prepare(&r, &job)?;
    let edit = Edit {
        path: "notes/design.md".into(),
        content: "# Notes\n".into(),
    };
    assert_eq!(repo.apply(&job, &base, &[edit])?.1, ["notes/design.md"]);
    Ok(())
}

#[test]
fn planning_samples_awkward_trees() -> Result<()> {
    use crate::{git::*, process::invoke};
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    command(dir, &["init", "-q"])?;
    let store = |bytes: &[u8]| -> Result<String> {
        let mut cmd = git(dir, &["hash-object", "-w", "--stdin"]);
        Ok(
            String::from_utf8(invoke(&mut cmd, bytes, 10, 4096)?.stdout)?
                .trim()
                .to_owned(),
        )
    };
    let (text, binary) = (store(b"notes\n")?, store(&[0, 1, 2])?);
    // 130 binary files sort first, then a name that is not UTF-8, then text.
    let mut tree = vec![];
    for i in 0..130 {
        tree.extend(format!("100644 blob {binary}\tb{i:03}.bin\0").bytes());
    }
    tree.extend(format!("100644 blob {text}\tcaf").bytes());
    tree.extend(b"\xe9.txt\0");
    for i in 0..70 {
        tree.extend(format!("100644 blob {text}\tn{i:02}.md\0").bytes());
    }
    let made = invoke(&mut git(dir, &["mktree", "-z"]), &tree, 10, 4096)?;
    let tree = String::from_utf8(made.stdout)?;
    let commit = command(dir, &["commit-tree", tree.trim(), "-m", "sample"])?;
    let seen = survey(dir, &commit, "")?;
    assert_eq!(seen.files.len(), 64);
    assert_eq!(seen.files["n00.md"], "notes\n");
    // No job can receive a binary file, so the list offers only the text.
    let listed = (seen.total, seen.paths.len(), seen.withheld.len());
    assert_eq!(listed, (200, 70, 130));
    Ok(())
}

#[test]
fn planning_sees_the_whole_project() -> Result<()> {
    use crate::git::*;
    use std::fs;
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    command(dir, &["init", "-q"])?;
    for sub in ["a", "src/deep", "zz"] {
        fs::create_dir_all(dir.join(sub))?;
    }
    // The first directory alone would use up an alphabetical sample.
    for i in 0..5 {
        fs::write(dir.join(format!("a/big{i}.txt")), "x".repeat(30_000))?;
    }
    fs::write(dir.join("a/small.txt"), "small\n")?;
    fs::write(dir.join("README.md"), "# Sample\n")?;
    fs::write(dir.join("src/deep/target.rs"), "t".repeat(20_000))?;
    fs::write(dir.join("src/deep/other.rs"), "o".repeat(30_000))?;
    fs::write(dir.join("zz/last.txt"), "last\n")?;
    fs::write(dir.join("zz/more.txt"), "more of it\n")?;
    // No job can receive these two, so the list must not offer them.
    fs::write(dir.join("zz/key.txt"), "token = abcdef123456\n")?;
    fs::write(dir.join("zz/data.bin"), [0xff, 0xfe, 0x00])?;
    command(dir, &["add", "."])?;
    command(dir, &["commit", "-qm", "fixture"])?;
    let base = head(dir)?;
    let seen = survey(
        dir,
        &base,
        "Change a/big4.txt, src/deep/target.rs and zz/key.txt",
    )?;
    assert_eq!((seen.total, seen.paths.len()), (13, 11));
    assert_eq!(seen.withheld, ["zz/data.bin", "zz/key.txt"]);
    assert!(!seen.paths.contains_key("zz/key.txt") && !seen.files.contains_key("zz/key.txt"));
    assert_eq!(seen.paths["src/deep/other.rs"], 30_000);
    // The named files, the README, then every directory in turn.
    let sampled: Vec<_> = seen.files.keys().map(String::as_str).collect();
    let expected = [
        "README.md",
        "a/big0.txt",
        "a/big4.txt",
        "a/small.txt",
        "src/deep/target.rs",
        "zz/last.txt",
        "zz/more.txt",
    ];
    assert_eq!(sampled, expected);
    // Without its name, the last large file of a directory never gets a turn.
    let plain = survey(dir, &base, "Change something")?;
    assert!(!plain.files.contains_key("a/big4.txt"));
    assert!(plain.files.contains_key("src/deep/other.rs"));
    // A long list is cut off, and the count says so.
    for i in 0..1100 {
        fs::write(dir.join(format!("zz/{i:04}-{}.txt", "n".repeat(60))), "")?;
    }
    command(dir, &["add", "."])?;
    command(dir, &["commit", "-qm", "many"])?;
    let many = survey(dir, &head(dir)?, "")?;
    assert_eq!(many.total, 1113);
    assert!(many.paths.len() < 700 && many.paths.contains_key("README.md"));
    let dir = temp.path().join("short");
    fs::create_dir(&dir)?;
    command(&dir, &["init", "-q"])?;
    for i in 0..1100 {
        fs::write(dir.join(format!("f{i:04}")), "")?;
    }
    command(&dir, &["add", "."])?;
    command(&dir, &["commit", "-qm", "short names"])?;
    let short = survey(&dir, &head(&dir)?, "")?;
    assert_eq!((short.total, short.paths.len()), (1100, 1000));
    Ok(())
}

#[test]
fn options_wait_in_the_store_until_a_plan_takes_their_place() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut db = Store::open(temp.path())?;
    let mut draft = crate::options::sample()?;
    assert!(db.draft("demo").is_err());
    db.save_draft(&draft)?;
    assert_eq!(
        db.list()?,
        [("demo".into(), 0, "Markdown review brief".into())]
    );
    // A later save replaces the record.
    draft.select("C")?;
    db.save_draft(&draft)?;
    assert_eq!(db.draft("demo")?.selected, "C");
    let mut broken = draft.clone();
    broken.selected = "Z".into();
    assert!(db.save_draft(&broken).is_err());
    // A record under another name is not trusted.
    let other = serde_json::to_string(&draft)?;
    let raw = rusqlite::Connection::open(db.dir.join("history.sqlite"))?;
    raw.execute("INSERT INTO drafts VALUES('other',?,0)", [&other])?;
    let error = db.draft("other").unwrap_err().to_string();
    assert_eq!(error, "Options integrity check failed");
    raw.execute("DELETE FROM drafts WHERE id='other'", [])?;
    // The plan keeps the ID, and the list then shows the plan.
    let run = crate::engine::adopt(&mut db, draft.id.clone(), sample()?.plan)?;
    assert_eq!((run.id.as_str(), run.revision), ("demo", 1));
    assert_eq!(
        db.list()?,
        [("demo".into(), 1, "Markdown review brief".into())]
    );
    assert_eq!(db.draft("demo")?.selected, "C");
    assert!(crate::engine::adopt(&mut db, draft.id, sample()?.plan).is_err());
    Ok(())
}

#[test]
fn a_job_with_the_id_of_a_part_gets_an_id_of_its_own() -> Result<()> {
    let mut plan = sample()?.plan;
    let first = &plan.proposal.jobs[0];
    let (old, part) = (first.id.clone(), first.part.clone());
    // A small model names the job of a part after the part.
    let mut reply = plan.proposal.clone();
    reply.jobs[0].id = part.clone();
    let mut waiting = 0;
    for need in reply.jobs.iter_mut().flat_map(|j| &mut j.needs) {
        if *need == old {
            *need = part.clone();
            waiting += 1;
        }
    }
    assert!(waiting > 0);
    // The validator names the ID, for the human who writes a plan by hand.
    plan.proposal = reply.clone();
    let settings = plan.settings.remove(&old).unwrap();
    plan.settings.insert(part.clone(), settings.clone());
    let error = plan.validate().unwrap_err().to_string();
    assert!(error.starts_with(&format!("The ID {part} names two things. ")));
    // The app repairs the first plan of an architect. No other ID changes.
    let notes = reply.untangle();
    let new = format!("{part}-job");
    let why = format!("job {part} is now {new}, because a part has the ID {part}");
    assert_eq!(notes, [why]);
    assert_eq!(reply.jobs[0].id, new);
    let needs = || reply.jobs.iter().flat_map(|j| &j.needs);
    assert_eq!(needs().filter(|n| **n == new).count(), waiting);
    assert!(needs().all(|n| *n != part));
    assert_eq!(reply.jobs[1].id, sample()?.plan.proposal.jobs[1].id);
    plan.proposal = reply;
    plan.settings.remove(&part);
    plan.settings.insert(new, settings);
    plan.validate()?;
    Ok(())
}

#[test]
fn a_job_waits_for_the_writer_of_each_file_that_it_reads() -> Result<()> {
    let mut plan = sample()?.plan;
    assert!(plan.proposal.order().is_empty());
    // The architect forgot that the reviewer of a file waits for its writer.
    let mut reply = plan.proposal.clone();
    assert_eq!(reply.jobs[2].needs, ["write"]);
    reply.jobs[2].needs.clear();
    // A job that already waits for the writer of a file that it reads stays.
    reply.jobs[3].references.push("template.md".into());
    // A job that the writer waits for reads the file before the change.
    reply.jobs[0].references.push("REVIEW.md".into());
    let notes = reply.order();
    assert_eq!(
        notes,
        ["inspect waits for write, because it reads SUMMARY.md"]
    );
    assert_eq!(reply.jobs[2].needs, ["write"]);
    assert_eq!(reply.jobs[3].needs, plan.proposal.jobs[3].needs);
    // The review names what the app changed in the reply.
    plan.proposal = reply;
    plan.planned_with = Some(PlanningRecord {
        requested: plan.architect.clone(),
        reported: "model / low".into(),
        tokens: 1,
        session: String::new(),
        base: plan.base.clone(),
        repairs: notes,
    });
    let line = "\nChanged by the app · inspect waits for write, because it reads SUMMARY.md\n";
    assert!(plan.summary().contains(line));
    // Both orders are valid. Only a job with no order to the writer is not.
    plan.validate()?;
    plan.proposal.jobs[2].needs.clear();
    let error = plan.validate().unwrap_err().to_string();
    let rule = "Match the exact path and add a dependency.";
    let reader = "inspect needs write before reading SUMMARY.md.";
    assert_eq!(error, format!("{reader} {rule}"));
    plan.proposal.jobs[2].needs.push("write".into());
    // A plan with no repair is stored as before.
    plan.planned_with.as_mut().unwrap().repairs.clear();
    assert!(!serde_json::to_string(&plan)?.contains("repairs"));
    Ok(())
}

#[test]
fn a_job_gets_the_files_that_its_reply_means() -> Result<()> {
    let mut plan = sample()?.plan;
    // A plan with no defect stays as it is.
    assert!(plan.proposal.files().is_empty());
    // A small model lists a file that two writers only read in the paths of
    // both, and in their references. The file keeps its one writer.
    let mut reply = plan.proposal.clone();
    for n in [1, 3] {
        reply.jobs[n].paths.push("template.md".into());
        reply.jobs[n].references.push("template.md".into());
    }
    // It leaves the paths of a job that does not write empty.
    reply.jobs[2].references = std::mem::take(&mut reply.jobs[2].paths);
    reply.jobs[4].paths.clear();
    reply.jobs[4].needs.push("write".into());
    reply.jobs[5].paths.clear();
    let notes = reply.files();
    let both = "because its references name the same file";
    let waits = "because it names no file and waits for";
    assert_eq!(
        notes,
        [
            format!("write only reads template.md, {both}"),
            format!("assemble only reads template.md, {both}"),
            "inspect reads SUMMARY.md, because the reply names its files in references only".into(),
            format!("audit reads SUMMARY.md, REVIEW.md, {waits} inspect, assemble, write"),
            format!("signoff reads SUMMARY.md, REVIEW.md, {waits} audit"),
        ]
    );
    assert_eq!(reply.jobs[1].paths, ["SUMMARY.md"]);
    assert_eq!(reply.jobs[1].references, ["template.md"]);
    assert_eq!(reply.jobs[2].paths, ["SUMMARY.md"]);
    assert!(reply.jobs[2].references.is_empty());
    // A second pass finds nothing, and the plan is valid.
    assert!(reply.files().is_empty());
    plan.proposal = reply;
    plan.validate()?;
    // It names a new file in the outputs of its writer only. A job that
    // waits for that writer and names no file reads the new file.
    let mut reply = sample()?.plan.proposal;
    assert_eq!(reply.jobs[3].outputs, ["REVIEW.md"]);
    reply.jobs[3].paths.clear();
    reply.jobs[3].references.push("REVIEW.md".into());
    reply.jobs[2].paths.clear();
    reply.jobs[2].needs = vec!["assemble".into()];
    assert_eq!(
        reply.files(),
        [
            "assemble writes REVIEW.md, because the reply names its files in outputs only",
            "inspect reads REVIEW.md, because it names no file and waits for assemble",
        ]
    );
    assert_eq!(reply.jobs[3].paths, ["REVIEW.md"]);
    assert!(reply.jobs[3].references.is_empty());
    // Two writers of a file that neither names in its references stay, and
    // so does a writer that has no other file. The app cannot say which
    // job writes there, so the plan is refused with the names of both.
    let mut twice = sample()?.plan;
    twice.proposal.jobs[3].paths = vec!["SUMMARY.md".into()];
    twice.proposal.jobs[3].references = vec!["SUMMARY.md".into()];
    assert!(twice.proposal.files().is_empty());
    let error = twice.validate().unwrap_err().to_string();
    assert!(error.starts_with("Overlapping writes at SUMMARY.md. The jobs write and assemble"));
    // A job with no file and no job to wait for has no repair. The refusal
    // names the job and the rule, and so does the refusal of a path.
    let mut bare = sample()?.plan;
    bare.proposal.jobs[0].paths.clear();
    bare.proposal.jobs[0].outputs = vec!["A template".into()];
    assert!(bare.proposal.files().is_empty());
    let error = bare.validate().unwrap_err().to_string();
    let rule = "Each job needs one file or more in paths.";
    assert_eq!(error, format!("The job design names no file. {rule}"));
    bare.proposal.jobs[0].paths = vec!["src/".into()];
    let error = bare.validate().unwrap_err().to_string();
    let rule = "A path is a relative file path with letters, digits and . _ - @ + only, and with no protected name such as .git or .env.";
    assert_eq!(
        error,
        format!("The job design names the path \"src/\". {rule}")
    );
    Ok(())
}

#[test]
fn two_writers_of_one_file_become_one_job() -> Result<()> {
    let mut plan = sample()?.plan;
    assert!(plan.proposal.join().is_empty());
    let why = "because both write SUMMARY.md and a file has one writer";
    // Two parts of a high level share a file, and the architect gives each
    // a job that writes it. The first of two jobs with no order stays.
    let mut reply = plan.proposal.clone();
    reply.jobs[3].paths.push("SUMMARY.md".into());
    reply.jobs[3].references.push("template.md".into());
    let tasks = [reply.jobs[1].task.clone(), reply.jobs[3].task.clone()];
    let notes = reply.join();
    let work = "write also does the work of assemble for Brief assembly";
    assert_eq!(notes, [format!("{work}, {why}")]);
    let ids: Vec<_> = reply.jobs.iter().map(|j| j.id.as_str()).collect();
    assert_eq!(ids, ["design", "write", "inspect", "audit", "signoff"]);
    let job = &reply.jobs[1];
    assert_eq!(job.task, tasks.join(" "));
    assert_eq!(job.paths, ["SUMMARY.md", "REVIEW.md"]);
    assert_eq!(job.references, ["template.md"]);
    assert_eq!(job.outputs, ["SUMMARY.md", "REVIEW.md"]);
    assert_eq!(job.needs, ["design"]);
    // The job that waited for the other job waits for the job that stays.
    assert_eq!(reply.jobs[3].needs, ["inspect", "write"]);
    assert!(reply.join().is_empty());
    plan.proposal = reply;
    plan.settings.remove("assemble");
    plan.validate()?;
    // The review says that the part has no step, and the note says why.
    let line = "- Delivery / Brief assembly — Present the brief to its reviewer. · new · no step\n";
    assert!(plan.summary().contains(line));
    // The job that the other waits for stays, also when it is the later one.
    let mut reply = sample()?.plan.proposal;
    reply.jobs[3].paths.push("SUMMARY.md".into());
    reply.jobs[1].needs.push("assemble".into());
    let notes = reply.join();
    let work = "assemble also does the work of write for Change summary";
    assert_eq!(notes, [format!("{work}, {why}")]);
    let ids: Vec<_> = reply.jobs.iter().map(|j| j.id.as_str()).collect();
    assert_eq!(ids, ["design", "inspect", "assemble", "audit", "signoff"]);
    assert_eq!(reply.jobs[2].paths, ["REVIEW.md", "SUMMARY.md"]);
    assert_eq!(reply.jobs[2].needs, ["design"]);
    assert_eq!(reply.jobs[1].needs, ["assemble"]);
    assert_eq!(reply.jobs[3].needs, ["inspect", "assemble"]);
    // Two jobs of one part need no part name in the note.
    let mut reply = sample()?.plan.proposal;
    reply.jobs[2].writes = true;
    let notes = reply.join();
    assert_eq!(
        notes,
        [format!("write also does the work of inspect, {why}")]
    );
    assert_eq!(reply.jobs[3].needs, ["write", "assemble"]);
    // A job between the two would wait for itself, so the plan has no
    // repair. The refusal names the two writers.
    let mut twice = sample()?.plan;
    twice.proposal.jobs[3].paths.push("template.md".into());
    twice.proposal.jobs[3].needs = vec!["write".into()];
    assert!(twice.proposal.join().is_empty());
    let error = twice.validate().unwrap_err().to_string();
    assert!(error.starts_with("Overlapping writes at template.md. The jobs design and assemble"));
    Ok(())
}

#[test]
fn a_plan_names_how_it_differs_from_the_chosen_option() -> Result<()> {
    let choices = crate::options::sample()?.choices;
    let mut plan = sample()?.plan;
    // A plan without a choice is stored as before, so its digest is the same.
    assert!(!serde_json::to_string(&plan)?.contains("\"option\""));
    let before = sample()?.digest();
    assert!(plan.chosen().is_none());
    // A plan can differ from the option, which is a sketch. The review names
    // each part with no work and each part that the option does not have.
    plan.option = Some(choices.get("B")?.clone());
    plan.validate()?;
    let text = plan.summary();
    assert!(text.contains("\nParts with no work in this plan · Review brief, Brief review\n"));
    assert!(text.contains("\nParts that option B does not have · Brief template, "));
    // A plan holds the whole architecture of the chosen option. The app adds
    // a part and a relationship that the architect left out, and says so.
    let option = choices.get("A")?;
    let mut reply = sample()?.plan.proposal;
    assert!(reply.mark(Some(option)).is_empty());
    reply.parts.retain(|part| part.id != "snapshot");
    reply.edges.retain(|edge| edge.from != "snapshot");
    let notes = reply.mark(Some(option));
    let why = "is in the architecture, because the plan left it out";
    let part = format!("the part Git snapshot of option A {why}");
    let link = format!("the relationship Git snapshot → Change summary of option A {why}");
    assert_eq!(notes, [part, link]);
    assert!(reply.mark(Some(option)).is_empty());
    let added = reply.parts.last().unwrap();
    assert_eq!(
        (added.slice.as_str(), added.state),
        ("Option A", Some(Origin::Existing))
    );
    assert_eq!(
        added.purpose,
        "A part of option A that the plan did not name."
    );
    assert_eq!(reply.edges.last().unwrap().relation, "changes");
    // A repair never makes a plan larger than its limits. A plan that is
    // full gets no part, and no relationship of a part that it does not have.
    let mut full = sample()?.plan.proposal;
    full.parts.retain(|part| part.id != "snapshot");
    full.edges.retain(|edge| edge.from != "snapshot");
    let spare = full.parts[0].clone();
    for i in full.parts.len()..24 {
        full.parts.push(Part {
            id: format!("spare{i}"),
            ..spare.clone()
        });
    }
    assert!(full.mark(Some(option)).is_empty());
    assert_eq!((full.parts.len(), full.edges.len()), (24, 4));
    let mut wired = sample()?.plan.proposal;
    wired.edges.retain(|edge| edge.from != "snapshot");
    let spare = wired.edges[0].clone();
    wired.edges.resize(96, spare);
    assert!(wired.mark(Some(option)).is_empty());
    assert_eq!(wired.edges.len(), 96);
    // A reply with no state gets one from its steps: a part that a step
    // writes is changed, and each other part exists.
    let mut bare = sample()?.plan.proposal;
    bare.parts.iter_mut().for_each(|part| part.state = None);
    let notes = bare.mark(None);
    let said = "the architect gave no state for 5 of the parts, so the app set it from the steps";
    assert_eq!(notes, [said]);
    let states: Vec<_> = bare.parts.iter().map(|part| part.state.unwrap()).collect();
    let (old, new) = (Origin::Existing, Origin::Changed);
    assert_eq!(states, [new, new, new, old, old]);
    // A part that a step writes is not an existing part.
    bare.parts[0].state = Some(Origin::Existing);
    let notes = bare.mark(None);
    assert_eq!(
        notes,
        ["the part Brief template is changed, because a step writes in it"]
    );
    assert_eq!(bare.parts[0].state, Some(Origin::Changed));
    // A new part with no step stays, and the review says that it has none.
    // A part of an older plan has no state, and its line is as before.
    let mut idle = sample()?.plan;
    idle.proposal.jobs.retain(|job| job.part != "evidence");
    idle.proposal
        .jobs
        .iter_mut()
        .for_each(|job| job.needs.retain(|need| need != "audit"));
    idle.proposal.parts[0].state = None;
    idle.sync();
    idle.validate()?;
    let text = idle.summary();
    assert!(text.contains(
        "\n- Review / Evidence check — Verify links against the pinned revision. · new · no step\n"
    ));
    assert!(text.contains(
        "\n- Source / Git snapshot — Hold the pinned revision that the brief cites. · existing\n"
    ));
    assert!(text.contains(
        "\n- Design / Brief template — Define sections for evidence and pending checks.\n"
    ));
    assert_eq!(idle.proposal.steps("summary"), [2, 3]);
    assert!(idle.proposal.steps("evidence").is_empty());
    // A relationship with an ID that nobody knows refuses the plan.
    let mut loose = sample()?.plan;
    loose.proposal.edges.push(Edge {
        from: "ghost".into(),
        to: "template".into(),
        relation: "feeds".into(),
    });
    let error = loose.validate().unwrap_err().to_string();
    assert_eq!(error, "Unknown part ghost");
    // The plan of the sample works on each new part of option A, so the
    // review names no difference.
    plan.option = Some(choices.get("A")?.clone());
    plan.validate()?;
    let text = plan.summary();
    assert!(text.contains("\nArchitecture A · Template and checks · effort small\n"));
    assert!(text.contains("\nStack · Markdown, Git\nParts · 4 new · 1 existing\n"));
    assert!(!text.contains("Parts with no work") && !text.contains("does not have"));
    let run = Run::new("demo".into(), 1, plan.clone())?;
    assert_ne!(run.digest(), before);
    // The stored option is checked like every other part of a plan.
    let chosen = plan.option.as_mut().unwrap();
    chosen.risk = "The brief shows token=abcdef123456 to each reader.".into();
    let error = plan.validate().unwrap_err().to_string();
    assert_eq!(error, "Sensitive text in the chosen architecture");
    plan.option.as_mut().unwrap().risk = " ".into();
    assert!(plan.validate().is_err());
    Ok(())
}

#[test]
fn the_architect_gets_one_request_for_each_step_of_the_options() -> Result<()> {
    use crate::{git::*, provider::*};
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    command(dir, &["init", "-q"])?;
    std::fs::write(dir.join("README.md"), "# Sample\n")?;
    command(dir, &["add", "."])?;
    command(dir, &["commit", "-qm", "fixture"])?;
    let base = head(dir)?;
    let plan = planning_input("Add search", dir, &base)?;
    let options = options_input("Add search", dir, &base)?;
    assert_eq!(
        (&plan["mode"], &options["mode"]),
        (&"plan".into(), &"options".into())
    );
    let rules = options["instructions"].as_str().unwrap();
    for rule in [
        "Propose three different solution architectures",
        "Do not plan jobs.",
        "summary, 1 or 2 sentences",
        "Obey ASD-STE100 Simplified Technical English in all text.",
        "Use a maximum of 20 words in each sentence.",
        "Use the active voice and the simple present tense.",
    ] {
        assert!(rules.contains(rule), "{rule}");
    }
    assert_eq!(options["files"], plan["files"]);
    assert!(options_input(" ", dir, &base).is_err());
    // A prompt names the selected option. A refused prompt builds no request.
    let mut draft = crate::options::sample()?;
    draft.select("B")?;
    let change = change_input(options.clone(), &draft, "  Keep one file.  ")?;
    assert_eq!(change["selected"], "B");
    assert_eq!(change["change_request"], "Keep one file.");
    assert_eq!(change["options"]["options"][2]["name"], "Generated report");
    let rule = change["change_instructions"].as_str().unwrap();
    assert!(rule.contains("Change the selected option only."));
    assert!(change_input(options.clone(), &draft, " ").is_err());
    assert!(change_input(options, &draft, "Use token=abcdef123456").is_err());
    // A choice sends the option with the usual planning request.
    let choice = choice_input(plan.clone(), draft.current());
    assert_eq!(choice["architecture"]["id"], "B");
    assert_eq!(choice["instructions"], plan["instructions"]);
    let rule = choice["architecture_instructions"].as_str().unwrap();
    assert!(rule.contains("Return each part of it with the same ID, name and state"));
    assert!(rule.contains("Give each changed or new part a job that writes."));
    assert!(rule.contains("Add no other part and no stack item."));
    assert!(rule.contains("give one job to one of them, and that job does the work of both"));
    assert!(rule.contains("A job ID must differ from each part ID"));
    // The plan holds the architecture at a high level, so that it fits one
    // screen, and a review is a job and never a part.
    let rule = plan["instructions"].as_str().unwrap();
    assert!(rule.contains("Return 1 to 9 parts"));
    assert!(rule.contains("each existing component that those parts use"));
    assert!(
        rule.contains("never a task, so a review or a test is a job on the part that it checks")
    );
    assert!(rule.contains("a state: new, changed or existing"));
    Ok(())
}
