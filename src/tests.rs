use super::{demo::*, model::*, state::*, store::*};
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
    assert!(invoke(Command::new("sleep").arg("3"), b"", 0, 16).is_err());
    assert!(invoke(Command::new("printf").arg("too long"), b"", 3, 2).is_err());
    assert!(run(&mut Command::new("false"), b"", 2).is_err());
    assert!(run(&mut Command::new("archsh-does-not-exist"), b"", 2).is_err());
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
    let files = snapshot(&parent, &r.plan.base, &[])?;
    assert_eq!(files.len(), 1);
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
    let preview = snapshot(dir, &base, &[])?;
    assert_eq!(preview.len(), 1);
    assert_eq!(preview["ok.txt"], tabs);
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
    before.max_turns = 10;
    before.max_messages = 11;
    before.settings.get_mut("write").unwrap().model = "previous".into();
    let mut after = sample()?.plan;
    after.proposal.jobs[1].cli = Cli::Codex;
    after.proposal.parts[0].id = "replacement".into();
    after.proposal.jobs[0].part = "replacement".into();
    after.proposal.edges[0].from = "replacement".into();
    after.sync();
    after.inherit_preferences(&before);
    after.validate()?;
    assert_eq!(after.max_turns, 10);
    assert_eq!(after.max_messages, 11);
    assert_eq!(after.template, "# {feature}");
    assert_eq!(after.settings["write"].model, "default");
    assert_eq!(after.denied, before.denied);
    assert!(after.skills["replacement"][0].enabled);
    Ok(())
}
