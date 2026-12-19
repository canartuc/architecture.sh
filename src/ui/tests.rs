use super::*;
use crate::demo::sample;
use ratatui::backend::TestBackend;
/// The dashboard of the sample, on the board. A plan in review opens on its
/// architecture, and `a_plan_in_review_opens_on_its_architecture` checks that.
fn ui() -> App {
    let mut a = App::new(sample().unwrap(), None, None);
    a.view = View::Board;
    a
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
            let order = scene(&a, w, h);
            assert!(sel == 0 || order.contains(&format!("Step {sel} of 6")));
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
        assert!(frame.contains("An arrow goes from a step to the step that waits for it."));
        assert!(!frame.contains("Showing "));
        // A box has the number of its step. No box shows an ID.
        for (n, job) in a.run.plan.proposal.jobs.iter().enumerate() {
            assert!(frame.contains(&format!("Step {}", n + 1)), "{frame}");
            assert!(!frame.contains(&format!(" {} ", job.id)), "{frame}");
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
    assert!(last.contains("Step 7 of 7"));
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
    for (arrow, target, delta) in [('▲', "Step 3", -4), ('▼', "Step 6", 2)] {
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
    assert!(a.view == View::Board);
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
    assert!(scene(&a, 120, 36).contains("Draft: messag"));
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
    assert!(scene(&a, 120, 36).contains("Change the plan · offline example · whole plan"));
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
    assert!(scene(&a, 120, 36).contains("Files: empty.csv"));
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
fn changed_settings_are_one_revision() -> Result<()> {
    // A key of the settings changes the screen only.
    let mut a = ui();
    a.sel = 1;
    a.toggle('c')?;
    assert!(a.base.is_some() && a.run.revision == 2 && a.past.is_empty());
    assert!(
        a.note.ends_with(" · Revision 2 is not saved yet."),
        "{}",
        a.note
    );
    let wide = scene(&a, 120, 36);
    assert!(wide.contains("revision 2 · not saved"), "{wide}");
    let line = "Your settings are revision 2. The app saves it when you approve, change the plan or leave.";
    assert!(wide.contains(line), "{wide}");
    assert!(scene(&a, 80, 24).contains("The app saves your settings when you approve or leave."));
    // The activity of a revision that is not saved says so.
    a.change_view(View::Activity);
    let activity = scene(&a, 120, 36);
    assert!(activity.contains("You changed settings. This revision is not saved yet."));
    a.change_view(View::Board);
    // A key that chooses what is there changes nothing.
    a.toggle('m')?;
    assert!(a.note.ends_with(" · Nothing changed. The revision stays."));
    // More settings and a skill join the same revision.
    a.sel = 2;
    a.toggle('c')?;
    a.change_view(View::Skills);
    a.edit_skill(' ')?;
    assert_eq!((a.run.revision, a.past.len()), (2, 0));
    assert_eq!(a.note, "Revision 2 is not saved yet.");
    // The same keys again choose the saved settings, and nothing is left.
    a.edit_skill(' ')?;
    a.toggle('c')?;
    a.sel = 1;
    a.toggle('c')?;
    assert!(
        a.note
            .ends_with(" · The settings are as saved. Revision 1 stays.")
    );
    assert!(a.base.is_none() && a.run.revision == 1);
    assert!(scene(&a, 120, 36).contains("revision 1 · offline demo"));
    // The next action that saves writes all of them as one revision.
    a.toggle('c')?;
    a.sel = 2;
    a.toggle('c')?;
    a.keep()?;
    assert!(a.base.is_none() && a.run.revision == 2 && a.past.len() == 1);
    assert_eq!(a.note, "Your settings are saved as revision 2.");
    a.keep()?;
    assert_eq!(a.past.len(), 1);
    // An edit of the plan saves the settings first.
    a.toggle('c')?;
    let mut plan = a.run.plan.clone();
    plan.template += "\nMore";
    a.replace(plan)?;
    assert_eq!((a.run.revision, a.past.len()), (4, 3));
    // An approved plan takes no setting.
    a.run.approve(&a.run.digest())?;
    assert!(a.tune(a.run.plan.clone()).is_err());

    // In a project the store gets one revision for all of them.
    let temp = tempfile::tempdir()?;
    let mut a = ui();
    let mut db = Store::open(temp.path())?;
    db.insert(&a.run)?;
    a.root = Some(temp.path().into());
    a.db = Some(db);
    a.asked.extend([Cli::Claude, Cli::Codex]);
    let stored = |a: &App| a.db.as_ref().unwrap().load("demo", None);
    a.sel = 1;
    a.toggle('c')?;
    a.sel = 2;
    a.toggle('c')?;
    assert_eq!((a.run.revision, stored(&a)?.revision), (2, 1));
    assert!(scene(&a, 120, 36).contains("revision 2 · not saved"));
    // The saved revision waits as it was, so the settings stay.
    a.refresh()?;
    assert!(a.base.is_some() && a.run.revision == 2);
    a.keep()?;
    assert_eq!((a.run.revision, stored(&a)?.revision), (2, 2));
    assert_eq!(
        stored(&a)?.plan.settings["write"].cli,
        a.run.plan.settings["write"].cli
    );
    assert!(scene(&a, 120, 36).contains("revision 2 · demo"));
    // Another window declines the saved revision. The settings then have no
    // plan that they belong to.
    a.toggle('c')?;
    let mut other = Store::open(temp.path())?;
    let decline = |r: &mut Run| {
        r.phase = Phase::Declined;
        Ok(())
    };
    other.change("demo", 2, decline)?;
    a.refresh()?;
    assert!(a.base.is_none() && a.run.phase == Phase::Declined);
    assert_eq!((a.run.revision, a.note.as_str()), (2, MOVED));
    // The store refuses settings for a revision that changed after the last
    // look. The screen shows the saved revision again.
    other.insert(&Run::new("demo".into(), 3, a.run.plan.clone())?)?;
    a.refresh()?;
    a.sel = 1;
    a.toggle('c')?;
    other.change("demo", 3, decline)?;
    let refused = a.keep().unwrap_err();
    assert_eq!(refused.to_string(), "Your settings were not saved");
    assert!(a.base.is_none() && a.run.revision == 3 && stored(&a)?.revision == 3);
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
    assert!(scene(&a, 120, 36).contains("Skills of Brief template"));
    a.input = Input::Prompt;
    press(&mut a, KeyCode::Up)?;
    assert_eq!(a.key(), LEAD);
    assert!(scene(&a, 120, 36).contains("Message for the architect · Claude Code"));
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
    assert!(scene(&a, 120, 36).contains("Your answer to step 2 · question #2"));
    a.prompt()?;
    assert_eq!(a.run.messages.last().unwrap().request.reply_to, 2);
    a.input = Input::Answer(1);
    a.entry = "too late".into();
    assert!(a.prompt().is_err());
    assert!(a.replies.is_empty());
    a.input = Input::Browse;
    assert!(super::draw::view(&a, &lanes::steps(&a)).is_empty());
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
    assert!(scene(&a, 180, 50).contains("Step 6"));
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
    assert!(view.contains("You › Message 99") && view.contains("Shift+↑/↓ earlier messages"));
    shift(&mut a, KeyCode::Down)?;
    assert!(scene(&a, 120, 36).contains("You › Message 102"));
    // A long text goes on in the next row of the box, up to three rows. A
    // row ends after a word. The earlier messages move up with the box.
    a.entry = "word ".repeat(40);
    a.after = 0;
    let view = scene(&a, 80, 24);
    let rows: Vec<_> = view.lines().filter(|line| line.contains("┃ ")).collect();
    assert_eq!(rows.len(), 3, "{view}");
    assert!(rows[0].contains("┃ › word word") && rows[2].contains("word ▏"));
    assert!(view.contains("You › Message 102"));
    // More rows than three follow the cursor, and the mark is on the first.
    a.entry = "word ".repeat(80);
    a.after = 0;
    let view = scene(&a, 80, 24);
    assert!(!view.contains("┃ › word") && view.contains("word ▏"));
    assert_eq!(view.lines().filter(|line| line.contains("┃ ")).count(), 3);
    a.after = a.entry.chars().count();
    let view = scene(&a, 80, 24);
    assert!(view.contains("┃ › ▏word word"), "{view}");
    // A word that is longer than a row breaks at the width.
    let rows = super::draw::fold(&"x".repeat(25), 10);
    assert_eq!(rows, ["x".repeat(10), "x".repeat(10), "x".repeat(5)]);
    assert_eq!(
        super::draw::fold("one two  three", 8),
        ["one two ", " three"]
    );
    a.entry.clear();
    assert_eq!((a.sel, a.history_offset), (agent, 0));
    // In a field with no agent to change, the arrows scroll the text above.
    a.input = Input::Approval;
    a.expected = a.run.digest();
    press(&mut a, KeyCode::Down)?;
    assert_eq!(a.scroll.get(), 3);
    assert!(scene(&a, 120, 36).contains("↑/↓ scroll   Esc cancel"));
    press(&mut a, KeyCode::Up)?;
    assert_eq!(a.scroll.get(), 0);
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
    a.note.clear();
    assert!(scene(&a, 120, 36).contains("The message waits for the next turn of this agent."));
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
    let added = revision::changes(&a.run.plan, &next.plan);
    assert!(added.contains("+ Part · Review / Handoff — "));
    assert!(added.contains("~ Step 6 · part   Evidence check → Handoff"));
    let removed = revision::changes(&next.plan, &a.run.plan);
    assert!(removed.contains("− Part · Handoff"));
    assert!(removed.contains("− Relationship · Evidence check → Handoff · verified"));
    let mut plan = a.run.plan.clone();
    plan.proposal.parts[0].name = "Edited name".into();
    plan.proposal.jobs[1].id = "rewrite".into();
    plan.proposal.jobs[3].writes = false;
    plan.proposal.jobs[3].cli = Cli::Claude;
    plan.proposal.jobs[3].task = "Assemble it.".into();
    plan.proposal.jobs[3].paths.push("EXTRA.md".into());
    plan.proposal.jobs[3].references = vec!["README.md".into()];
    plan.proposal.jobs[3].outputs.clear();
    plan.proposal.jobs[4]
        .checks
        .push("Check a reference".into());
    plan.proposal.jobs[4].needs.clear();
    plan.proposal.jobs[5].needs = vec!["design".into()];
    plan.proposal.risks.clear();
    plan.denied.push(["design".into(), "audit".into()]);
    // The review names a closed route by its steps too.
    let mut closed = a.run.plan.clone();
    closed.denied = vec![
        ["design".into(), "audit".into()],
        [LEAD.into(), HUMAN.into()],
    ];
    let routes = "closed routes · step 1 → step 5, the architect → you\n";
    assert!(closed.summary().contains(routes));
    let diff = revision::changes(&a.run.plan, &plan);
    // A step has its number in the plan that holds it. No line shows an ID.
    for text in [
        "~ Part Brief template · Design / Brief template → Design / Edited name — ",
        "+ New step 2 · Summarize changes in Markdown. · Change summary · Build · Claude Code",
        " · writes SUMMARY.md · starts after step 1",
        "− Old step 2 · Summarize changes in Markdown.",
        // A value is plain text: no quotes, no brackets, yes or no.
        "~ Step 3 · writes files   yes → no",
        "~ Step 3 · agent   Codex → Claude Code",
        "~ Step 3 · task   Assemble the review brief. → Assemble it.",
        // An item of a list is new or it is gone.
        "+ Step 3 · file · EXTRA.md",
        "+ Step 3 · reads also · README.md",
        "− Step 3 · delivers · REVIEW.md",
        "+ Step 4 · check · Check a reference",
        "~ Step 4 · starts after   steps 3, 4 → nothing",
        "~ Step 5 · starts after   step 5 → step 1",
        "− Risk · A changed base invalidates evidence.",
        "+ Closed route · step 1 → step 4",
    ] {
        assert!(diff.contains(text), "{text}: {diff}");
    }
    assert!(revision::changes(&plan, &plan).contains("This proposal changes nothing."));
    // The same items in another order are one line. A new decision shows
    // its new text only: the earlier text is in the earlier revision.
    let mut first = a.run.plan.clone();
    first.proposal.jobs[0].checks = vec!["One".into(), "Two".into()];
    let mut second = first.clone();
    second.proposal.jobs[0].checks.reverse();
    second.proposal.plan = "A new decision.".into();
    second.proposal.questions = vec!["Which base?".into()];
    second.proposal.parts[1].purpose = "Hold the summary.".into();
    let name = second.proposal.parts[1].name.clone();
    let diff = revision::changes(&first, &second);
    assert!(diff.contains(&format!("~ Part {name} · purpose   Hold the summary.")));
    assert_eq!(diff.matches("~ Part").count(), 1);
    for text in [
        "~ Step 1 · check   the order changed",
        "~ Decision   A new decision.",
        "+ Open question · Which base?",
    ] {
        assert!(diff.contains(text), "{text}: {diff}");
    }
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
    // The list shows the question in full, so the box does not say it again.
    let screen = scene(&a, 80, 24);
    assert!(screen.contains("Which revision?") && !screen.contains("Step 2 asks:"));
    assert!(screen.contains("│ › Press Enter to answer this question"));
    let mid = a.focused_question().unwrap().id;
    // A focus past the end of the list means the last question.
    a.focus = 9;
    assert_eq!(a.focused_question().unwrap().id, mid);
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
    assert!(scene(&a, 80, 24).contains("This question is closed"));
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
    assert_eq!(a.note, "Nothing changed. The revision stays.");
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
    assert!(a.view == View::Board);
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
        ("Waiting", "⏳"),
        ("Working", "🏃"),
        ("Asking", "💬"),
        ("Done", "✅"),
        ("Failed", "❌"),
        ("Unknown", "❓"),
        ("Needs you", "🙋"),
    ];
    for (state, mark) in marks {
        assert_eq!(marked(state, false), format!("{mark} {state}"));
    }
    assert_eq!(marked("Working", true), "🚶 Working");
    assert_eq!(marked("existing", true), "existing");
    let mut a = ui();
    assert!(!a.moving() && !scene(&a, 120, 36).contains("🏃"));
    a.run.tasks.get_mut("write").unwrap().status = Status::Running;
    a.run.tasks.get_mut(LEAD).unwrap().status = Status::Running;
    a.sel = 2;
    assert!(a.moving() && a.key() == "write");
    // The card of the step moves on the board.
    assert_eq!(scene(&a, 120, 36).matches("🏃").count(), 1);
    // The architecture names the steps of the selected part, and the step
    // that works moves there too. A step that waits has no mark.
    a.view = View::Map;
    let part = scene(&a, 120, 36);
    assert!(part.contains("Step 2 · Summarize changes in Markdown. · 🏃"));
    assert!(part.contains("Step 3 · Compare the claims to the snapshot.  "));
    assert_eq!(part.matches("🏃").count(), 1);
    // In the order the box of the step and its details move.
    a.view = View::Order;
    assert_eq!(scene(&a, 120, 36).matches("🏃").count(), 2);
    a.beat = true;
    let step = scene(&a, 120, 36);
    assert_eq!(step.matches("🚶").count(), 2);
    assert!(!step.contains("🏃"));
    // The details of the architect say that it is at work.
    a.sel = 0;
    assert!(scene(&a, 120, 36).contains("The architect · 🚶"));
    // An earlier revision is history. Nothing in it is at work.
    a.archived = true;
    let history = scene(&a, 120, 36);
    assert!(!a.moving() && history.contains("Revision 1 is history. It is read only."));
    assert!(!history.contains("The architect ·"));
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
    a.view = View::Order;
    assert!(scene(&a, 120, 36).contains("Provider reported claude-test / unknown"));
    a.sel = 1;
    assert!(scene(&a, 120, 36).contains("Provider reported unknown"));
    a.sel = 0;
    a.run.tasks.get_mut(LEAD).unwrap().actual = "claude-next / high".into();
    assert!(scene(&a, 120, 36).contains("Provider reported claude-next / high"));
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

/// A plan with more steps than a lane shows: the six of the sample, then a
/// chain of eight, and a last step that waits for two of them.
fn long() -> Result<App> {
    let mut a = ui();
    let mut plan = a.run.plan.clone();
    let mut last = "signoff".to_string();
    for i in 0..8 {
        let mut extra = plan.proposal.jobs[5].clone();
        extra.id = format!("more{i}");
        extra.task = format!("Check part {i} of the long plan again.");
        extra.needs = vec![last];
        last = extra.id.clone();
        plan.proposal.jobs.push(extra);
    }
    plan.proposal.jobs[13].needs = vec!["more5".into(), "more6".into()];
    plan.max_turns = 64;
    plan.sync();
    a.run = Run::new("long".into(), 1, plan)?;
    Ok(a)
}

#[test]
fn a_step_number_is_its_place_in_the_order_of_the_work() -> Result<()> {
    let mut p = sample()?.plan.proposal;
    assert_eq!(p.sequence(), [0, 1, 2, 3, 4, 5]);
    // The first step of the work can be the last job of the proposal.
    let first = p.jobs.remove(0);
    p.jobs.push(first);
    assert_eq!(p.sequence(), [5, 0, 1, 2, 3, 4]);
    assert_eq!((p.number("design"), p.number("write")), (1, 2));
    assert_eq!((p.number("signoff"), p.number("ghost")), (6, 0));
    assert_eq!(p.who(HUMAN), "you");
    assert_eq!(p.who(LEAD), "the architect");
    assert_eq!(p.who("audit"), "step 5");
    assert_eq!(p.named("summary"), "Change summary");
    assert_eq!(p.named("ghost"), "ghost");
    // A job that waits for an unknown job, or in a cycle, has no place of
    // its own. It comes when no other job is ready, in the order of the plan.
    let mut p = sample()?.plan.proposal;
    p.jobs[1].needs = vec!["ghost".into()];
    assert_eq!(p.sequence(), [0, 3, 1, 2, 4, 5]);
    p.jobs[0].needs = vec!["signoff".into()];
    assert_eq!(p.sequence(), [0, 3, 1, 2, 4, 5]);
    Ok(())
}

#[test]
fn the_board_puts_each_step_in_a_lane() -> Result<()> {
    let mut a = ui();
    let lanes = |a: &App| {
        let steps = lanes::steps(a);
        steps.iter().map(|s| s.lane).collect::<Vec<_>>()
    };
    // A plan in review: each step waits, and no card is selected.
    let board = scene(&a, 120, 50);
    assert!(board.contains("This plan waits for your approval."));
    assert!(board.contains("6 steps") && board.contains("0 steps"));
    assert!(board.contains("ready to start") && board.contains("after step 1"));
    assert!(board.contains("after steps 3, 4") && !board.contains('┏'));
    assert_eq!(lanes(&a), [lanes::Lane::Waiting; 6]);
    // A narrow card takes the short wording, and a part of it when neither fits.
    let steps = lanes::steps(&a);
    let waits = |width| lanes::state(&a, &steps, &steps[4], width).0;
    assert_eq!(waits(16), "after steps 3, 4");
    assert_eq!(waits(12), "after 3, 4");
    assert_eq!(waits(7), "after…");
    // A run: one step of each state.
    a.run.approve(&a.run.digest())?;
    for (id, status) in [
        ("design", Status::Passed),
        ("write", Status::Running),
        ("inspect", Status::Waiting),
        ("assemble", Status::Failed),
        ("audit", Status::Unknown),
    ] {
        a.run.tasks.get_mut(id).unwrap().status = status;
    }
    a.run.tasks.get_mut("write").unwrap().turns = 2;
    use lanes::Lane::{Done, NeedsYou, Waiting, Working};
    assert_eq!(
        lanes(&a),
        [Done, Working, Working, NeedsYou, NeedsYou, Waiting]
    );
    let board = scene(&a, 120, 36);
    for text in [
        "✅",
        "checks passed",
        "🏃",
        "turn 2",
        "💬",
        "asked a peer",
        "❌",
        "failed",
        "❓",
        "result unknown",
        "after step 5",
        "2 steps",
        "1 step ",
        "2 steps are working.",
    ] {
        assert!(board.contains(text), "{text}\n{board}");
    }
    // A step that asked another step names it. A question for you moves
    // its step to the lane that needs you, and the card shows the question.
    let ask = |to: &str, body: &str| crate::demo::send(to, "k", Kind::Question, body, "name", 0);
    a.run.send("inspect", ask("assemble", "Which section?"))?;
    assert!(scene(&a, 120, 36).contains("asked step 4"));
    // The architecture and the order use the same words, and name who asks
    // whom.
    a.sel = 3;
    for view in [View::Map, View::Order] {
        a.view = view;
        let drawing = scene(&a, 120, 36);
        for text in ["💬", "Asking"] {
            assert!(drawing.contains(text), "{text}\n{drawing}");
        }
    }
    let order = scene(&a, 120, 36);
    assert!(order.contains("❌") && order.contains("Failed"));
    assert!(order.contains("Step 3 asks step 4: Which section?"));
    assert!(order.contains("Unknown") && order.contains("Asking"));
    a.view = View::Board;
    let long = "Should the summary compare against main or the last release, and which of the two does the reviewer of this change expect to see first in the brief?";
    a.run.send("write", ask(HUMAN, long))?;
    a.sel = 2;
    let board = scene(&a, 120, 36);
    assert_eq!(lanes(&a)[1], NeedsYou);
    assert!(board.contains("One step needs your answer.") && board.contains('┏'));
    // The last row of a cut question takes what fits of the rest.
    assert!(board.contains("writes SUMMARY.md") && board.contains("the last release, and…"));
    assert!(board.contains("Step 2 asks: Should the summary compare"));
    // A long question goes on in the next row of the box, and the cards
    // give that row away. The box shows three rows at the most.
    assert!(board.contains("│ › Step 2 asks: Should the summary compare"));
    assert!(board.contains("│   reviewer of this change expect to see first in the brief?"));
    let narrow = scene(&a, 80, 24);
    assert!(narrow.contains("│   see first in the brief?"), "{narrow}");
    a.run.messages.last_mut().unwrap().request.body = long.repeat(3);
    let narrow = scene(&a, 80, 24);
    assert!(narrow.contains("│ › Step 2 asks: Should the summary compare"));
    let rows: Vec<_> = narrow.lines().filter(|l| l.starts_with(" │ ")).collect();
    assert_eq!(rows.len(), 3, "{narrow}");
    assert!(rows[2].contains("main or the…") && !rows[1].contains('…'));
    a.run.messages.last_mut().unwrap().request.body = long.into();
    // A step that read the answer of the human and still waits asks again.
    let saved = a.run.clone();
    let mid = a.run.messages.last().unwrap().id;
    a.run.human("write", "Compare against main.".into(), mid)?;
    assert!(!scene(&a, 120, 36).contains("Step 2 asks"));
    a.run.ack("write", &[mid + 1]);
    assert!(scene(&a, 120, 36).contains("│ › Step 2 asks again: Should the summary compare"));
    a.run = saved;
    // More questions, and a question of the architect.
    a.run.send("design", ask(HUMAN, "Which title?"))?;
    assert!(scene(&a, 120, 36).contains("2 questions need your answer."));
    // A message names the steps that wait for its answer, if there are any.
    a.run.send("signoff", ask(HUMAN, "Who signs?"))?;
    a.view = View::Messages;
    a.focus = 1;
    let list = scene(&a, 120, 36);
    assert!(list.contains("#2 · step 2 → you") && list.contains("Waits for this answer: step 3"));
    assert!(list.contains("#4 · step 6 → you") && list.contains("Who signs?"));
    assert_eq!(list.matches("Waits for this answer").count(), 2);
    // A closed question holds no step, so the line goes.
    a.run
        .messages
        .iter_mut()
        .for_each(|m| m.resolved = m.id == 2);
    let list = scene(&a, 120, 36);
    assert!(list.contains("#2 · step 2 → you · closed"));
    assert_eq!(list.matches("Waits for this answer").count(), 1);
    Ok(())
}

#[test]
fn the_headline_says_what_the_run_needs() -> Result<()> {
    let mut a = ui();
    let says = |a: &App, text: &str| {
        let board = scene(a, 100, 30);
        assert!(board.contains(text), "{text}\n{board}");
    };
    a.run.plan.proposal.questions = vec!["Which base?".into()];
    says(&a, "The architect has one question for you.");
    a.run.plan.proposal.questions.push("Which title?".into());
    says(&a, "The architect has 2 questions for you.");
    a.run.plan.proposal.questions.clear();
    a.run.approve(&a.run.digest())?;
    says(&a, "No step is working now.");
    a.run.tasks.get_mut(LEAD).unwrap().status = Status::Running;
    says(&a, "The architect chooses the next step.");
    a.run.tasks.get_mut("design").unwrap().status = Status::Running;
    a.run.tasks.get_mut("assemble").unwrap().status = Status::Running;
    says(&a, "2 steps are working.");
    let ask = crate::demo::send(HUMAN, "k", Kind::Question, "Go on?", "yes or no", 0);
    a.run.send(LEAD, ask)?;
    says(&a, "The architect needs your answer.");
    says(&a, "The architect asks: Go on?");
    for (phase, text) in [
        (Phase::Paused, "The run is paused."),
        (Phase::Blocked, "The run stopped. It needs you."),
        (Phase::Cancelled, "The run was cancelled."),
        (Phase::Declined, "You declined this plan."),
        (
            Phase::Ready,
            "All steps are done. The patch is ready for your review.",
        ),
    ] {
        a.run.phase = phase;
        says(&a, text);
    }
    // A run that stopped says why in the second line.
    a.run.phase = Phase::Blocked;
    a.run.event("Evidence gate failed");
    says(&a, "Evidence gate failed");
    // A run that the architect paused says so, with the reason and the keys.
    // A long reason ends with a mark.
    a.run.phase = Phase::Paused;
    a.run.messages.clear();
    a.run
        .event("Architect Hold write · The human must name the base");
    for text in [
        "The architect paused the run. It needs you.",
        "The architect waits: The human must name the base",
        "Press l to read the reason. Then press w to continue, or R to change the plan",
        "w continue   l activity   x cancel",
    ] {
        says(&a, text);
    }
    a.run.event(&format!(
        "Architect RequestRevision write · {}",
        "Two writers. ".repeat(9)
    ));
    says(
        &a,
        "The architect asks for a change of the plan: Two writers.",
    );
    says(&a, "Two writers. Two writers…  ");
    // A pause of the human after it is a pause with no reason to show.
    a.run.event("Human: pause");
    says(&a, "The run is paused.");
    says(&a, "A boxed number is the place of a step in the order.");
    a.run.phase = Phase::Blocked;
    a.archived = true;
    says(&a, "Revision 1 is history. It is read only.");
    says(&a, "This revision is history. Press → for the next one.");
    Ok(())
}

#[test]
fn only_the_cards_scroll_and_a_selected_card_comes_into_view() -> Result<()> {
    let mut a = long()?;
    let top = |screen: &str| screen.lines().take(7).map(String::from).collect::<Vec<_>>();
    let first = scene(&a, 80, 24);
    assert!(first.contains("14 steps") && first.contains("1–14 step"));
    for mark in ["▲", "█", "░", "▼"] {
        assert!(first.contains(mark), "{mark}\n{first}");
    }
    assert_eq!(a.cards.get(), 0);
    // The arrows move the cards by three lines. The lines above stay.
    a.page(true);
    let moved = scene(&a, 80, 24);
    assert_eq!(a.cards.get(), 3);
    assert_eq!(top(&first), top(&moved));
    assert_ne!(first, moved);
    a.page(false);
    a.page(false);
    assert_eq!(scene(&a, 80, 24), first);
    // The offset stops at the last card.
    for _ in 0..80 {
        a.page(true);
    }
    let end = scene(&a, 80, 24);
    let most = a.cards.get();
    assert!(most > 3 && most < 240 && end.contains(" 14 "));
    // A step that is selected by its number comes into view.
    a.pick(1)?;
    assert!(scene(&a, 80, 24).contains("┏") && a.cards.get() == 0);
    a.pick(14)?;
    let last = scene(&a, 80, 24);
    assert!(a.cards.get() == most && last.contains("┏"));
    // Two numbers of two digits need the short wording in a narrow card.
    assert!(last.contains("after 12, 13") && !last.contains("after steps 12, 13"));
    assert!(scene(&a, 180, 50).contains("after steps 12, 13"));
    assert!(a.pick(15).unwrap_err().to_string().contains("No such step"));
    // In a text view the same keys scroll the text.
    let cards = a.cards.get();
    a.view = View::Plan;
    a.page(true);
    assert_eq!((a.scroll.get(), a.cards.get()), (3, cards));
    // A board with each card in view has no bar.
    let small = ui();
    let all = scene(&small, 180, 50);
    assert!(!all.contains('▲') && !all.contains('█'));
    Ok(())
}

#[test]
fn digits_select_a_step_and_two_quick_digits_a_step_from_ten() -> Result<()> {
    let mut a = long()?;
    a.digit(1, None)?;
    assert_eq!(a.place(), 1);
    // The second digit comes soon after the first.
    let before = a.typed.take();
    assert!(before.is_some());
    a.digit(4, before)?;
    assert_eq!(a.place(), 14);
    assert!(a.typed.is_none());
    // A late digit is a number of its own.
    let late = Instant::now() - Duration::from_secs(2);
    a.digit(4, Some((1, late)))?;
    assert_eq!(a.place(), 4);
    // No step has the number 49, so the 9 selects step 9.
    let four = a.typed.take();
    a.digit(9, four)?;
    assert_eq!(a.place(), 9);
    // No step has the number 90, so the 0 selects the architect.
    let nine = a.typed.take();
    a.digit(0, nine)?;
    assert!(a.sel == 0 && a.place() == 0 && a.typed.is_none());
    // The digits 1 and 0 select step 10.
    a.digit(1, None)?;
    let one = a.typed.take();
    a.digit(0, one)?;
    assert_eq!(a.place(), 10);
    a.digit(0, None)?;
    // The next and the previous step go around through the architect.
    a.select(-1);
    assert_eq!(a.place(), 14);
    a.select(1);
    assert_eq!(a.place(), 0);
    a.select(1);
    assert_eq!((a.place(), a.key()), (1, "design"));
    Ok(())
}

#[test]
fn small_screens_keep_the_keys_that_matter() -> Result<()> {
    let mut a = ui();
    a.run.plan.feature =
        "Build a Markdown review brief with a very long name for a title line".into();
    let narrow = scene(&a, 80, 24);
    assert!(narrow.contains("… · revision 1") && !narrow.contains("offline demo"));
    assert!(narrow.contains("? all keys   q quit") && !narrow.contains("Ctrl+P commands"));
    let wide = scene(&a, 180, 50);
    assert!(wide.contains(" · revision 1 · offline demo") && wide.contains("Ctrl+P commands"));
    // A time is a few words, and the newest event comes first.
    for (seconds, text) in [
        (59, "now"),
        (120, "2 min ago"),
        (7200, "2 h ago"),
        (200_000, "2 d ago"),
    ] {
        assert_eq!(super::draw::since(seconds), text);
    }
    a.run.event("First");
    a.run.event("write started on abc");
    a.view = View::Activity;
    let activity = scene(&a, 80, 24);
    let newest = activity.find("now · Step 2 started a turn.").unwrap();
    assert!(newest < activity.find("now · First").unwrap());
    // An event is a sentence on the screen. It names a step by its number
    // where the log holds the ID of a job. A word of a report stays as it is.
    let code = "379955f70170f94bcbd3b945700b5a17";
    for (event, text) in [
        (
            "Proposal ready. Nothing has been dispatched.",
            "The plan is ready. No step started.",
        ),
        (
            "Revision created. Threads archived. Approval required.",
            "A new revision. It needs your approval.",
        ),
        ("Archived on replan", "A newer revision replaced this one."),
        ("Explicit continuation", "You continued the run."),
        ("Human: decline", "You declined the plan."),
        ("Human: pause", "You paused the run."),
        ("Human: cancel", "You cancelled the run."),
        (
            &format!("Human approved r12 {code}"),
            "You approved revision 12 with the code 379955f7.",
        ),
        ("Hold #3: true", "You hold message #3."),
        ("Hold #3: false", "You released message #3."),
        ("Escalated #1 to human", "Question #1 now waits for you."),
        (
            "Message #1 architect → write · Question",
            "Message #1 · the architect → step 2 · question",
        ),
        (
            "Blocked audit: No link: see the brief",
            "Step 5 stopped the run: No link: see the brief",
        ),
        (
            "Architect Dispatch design · Start: it is ready",
            "The architect starts step 1: Start: it is ready",
        ),
        (
            "Architect Hold architect · Needs decision",
            "The architect waits: Needs decision",
        ),
        (
            "Architect RequestRevision architect · Two writers",
            "The architect asks for a change of the plan: Two writers",
        ),
        (
            "Architect Summarize architect · All passed",
            "The architect sums up the run: All passed",
        ),
        // A job ID in brackets after a step says nothing to the human.
        (
            "Architect Dispatch write · Step 1 (design) passed",
            "The architect starts step 2: Step 1 passed",
        ),
        ("architect started on abc", "The architect started a turn."),
        ("inspect awaiting reply", "Step 3 waits for a reply."),
        ("write resolved #3", "Step 2 closed thread #3."),
        (
            "write eased a message",
            "Step 2 waits for one answer at a time. Its new message needs no answer.",
        ),
        (
            "write lost a message · No approved route from write to nobody",
            "Step 2 wrote a message that the app left out: No approved route from write to nobody",
        ),
        (
            "Settings changed. Not saved.",
            "You changed settings. This revision is not saved yet.",
        ),
        (
            "architect kept #3",
            "The architect cannot close thread #3. Only its asker can, after an answer.",
        ),
        (
            "write repeated #3",
            "Step 2 sent message #3 twice. The app kept the first one.",
        ),
        (
            "write repaired #3",
            "Step 2 waits, so the app made question #3 one that needs an answer.",
        ),
        (
            r#"write passed · 144065a1 · ["docs/faq.md", "b.md"]"#,
            "Step 2 passed. It changed docs/faq.md, b.md.",
        ),
        (
            "audit passed · 144065a1 · []",
            "Step 5 passed. It changed no file.",
        ),
        (
            "write · The design of write is done",
            "Step 2 · The design of write is done",
        ),
        // A text of another form stays as it is.
        ("Blocked nobody: No link", "Blocked nobody: No link"),
        ("Interrupted turn. Replan.", "Interrupted turn. Replan."),
        ("Done", "Done"),
    ] {
        assert_eq!(super::draw::spoken(event, &a.run.plan.proposal), text);
    }
    // The review of a live run lists each step in order with its report.
    a.root = Some(PathBuf::from("fixture"));
    a.run.approve(&a.run.digest())?;
    a.run.summary = "Step 1 (design) is ready for human review".into();
    let task = a.run.tasks.get_mut("design").unwrap();
    task.evidence = "The template has each section.".into();
    task.changed = vec!["template.md".into()];
    task.result = "0ffb5d60".into();
    a.view = View::Brief;
    assert!(!scene(&a, 120, 36).contains("## Decisions and answers"));
    let said = crate::demo::send("assemble", "k", Kind::Decision, "Use one file.", "", 0);
    a.run.send("write", said)?;
    let review = scene(&a, 120, 36);
    for text in [
        // The summary of the architect loses a job ID in brackets.
        "Step 1 is ready for human review",
        "## Step 1 · Define the brief template.",
        "The template has each section.",
        "Changed files: template.md",
        "Result tree 0ffb5d60",
        "## Step 6 · ",
        "## Decisions and answers",
        "- #1 · Use one file.",
    ] {
        assert!(review.contains(text), "{text}\n{review}");
    }
    Ok(())
}

/// The sample with more parts. Each added part exists already, belongs to
/// one of `slices` layers and has one relationship.
fn many(parts: usize, slices: usize) -> Result<App> {
    let mut a = App::new(sample()?, None, None);
    let mut plan = a.run.plan.clone();
    for i in 5..parts {
        plan.proposal.parts.push(Part {
            id: format!("store{i}"),
            slice: format!("Layer {}", i % slices),
            name: format!("Store {i}"),
            purpose: format!("Keep the data of store {i}."),
            state: Some(crate::options::Origin::Existing),
        });
        plan.proposal.edges.push(Edge {
            from: "summary".into(),
            to: format!("store{i}"),
            relation: "reads".into(),
        });
    }
    plan.sync();
    a.run = Run::new("many".into(), 1, plan)?;
    Ok(a)
}
/// The architecture alone, in an area of the given size.
fn chart(p: &Proposal, spot: Option<usize>, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| {
        graph::draw(f, p, spot, Rect::new(0, 0, w, h));
    })
    .unwrap();
    let buffer = t.backend().buffer();
    (0..h)
        .map(|y| (0..w).map(|x| buffer[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_plan_in_review_opens_on_its_architecture() -> Result<()> {
    let mut a = App::new(sample()?, None, None);
    assert!(a.view == View::Map && a.spot().is_none());
    let first = scene(&a, 120, 36);
    for text in [
        "Board   Architecture   Plan   Messages",
        "This plan waits for your approval.",
        "Each box is a part of the solution. An arrow says what goes from one part to the other.",
        "Git snapshot",
        "existing",
        "steps 2, 3",
        "sections",
        // No box is selected: the plan of the architect and each relationship.
        "Build a Markdown review brief from a pinned Git snapshot.",
        "Git snapshot → Change summary · changes",
        "Evidence check → Change summary · feedback",
        "↑/↓ part",
    ] {
        assert!(first.contains(text), "{text}\n{first}");
    }
    assert!(!first.contains('╔') && !first.contains("Stack"));
    // An approved plan opens on its board.
    let mut run = sample()?;
    run.approve(&run.digest())?;
    assert!(App::new(run, None, None).view == View::Board);
    // The arrows go from box to box. The first step of a box is selected.
    a.walk(1);
    assert_eq!((a.spot(), a.sel), (Some(0), 1));
    let part = scene(&a, 120, 36);
    for text in [
        "Brief template · new · step 1",
        "Define sections for evidence and pending checks.",
        "Brief template → Change summary · sections",
        "Step 1 · Define the brief template.  ",
    ] {
        assert!(part.contains(text), "{text}\n{part}");
    }
    assert!(part.contains('╔') && !part.contains("feedback"));
    // A box with no step selects no step, and the arrows go around.
    a.walk(-1);
    assert_eq!((a.spot(), a.sel), (Some(4), 0));
    let part = scene(&a, 120, 36);
    assert!(part.contains("Git snapshot · existing  "));
    assert!(part.contains("Hold the pinned revision that the brief cites."));
    a.walk(1);
    assert_eq!((a.spot(), a.sel), (Some(0), 1));
    // Another view forgets the box. The up arrow then starts at the last one.
    a.sel = 0;
    a.switch(View::Map);
    assert!(a.spot().is_none());
    a.walk(-1);
    assert_eq!(a.spot(), Some(4));
    // A step selects the box of its part. A box that the plan lost is no box.
    a.sel = 3;
    assert_eq!(a.spot(), Some(1));
    (a.sel, a.spot) = (0, Some(99));
    assert!(a.spot().is_none());
    // A digit, j or k selects a step or the architect, and no box of the
    // arrows stays behind.
    a.walk(-1);
    assert_eq!((a.spot(), a.sel), (Some(4), 0));
    a.select(1);
    assert_eq!((a.spot, a.spot(), a.sel), (None, Some(0), 1));
    a.walk(-1);
    a.pick(0)?;
    assert!(a.spot().is_none() && a.sel == 0);
    // A request that went through the options names the stack of its option.
    a.run.plan.option = Some(crate::options::sample()?.choices.get("A")?.clone());
    assert!(scene(&a, 120, 36).contains("Stack · Markdown, Git"));
    a.walk(1);
    assert!(scene(&a, 120, 36).contains("Stack · Markdown, Git"));
    Ok(())
}

#[test]
fn the_architecture_fits_one_screen() -> Result<()> {
    let mut a = many(9, 4)?;
    let names: Vec<String> = a
        .run
        .plan
        .proposal
        .parts
        .iter()
        .map(|p| p.name.clone())
        .collect();
    // The smallest screen holds nine parts in short boxes. A short box has
    // its state and its steps in its border, and no arrow has a name.
    let small = scene(&a, 80, 24);
    for name in &names {
        assert!(small.contains(name.as_str()), "{name}\n{small}");
    }
    assert!(small.contains("╭ existing ─") && small.contains("─ steps 2, 3 ╯"));
    assert!(small.contains("Each box is a part of the solution. An arrow is a relationship."));
    assert!(!small.contains("Showing") && !small.contains("sections"));
    // One row is left under the map. It holds the plan, then the
    // relationships of the selected box, and the name of a box with none.
    assert!(small.contains("Build a Markdown review brief from a pinned Git snapshot."));
    a.sel = 2;
    let small = scene(&a, 80, 24);
    assert!(small.contains(" Brief template → Change summary · sections   Change summary → Brief"));
    assert!(small.contains('…') && !small.contains("Change summary · new"));
    a.run.plan.proposal.edges.clear();
    assert!(scene(&a, 80, 24).contains(" Change summary · new · steps 2, 3  "));
    // The relationships get the rows first. The name and the purpose of the
    // part take the rows that are left.
    let mut a = ui();
    a.view = View::Map;
    a.sel = 2;
    let five = scene(&a, 80, 24);
    for text in [
        " Change summary · new · steps 2, 3  ",
        "Brief template → Change summary · sections",
        "Change summary → Brief assembly · Markdown",
        "Evidence check → Change summary · feedback",
        "Git snapshot → Change summary · changes",
    ] {
        assert!(five.contains(text), "{text}\n{five}");
    }
    assert!(!five.contains("Describe the selected change"));
    a.sel = 4;
    let five = scene(&a, 80, 24);
    assert!(five.contains(" Brief assembly · new · step 4  "));
    assert!(five.contains(" Present the brief to its reviewer."));
    // Two rows hold the name and the relationships.
    let mut a = many(9, 4)?;
    a.sel = 1;
    let two = scene(&a, 80, 26);
    assert!(two.contains(" Brief template · new · step 1  "));
    assert!(two.contains(" Brief template → Change summary · sections  "));
    // A large screen has tall boxes with the state and the steps inside, and
    // the arrows between neighbours have their names.
    let large = scene(&a, 120, 40);
    for name in &names {
        assert!(large.contains(name.as_str()), "{name}\n{large}");
    }
    assert!(large.contains("║          step 1           ║") && large.contains("sections"));
    assert!(!large.contains("╭ existing"));
    // The boxes get smaller as the area does: two rows between the boxes,
    // then one row, then none. The arrows with a corner go first, then the
    // arrows between two rows.
    let p = &a.run.plan.proposal;
    let roomy = chart(p, Some(1), 78, 13);
    assert!(roomy.contains('┓') || roomy.contains('┏') || roomy.contains('┛'));
    let tight = chart(p, Some(1), 78, 11);
    assert!(tight.lines().count() == 11 && tight.contains("Store 8"));
    assert!(!tight.contains('┓') && !tight.contains('┏') && !tight.contains('┛'));
    assert!(tight.contains('▼') || tight.contains('▲'));
    let touching = chart(p, Some(1), 78, 9);
    assert!(touching.contains("Store 8") && touching.contains('▶'));
    assert!(!touching.contains('▼') && !touching.contains('▲'));
    // An area that is too small for the smallest boxes says so.
    let larger = "Make the window larger to see the architecture.";
    assert!(chart(p, None, 78, 8).contains(larger));
    assert!(chart(p, None, 40, 30).contains(&larger[..40]));
    // A wide middle column has shorter names between the boxes.
    assert!(chart(p, None, 96, 21).contains("reads"));
    Ok(())
}

#[test]
fn a_plan_with_many_parts_shows_groups() -> Result<()> {
    // Twelve parts in seven slices: a box for each slice.
    let mut a = many(12, 2)?;
    // Two parts of one slice have a relationship, which has no arrow.
    a.run.plan.proposal.edges.push(Edge {
        from: "store5".into(),
        to: "store7".into(),
        relation: "copies".into(),
    });
    let boxes = graph::spots(&a.run.plan.proposal);
    let names: Vec<&str> = boxes.iter().map(|b| b.name.as_str()).collect();
    let slices = [
        "Design", "Analysis", "Delivery", "Review", "Source", "Layer 1", "Layer 0",
    ];
    assert_eq!(names, slices);
    assert_eq!(boxes[5].parts, [5, 7, 9, 11]);
    assert_eq!(
        (&boxes[1].steps, &boxes[3].steps),
        (&vec![2, 3], &vec![5, 6])
    );
    let wide = scene(&a, 120, 40);
    for text in [
        "The plan has too many parts for one screen. Each box is a group of parts, and an arrow is a relationship.",
        "Layer 1",
        "4 parts",
        "1 part ",
        "relationships",
        "sections",
    ] {
        assert!(wide.contains(text), "{text}\n{wide}");
    }
    assert!(!wide.contains("copies") && !wide.contains("Store 5"));
    let narrow = scene(&a, 80, 24);
    assert!(narrow.contains("Each box is a group of parts. An arrow is a relationship."));
    // The arrows go from group to group. A group names its parts.
    for _ in 0..6 {
        a.walk(1);
    }
    assert_eq!((a.spot(), a.sel), (Some(5), 0));
    let group = scene(&a, 120, 40);
    assert!(group.contains("Layer 1 · 4 parts  "));
    assert!(group.contains("Parts · Store 5, Store 7, Store 9, Store 11"));
    assert!(group.contains("Analysis → Layer 1 · relationships"));
    a.sel = 2;
    let group = scene(&a, 120, 50);
    assert!(group.contains("Analysis · 1 part · steps 2, 3"));
    assert!(group.contains("Step 2 · Summarize changes in Markdown."));
    // More slices than boxes: the last box takes the slices that are left.
    let a = many(16, 11)?;
    let boxes = graph::spots(&a.run.plan.proposal);
    assert_eq!(boxes.len(), graph::MOST);
    assert_eq!(boxes[8].name, "Other parts");
    assert_eq!(boxes[8].parts.len(), 16 - 8);
    assert!(scene(&a, 80, 24).contains("Other parts"));
    Ok(())
}

#[test]
fn a_box_says_what_the_plan_does_to_its_part() -> Result<()> {
    let mut a = App::new(sample()?, None, None);
    // A plan of an older version has no state. Its box has the steps only.
    a.run.plan.proposal.parts[0].state = None;
    // A new part with no step says so, in its box and under the map.
    a.run
        .plan
        .proposal
        .jobs
        .retain(|job| job.part != "evidence");
    a.run
        .plan
        .proposal
        .jobs
        .iter_mut()
        .for_each(|job| job.needs.clear());
    // A part with many steps has their number.
    a.run
        .plan
        .proposal
        .jobs
        .iter_mut()
        .for_each(|job| job.part = "summary".into());
    a.run.plan.sync();
    a.walk(1);
    let old = scene(&a, 120, 36);
    assert!(old.contains("Brief template  ") && !old.contains("Brief template ·"));
    a.walk(1);
    let busy = scene(&a, 120, 36);
    assert!(busy.contains("Change summary · new · 4 steps"));
    assert!(busy.contains("║          4 steps          ║"));
    assert!(busy.contains("│          no step          │"));
    a.walk(1);
    a.walk(1);
    assert!(scene(&a, 120, 36).contains("Evidence check · new · no step"));
    assert_eq!(graph::places(&[]), "");
    assert_eq!(graph::places(&[4]), "step 4");
    assert_eq!(graph::places(&[4, 12]), "steps 4, 12");
    assert_eq!(graph::places(&[1, 2, 3, 4]), "4 steps");
    Ok(())
}

#[test]
fn the_order_says_what_a_step_did() -> Result<()> {
    let mut a = ui();
    a.view = View::Order;
    a.run.approve(&a.run.digest())?;
    a.sel = 1;
    let task = a.run.tasks.get_mut("design").unwrap();
    task.evidence = "The template has each section.".into();
    task.source = "144065a1".into();
    task.result = "0ffb5d60".into();
    task.changed = vec!["template.md".into()];
    let step = scene(&a, 180, 50);
    for text in [
        "Step 1 of 6 · Define the brief template.",
        "The template has each section.",
        "144065a1 → 0ffb5d60",
        "Changed [\"template.md\"]",
    ] {
        assert!(step.contains(text), "{text}\n{step}");
    }
    // The summary of a finished run comes first, with no ID in it.
    a.run.phase = Phase::Ready;
    a.run.summary = "Step 1 (design) is ready for human review".into();
    assert!(scene(&a, 180, 50).contains(" Step 1 is ready for human review  "));
    // So does the reason of a pause.
    a.run.phase = Phase::Paused;
    a.run.decision = "The architect waits for a new base.".into();
    assert!(scene(&a, 180, 50).contains(" The architect waits for a new base.  "));
    // A short plan has a low drawing with two columns.
    for size in [4, 2] {
        a.run.plan.proposal.jobs.truncate(size);
        let short = scene(&a, 120, 36);
        assert!(short.contains(&format!("Step 1 of {size}")), "{short}");
        assert!(short.contains(&format!("Step {size} ")) && !short.contains("Step 5"));
    }
    Ok(())
}
