use super::*;
use crate::demo::sample;
use ratatui::backend::TestBackend;
fn ui() -> App {
    App::new(sample().unwrap(), None, None)
}
fn scene(app: &App, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| dashboard(f, app)).unwrap();
    let buffer = t.backend().buffer();
    (0..h)
        .map(|y| (0..w).map(|x| buffer[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}
fn press(a: &mut App, key: KeyCode) -> Result<()> {
    a.typing(KeyEvent::new(key, KeyModifiers::NONE))
}
#[test]
fn graphics_are_dynamic() {
    let mut a = ui();
    assert!(scene(&a, 64, 16).contains("Resize"));
    let p = &mut a.run.plan.proposal;
    for (from, to) in [
        ("template", "template"),
        ("template", "assembly"),
        ("assembly", "summary"),
        ("evidence", "template"),
    ] {
        p.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            relation: "related".into(),
        });
    }
    for (w, h) in [(80, 24), (120, 36), (180, 50)] {
        for sel in 0..=6 {
            a.sel = sel;
            a.view = View::Map;
            let frame = scene(&a, w, h);
            assert!(frame.contains("Brief assembly"));
            if sel > 0 {
                assert!(frame.contains('╔'));
                assert!(frame.contains('━') || frame.contains('┃'));
            }
            a.view = View::Order;
            assert!(scene(&a, w, h).contains(a.key()));
        }
    }
    a.sel = 0;
    a.run.plan.proposal.parts.truncate(1);
    a.run.plan.proposal.jobs.truncate(1);
    a.run.plan.proposal.edges.clear();
    a.view = View::Map;
    assert!(scene(&a, 120, 36).contains("Brief template"));
}
#[test]
fn compact_order_and_page_boundaries() -> Result<()> {
    let mut a = ui();
    a.view = View::Order;
    for (w, h) in [(80, 24), (120, 36), (180, 50)] {
        let frame = scene(&a, w, h);
        assert!(frame.contains("Prerequisite → dependent"));
        assert!(!frame.contains("Showing "));
        for job in &a.run.plan.proposal.jobs {
            assert!(frame.contains(&job.id), "{frame}");
        }
    }
    let mut plan = a.run.plan.clone();
    let mut extra = plan.proposal.jobs.last().unwrap().clone();
    extra.id = "followup".into();
    extra.needs = vec!["signoff".into()];
    plan.proposal.jobs.push(extra);
    plan.sync();
    a.run = Run::new("seven".into(), 1, plan)?;
    let first = scene(&a, 80, 24);
    assert!(first.contains("Showing 1–6 of 7"));
    a.sel = 7;
    let last = scene(&a, 80, 24);
    assert!(last.contains("Showing 7–7 of 7"));
    assert!(last.contains("followup"));
    assert!(last.contains('╔'));
    assert!(!scene(&a, 180, 50).contains("Showing "));
    Ok(())
}

#[test]
fn arrows_enter_skipped_columns_in_both_rows() {
    let mut a = ui();
    a.view = View::Order;
    let jobs = &mut a.run.plan.proposal.jobs;
    for j in jobs.iter_mut() {
        j.needs.clear();
    }
    jobs[2].needs = vec![jobs[0].id.clone()];
    jobs[5].needs = vec![jobs[3].id.clone()];
    let screen = scene(&a, 180, 50);
    let rows = screen.lines().collect::<Vec<_>>();
    for (arrow, target, delta) in [('▲', "inspect", -4), ('▼', "signoff", 2)] {
        let y = rows.iter().position(|row| row.contains(arrow)).unwrap();
        let x = rows[y].chars().position(|c| c == arrow).unwrap();
        let node = rows[y.checked_add_signed(delta).unwrap()];
        let title = node.chars().skip(x - 5).take(11).collect::<String>();
        assert!(title.contains(target), "{screen}");
    }
}

#[test]
fn approved_settings_are_frozen() -> Result<()> {
    let mut a = ui();
    a.sel = 1;
    a.change_view(View::Skills);
    assert!(a.edit_skill('d').is_err());
    assert_eq!(a.run.plan.skills["template"].len(), 2);
    a.change_view(View::Skills);
    assert!(a.view == View::Map);
    a.run.approve(&a.run.digest())?;
    let digest = a.run.digest();
    assert!(a.replace(a.run.plan.clone()).is_err());
    assert!(a.toggle('c').is_err());
    a.root = Some(".".into());
    assert!(a.step().is_err());
    assert_eq!(a.run.digest(), digest);
    Ok(())
}

#[test]
fn drafts_follow_selection() -> Result<()> {
    let mut a = ui();
    a.toggle('c')?;
    assert_eq!(a.settings().cli, Cli::Codex);
    // The key reports its result, whatever the detail pane has room for.
    assert!(a.note.starts_with("Codex / default / default · Revision "));
    a.input = Input::Prompt;
    a.entry = "message".into();
    press(&mut a, KeyCode::Backspace)?;
    press(&mut a, KeyCode::Esc)?;
    assert!(scene(&a, 120, 36).contains("Draft · messag"));
    a.input = Input::Prompt;
    press(&mut a, KeyCode::F(8))?;
    assert!(press(&mut a, KeyCode::Enter).is_err());
    a.entry = "yes".into();
    a.prompt()?;
    a.input = Input::Prompt;
    assert!(scene(&a, 120, 36).contains("You › yes"));
    press(&mut a, KeyCode::Down)?;
    assert!(!scene(&a, 120, 36).contains("You › yes"));
    press(&mut a, KeyCode::Up)?;
    a.input = Input::Approval;
    a.expected = a.run.digest();
    a.entry = "stale".into();
    assert!(a.prompt().is_err());
    press(&mut a, KeyCode::Esc)?;
    a.begin_revision(false)?;
    assert!(scene(&a, 120, 36).contains("Revise with AI"));
    a.entry = "Add details".into();
    assert!(a.prompt().is_err());
    press(&mut a, KeyCode::Esc)?;
    a.begin_revision(false)?;
    assert_eq!(a.entry, "Add details");
    let change = ChangeRequest::new(&a.entry, a.job())?;
    let candidate = crate::demo::suggestion(&a.run, change)?;
    assert!(candidate.plan.proposal.plan.contains("details"));
    assert_eq!(candidate.plan.feature, a.run.plan.feature);
    assert_eq!(candidate.revision, a.run.revision + 1);
    press(&mut a, KeyCode::Esc)?;
    assert!(a.run.approval.is_empty());
    a.run.approve(&a.run.digest())?;
    a.history(true)?;
    a.history(false)?;
    a.history(true)?;
    assert_eq!(a.run.demo_step, 1);
    Ok(())
}
#[test]
fn scopes_messages_and_skills() -> Result<()> {
    let mut a = ui();
    a.sel = 1;
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("custom.md");
    std::fs::write(&path, "Ask for evidence")?;
    a.entry = path.display().to_string();
    a.edit_skill('+')?;
    assert_eq!(a.run.plan.skills["template"].len(), 3);
    a.entry = "no such file".into();
    assert!(a.edit_skill('+').is_err());
    a.run.plan.proposal.jobs[1]
        .references
        .push("empty.csv".into());
    a.run.plan.proposal.jobs[3]
        .references
        .push("empty.csv".into());
    a.run.approve(&a.run.digest())?;
    let mut msg = crate::demo::send("write", "report", Kind::Decision, "Decision text", "", 0);
    msg.artifacts.push("empty.csv".into());
    a.run.send("assemble", msg)?;
    a.view = View::Messages;
    a.filter = "analysis".into();
    assert!(scene(&a, 120, 36).contains("Evidence ["));
    a.root = Some(temp.path().into());
    a.view = View::Brief;
    assert!(scene(&a, 120, 36).contains("Decision text"));
    Ok(())
}
#[test]
fn stale_ui_reload() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut a = ui();
    let mut db = Store::open(temp.path())?;
    db.insert(&a.run)?;
    a.root = Some(temp.path().into());
    a.db = Some(db);
    a.sel = 1;
    let mut fresh = a.run.clone();
    fresh.revision += 1;
    a.db.as_mut().unwrap().insert(&fresh)?;
    a.refresh()?;
    assert_eq!(a.sel, 0);
    a.input = Input::Prompt;
    a.entry = "change".into();
    assert!(a.prompt().is_err());
    a.run.approve(&a.run.digest())?;
    a.sel = 2;
    a.run.tasks.get_mut("write").unwrap().status = Status::Passed;
    assert!(a.prompt().is_err());
    Ok(())
}

#[test]
fn selection_safety_and_transient_input() -> Result<()> {
    let mut a = ui();
    a.sel = 1;
    a.view = View::Skills;
    a.entry = "Release It! = duplicate".into();
    assert!(a.edit_skill('+').is_err());
    assert_eq!(a.focus, 0);
    assert!(scene(&a, 120, 36).contains("Part skills"));
    a.input = Input::Prompt;
    press(&mut a, KeyCode::Up)?;
    assert_eq!(a.key(), LEAD);
    assert!(scene(&a, 120, 36).contains("Architect"));
    a.input = Input::Browse;
    a.entry = "free".into();
    a.prompt()?;
    a.run.approve(&a.run.digest())?;
    for (from, key) in [("design", "one"), ("write", "two")] {
        a.run.send(
            from,
            crate::demo::send(HUMAN, key, Kind::Question, "Which option?", "option", 0),
        )?;
    }
    a.switch(View::Questions);
    a.input = Input::Answer(2);
    a.entry = "draft".into();
    press(&mut a, KeyCode::Esc)?;
    assert_eq!(a.replies[&(1, 2)], "draft");
    a.input = Input::Answer(2);
    a.run.messages[0].resolved = true;
    a.entry = "option 2".into();
    assert!(scene(&a, 120, 36).contains("Reply to write"));
    a.prompt()?;
    assert_eq!(a.run.messages.last().unwrap().request.reply_to, 2);
    a.input = Input::Answer(1);
    a.entry = "too late".into();
    assert!(a.prompt().is_err());
    assert!(a.replies.is_empty());
    a.input = Input::Browse;
    assert!(super::draw::view(&a).is_empty());
    Ok(())
}

#[test]
fn diagram_uses_more_than_one_row() -> Result<()> {
    let mut a = ui();
    let p = &mut a.run.plan.proposal;
    p.jobs[2].needs.push("design".into());
    p.jobs[4].needs.push("write".into());
    p.parts[1].slice = p.parts[0].slice.clone();
    a.view = View::Order;
    assert!(scene(&a, 180, 50).contains("signoff"));
    let mut t = Terminal::new(TestBackend::new(1, 1))?;
    t.draw(|f| put(f, 2, 1, 1, "outside", normal()))?;
    Ok(())
}

#[test]
fn terminal_and_runner_boundaries() -> Result<()> {
    let mut bytes = Vec::new();
    screen_mode(&mut bytes, true)?;
    screen_mode(&mut bytes, false)?;
    assert!(bytes.windows(6).any(|s| s == b"?2004h"));
    assert!(bytes.windows(6).any(|s| s == b"?2004l"));
    assert!(screen_mode(&mut &mut [0u8; 0][..], true).is_err());
    assert!(screen_mode(&mut &mut [0u8; 0][..], false).is_err());
    let mut a = ui();
    a.history(false)?;
    a.start()?;
    let temp = tempfile::tempdir()?;
    a.root = Some(temp.path().join("missing"));
    assert!(a.start().is_err());
    let mut db = Store::open(temp.path())?;
    db.insert(&a.run)?;
    db.change("demo", 1, |r| {
        r.approve(&r.digest())?;
        r.send(
            "design",
            crate::demo::send(HUMAN, "title", Kind::Question, "Heading?", "title", 0),
        )?;
        Ok(())
    })?;
    let _runner = db.lock("demo")?;
    a.db = Some(db);
    a.refresh()?;
    a.input = Input::Answer(1);
    a.entry = "Report".into();
    a.prompt()?;
    assert_eq!(a.run.messages.len(), 2);
    assert_eq!(a.run.tasks["design"].status, Status::Pending);
    Ok(())
}

#[test]
fn idle_reconciliation_never_spawns_work() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(dir.path())?;
    let r = sample()?;
    store.insert(&r)?;
    store.change("demo", 1, |s| {
        s.approve(&s.digest())?;
        s.send(
            "write",
            crate::demo::send("assemble", "owner", Kind::Question, "owner?", "name", 0),
        )?;
        Ok(())
    })?;
    let mut app = App::new(r, Some(dir.path().into()), Some(store));
    let mut version = 0;
    assert!(app.poll_changes(&mut version, now())?);
    let at = app.run.messages[0].sent;
    assert!(!app.poll_changes(&mut version, at + 899)?);
    assert!(app.poll_changes(&mut version, at + 900)?);
    assert_eq!(app.run.messages[0].escalated, 1);
    assert!(app.poll_changes(&mut version, at + 1800)?);
    assert_eq!(app.questions().len(), 1);
    assert_eq!(app.run.turns, 0);
    assert!(!app.poll_changes(&mut version, at + 2200)?);
    // The local view can still show a pending timeout after a pause on this
    // connection. Re-read the phase inside the write transaction.
    let mut snapshot = app.run.clone();
    snapshot.messages[0].escalated = 0;
    app.db.as_mut().unwrap().change("demo", 1, |s| {
        s.phase = Phase::Paused;
        s.messages[0].escalated = 0;
        Ok(())
    })?;
    app.run = snapshot;
    assert!(app.poll_changes(&mut version, at + 2200)?);
    assert_eq!(app.run.phase, Phase::Paused);
    assert_eq!(app.run.messages[0].escalated, 0);
    Ok(())
}

#[test]
fn edit_unicode_and_scroll_per_agent() -> Result<()> {
    let mut a = ui();
    a.load_prompt();
    for token in ['文', 'ë', 'a'] {
        press(&mut a, KeyCode::Char(token))?;
    }
    press(&mut a, KeyCode::Home)?;
    press(&mut a, KeyCode::Backspace)?;
    assert_eq!((a.entry.as_str(), a.cursor()), ("文ëa", 0));
    // Control with E and A are End and Home on a keyboard without those keys.
    let control = |a: &mut App, c| a.typing(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    control(&mut a, 'e')?;
    assert_eq!(a.cursor(), a.entry.len());
    control(&mut a, 'a')?;
    assert_eq!((a.entry.as_str(), a.cursor()), ("文ëa", 0));
    press(&mut a, KeyCode::Right)?;
    press(&mut a, KeyCode::Delete)?;
    assert_eq!(a.entry, "文a");
    assert!(scene(&a, 80, 24).contains("文▏a") || scene(&a, 80, 24).contains("文 ▏a"));
    press(&mut a, KeyCode::Down)?;
    press(&mut a, KeyCode::Up)?;
    press(&mut a, KeyCode::Char('z'))?;
    assert_eq!(a.entry, "文za");
    press(&mut a, KeyCode::End)?;
    press(&mut a, KeyCode::Left)?;
    press(&mut a, KeyCode::Backspace)?;
    assert_eq!(a.entry, "文a");
    press(&mut a, KeyCode::Esc)?;
    for i in 0..103 {
        a.load_prompt();
        a.entry = format!("Message {i}");
        a.prompt()?;
    }
    a.load_prompt();
    assert_eq!(a.prompt_history().len(), 100);
    press(&mut a, KeyCode::PageUp)?;
    assert!(scene(&a, 120, 36).contains("You › Message 99"));
    press(&mut a, KeyCode::PageDown)?;
    assert!(scene(&a, 120, 36).contains("You › Message 102"));
    // Shift with an arrow reads the history. The arrow alone changes the agent.
    let shift = |a: &mut App, key| a.typing(KeyEvent::new(key, KeyModifiers::SHIFT));
    let agent = a.sel;
    shift(&mut a, KeyCode::Up)?;
    let view = scene(&a, 120, 36);
    assert!(view.contains("You › Message 99") && view.contains("Shift+↑/↓ history"));
    shift(&mut a, KeyCode::Down)?;
    assert!(scene(&a, 120, 36).contains("You › Message 102"));
    assert_eq!((a.sel, a.history_offset), (agent, 0));
    // In a field with no agent to change, the arrows scroll the text above.
    a.input = Input::Approval;
    a.expected = a.run.digest();
    press(&mut a, KeyCode::Down)?;
    assert_eq!(a.scroll, 3);
    assert!(scene(&a, 120, 36).contains("Esc cancel   ↑/↓ scroll"));
    press(&mut a, KeyCode::Up)?;
    assert_eq!(a.scroll, 0);
    a.input = Input::Prompt;
    a.entry = "z".repeat(4096);
    press(&mut a, KeyCode::Char('x'))?;
    assert_eq!(a.entry.len(), 4096);
    assert!(scene(&a, 80, 24).contains("zz▏"));
    a.root = Some(".".into());
    a.run.approve(&a.run.digest())?;
    a.run.human(LEAD, "Check the plan".into(), 0)?;
    a.run.send(
        LEAD,
        crate::demo::send(HUMAN, "q", Kind::Question, "When?", "time", 0),
    )?;
    assert!(a.prompt_history()[0].contains("queued"));
    assert!(a.prompt_history()[1].contains("architect"));
    a.run.messages[0].held = true;
    assert!(a.prompt_history()[0].contains("held"));
    a.run.messages[0].held = false;
    a.run.ack(LEAD, &[1]);
    assert!(a.prompt_history()[0].contains("delivered"));
    assert!(a.title().contains("queue"));
    Ok(())
}

#[test]
fn revision_payload_keeps_the_feature_and_scope_separate() -> Result<()> {
    let mut a = ui();
    a.sel = 2;
    let original = a.run.digest();
    let request = ChangeRequest::new("  Add a handoff  ", a.job())?;
    let payload = revision::payload(serde_json::json!({"feature": "original"}), &a.run, &request);
    assert_eq!(payload["feature"], "original");
    assert_eq!(payload["change_request"]["text"], "Add a handoff");
    assert_eq!(payload["change_request"]["part"], "summary");
    assert_eq!(payload["change_request"]["assignment"], "write");
    assert_eq!(payload["previous_proposal"]["jobs"][1]["id"], "write");
    assert!(payload.get("skills").is_none());
    assert!(ChangeRequest::new("api_key=bad", None).is_err());
    assert!(ChangeRequest::new(&"a".repeat(4097), None).is_err());
    assert!(ChangeRequest::new("   ", None).is_err());
    let mut invalid = a.run.plan.clone();
    let mut tampered = request.clone();
    tampered.part = Some("invalid/part".into());
    invalid.change_request = Some(tampered);
    assert!(invalid.validate().is_err());
    let note = crate::demo::suggestion(&a.run, request)?;
    assert!(note.plan.job("write")?.task.contains("Add a handoff"));
    assert_eq!(a.run.digest(), original);
    let next = crate::demo::suggestion(&a.run, ChangeRequest::new(crate::demo::EXAMPLE, None)?)?;
    assert_eq!(next.plan.skills["handoff"].len(), 2);
    assert_eq!(next.plan.job("signoff")?.part, "handoff");
    assert!(next.approval.is_empty());
    assert!(revision::changes(&a.run.plan, &next.plan).contains("+ Part handoff"));
    let removed = revision::changes(&next.plan, &a.run.plan);
    assert!(removed.contains("− Part handoff") && removed.contains("− Link evidence"));
    let mut plan = a.run.plan.clone();
    plan.proposal.parts[0].name = "Edited name".into();
    plan.proposal.jobs[1].id = "rewrite".into();
    plan.proposal.jobs[3].writes = false;
    plan.proposal.jobs[4]
        .checks
        .push("Check a reference".into());
    let diff = revision::changes(&a.run.plan, &plan);
    for text in [
        "~ Part template",
        "+ Assignment rewrite",
        "− Assignment write",
        "~ assemble · writes",
        "Check a reference",
    ] {
        assert!(diff.contains(text), "{text}: {diff}");
    }
    assert!(revision::changes(&plan, &plan).contains("No flow changes"));
    Ok(())
}

#[test]
fn stale_and_unapproved_changes_cannot_start_jobs() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut db = Store::open(temp.path())?;
    let run = sample()?;
    db.insert(&run)?;
    let next = crate::demo::suggestion(&run, ChangeRequest::new(crate::demo::EXAMPLE, None)?)?;
    assert!(next.ready().is_empty());
    db.change(&run.id, run.revision, |r| r.approve(&r.digest()))?;
    assert!(engine::revise(&mut db, &run, next.plan).is_err());
    assert_eq!(db.load(&run.id, None)?.phase, Phase::Running);
    Ok(())
}

#[test]
fn question_selection_keeps_each_reply_attached_to_its_thread() -> Result<()> {
    let mut a = ui();
    a.run.approve(&a.run.digest())?;
    for (from, body) in [("design", "Which title?"), ("write", "Which revision?")] {
        a.run.send(
            from,
            crate::demo::send(HUMAN, from, Kind::Question, body, "choice", 0),
        )?;
    }
    a.switch(View::Questions);
    a.focus = 1;
    let screen = scene(&a, 80, 24);
    assert!(screen.contains("write asks  Which revision?"));
    let mid = a.focused_question().unwrap().id;
    a.begin_answer(mid);
    a.entry = "main".into();
    press(&mut a, KeyCode::Esc)?;
    a.focus = 0;
    a.begin_answer(a.focused_question().unwrap().id);
    assert!(a.entry.is_empty());
    a.entry = "Review".into();
    a.prompt()?;
    assert_eq!(a.run.messages.last().unwrap().request.reply_to, 1);
    a.begin_answer(mid);
    assert_eq!(a.entry, "main");
    a.run.messages[1]
        .request
        .artifacts
        .push("SUMMARY.md".into());
    a.view = View::Questions;
    assert!(scene(&a, 80, 24).contains("SUMMARY.md"));
    a.run.messages[1].resolved = true;
    assert!(scene(&a, 80, 24).contains("Question closed"));
    assert!(a.prompt().is_err());
    assert_eq!(a.run.messages.len(), 3);
    Ok(())
}

#[test]
fn edits_without_changes_keep_the_revision() -> Result<()> {
    let mut a = ui();
    a.replace(a.run.plan.clone())?;
    a.run.approve(&a.run.digest())?;
    a.run.phase = Phase::Paused;
    a.replace(a.run.plan.clone())?;
    assert_eq!(a.run.revision, 1);
    assert_eq!(a.note, "No changes · revision kept");
    let mut plan = a.run.plan.clone();
    plan.template += "\nReviewed";
    a.replace(plan)?;
    assert_eq!(a.run.revision, 2);
    // An unchanged plan still restarts a run that ended.
    a.run.phase = Phase::Cancelled;
    a.replace(a.run.plan.clone())?;
    assert!(a.run.revision == 3 && a.run.phase == Phase::Review);
    // The patch on screen belongs to the assignment that was selected.
    a.view = View::Diff;
    a.select(1);
    assert!(a.view == View::Map);
    Ok(())
}

#[test]
fn chords_and_pasted_line_breaks_are_not_text() -> Result<()> {
    let mut a = ui();
    a.input = Input::Prompt;
    a.typing(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL))?;
    a.typing(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT))?;
    press(&mut a, KeyCode::Char('x'))?;
    assert_eq!(a.entry, "x");
    let text = pasted("add docs review\rbefore sign-off\tnow\r\nplease\n");
    assert_eq!(text, "add docs review before sign-off now please ");
    Ok(())
}

#[test]
fn the_selected_message_stays_on_screen() -> Result<()> {
    let mut a = ui();
    a.run.approve(&a.run.digest())?;
    for i in 0..8 {
        a.run.human("design", format!("Note {i}"), 0)?;
    }
    a.view = View::Messages;
    a.focus = 7;
    assert!(scene(&a, 80, 24).contains("› #8"));
    Ok(())
}

#[test]
fn states_carry_marks_and_a_running_turn_moves() -> Result<()> {
    let marks = [
        ("Pending", "⏳"),
        ("Running", "🏃"),
        ("Waiting", "💬"),
        ("Passed", "✅"),
        ("Failed", "❌"),
        ("Unknown", "❓"),
        ("YOU", "🙋"),
        ("Needs you", "🙋"),
    ];
    for (state, mark) in marks {
        assert_eq!(marked(state, false), format!("{mark} {state}"));
    }
    assert_eq!(marked("Running", true), "🚶 Running");
    assert_eq!(marked("claude + codex", true), "claude + codex");
    let mut a = ui();
    let still = scene(&a, 120, 36);
    assert!(!a.moving() && still.contains("⏳") && !still.contains("🏃"));
    a.run.tasks.get_mut("write").unwrap().status = Status::Running;
    a.run.tasks.get_mut(LEAD).unwrap().status = Status::Running;
    a.sel = 2;
    assert!(a.moving() && a.key() == "write");
    // The architect, the assignment, its part and its details all move.
    assert_eq!(scene(&a, 120, 36).matches("🏃").count(), 4);
    a.beat = true;
    let step = scene(&a, 120, 36);
    assert_eq!(step.matches("🚶").count(), 4);
    assert!(!step.contains("🏃"));
    // A live project names the running turn in the status line.
    assert!(a.title().contains("offline"));
    a.root = Some(PathBuf::from("fixture"));
    assert!(a.title().contains("·  running  ·"));
    // An earlier revision is history. Nothing in it is at work.
    a.archived = true;
    assert!(!a.moving() && a.title().contains("archive"));
    assert_eq!(scene(&a, 120, 36).matches("🚶").count(), 3);
    // The architect shows what planning reported until a turn reports again.
    let mut a = ui();
    let record = |model: &str| PlanningRecord {
        requested: a.run.plan.architect.clone(),
        reported: model.into(),
        tokens: 0,
        session: String::new(),
        base: String::new(),
        repairs: vec![],
    };
    a.run.plan.planned_with = Some(record("claude-test / unknown"));
    assert!(scene(&a, 120, 36).contains("Reported claude-test / unknown"));
    a.sel = 1;
    assert!(scene(&a, 120, 36).contains("Reported unknown"));
    a.sel = 0;
    a.run.tasks.get_mut(LEAD).unwrap().actual = "claude-next / high".into();
    assert!(scene(&a, 120, 36).contains("Reported claude-next / high"));
    // An overlay that starts on the second half of a mark removes the mark.
    let mut t = Terminal::new(TestBackend::new(12, 3))?;
    t.draw(|f| {
        put(f, 3, 1, 9, "✅ ok", normal());
        put(f, 3, 2, 9, "ok", normal());
        clear(f, Rect::new(4, 0, 6, 3));
        clear(f, Rect::new(0, 0, 2, 1));
    })?;
    let buffer = t.backend().buffer();
    assert_eq!(buffer[(3, 1)].symbol(), " ");
    assert_eq!(buffer[(3, 2)].symbol(), "o");
    Ok(())
}
