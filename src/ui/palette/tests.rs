use super::*;
use ratatui::backend::TestBackend;

#[test]
fn commands_follow_the_active_context_and_keep_approval_explicit() -> Result<()> {
    let mut app = App::new(crate::demo::sample()?, None, None);
    let has = |scope: Scope<'_>, query: &str| scope.items().iter().any(|i| i.matches(query));
    assert!(has(Scope::Home(true), "open selected"));
    assert!(!has(Scope::Home(false), "open selected"));
    assert!(has(Scope::Revision, "changes"));
    assert!(has(Scope::Architect(false), "effort"));
    assert!(!Scope::Architect(false).browsing());
    assert!(Scope::Architect(true).browsing());
    assert!(has(Scope::Dashboard(&app), "Agent model"));
    assert!(has(Scope::Dashboard(&app), "approval"));
    assert!(has(Scope::Dashboard(&app), "nerd fonts"));
    assert!(has(Scope::Dashboard(&app), "colors"));
    assert!(has(Scope::Dashboard(&app), "view patch"));
    app.view = View::Skills;
    assert!(has(Scope::Dashboard(&app), "add custom skill"));
    assert!(!has(Scope::Dashboard(&app), "view patch"));
    for input in [
        Input::Approval,
        Input::Prompt,
        Input::Skill,
        Input::Filter,
        Input::Revision,
        Input::PlanAnswer,
        Input::Answer(5),
    ] {
        app.input = input;
        let scope = Scope::Dashboard(&app);
        assert!(!scope.browsing());
        assert!(scope.items().iter().all(|i| i.category() == "Appearance"));
    }
    app.input = Input::Browse;
    app.archived = true;
    assert!(!has(Scope::Dashboard(&app), "switch cli"));
    assert!(!has(Scope::Dashboard(&app), "remove"));
    assert!(has(Scope::Dashboard(&app), "history"));
    app.archived = false;
    app.root = Some(PathBuf::from("fixture"));
    app.view = View::Messages;
    for phase in [
        Phase::Review,
        Phase::Running,
        Phase::Paused,
        Phase::Blocked,
        Phase::Ready,
    ] {
        app.run.phase = phase;
        let scope = Scope::Dashboard(&app);
        assert!(has(scope, "filter"));
        assert!(has(scope, "hold"));
        assert_eq!(
            has(scope, "cancel run"),
            matches!(phase, Phase::Running | Phase::Paused | Phase::Blocked)
        );
        assert_eq!(has(scope, "run pause"), phase == Phase::Running);
        assert_eq!(has(scope, "json"), phase != Phase::Running);
        assert_eq!(has(scope, "effort"), phase == Phase::Review);
        assert!(!has(scope, "reset demo"));
    }
    Ok(())
}

#[test]
fn each_named_preference_accepts_its_cli_id_and_label() {
    let items = Scope::Home(false).items();
    let find = |action| items.iter().find(|item| item.action == action).unwrap();
    for (choice, label) in Choice::choices() {
        let item = find(Action::Theme(Some(choice)));
        assert!(item.matches(choice.id()) && item.matches(label));
        assert_eq!(
            (item.group, item.category()),
            ("Appearance/Theme", "Appearance")
        );
        if choice.id() == "rose-pine" {
            assert!(item.matches("rose pine"));
        }
    }
    for (font, label) in font::Font::choices() {
        let item = find(Action::Font(Some(font)));
        assert!(item.matches(font.id()) && item.matches(label));
        assert!(item.matches(&font.id().replace('-', "")));
        assert_eq!(title(item.group), "Font");
    }
    // The command that opens a chooser comes before the names in a search.
    let first = |query| {
        items
            .iter()
            .find(|item| item.matches(query))
            .unwrap()
            .action
    };
    assert_eq!(first("themes"), Action::Theme(None));
    assert_eq!(first("font"), Action::Font(None));
}

fn names(m: &Menu, items: &[Item]) -> Vec<String> {
    m.rows(items)
        .iter()
        .map(|row| match row {
            Row::Node { key, .. } => title(key).to_string(),
            Row::Leaf { item, .. } => item.label.clone(),
        })
        .collect()
}

fn shown(m: &Menu, items: &[Item], w: u16, h: u16) -> Result<String> {
    let mut term = Terminal::new(TestBackend::new(w, h))?;
    term.draw(|f| m.draw(f, &m.rows(items)))?;
    let buffer = term.backend().buffer();
    let line = |y| (0..w).map(|x| buffer[(x, y)].symbol()).collect::<String>();
    Ok((0..h).map(line).collect::<Vec<_>>().join("\n"))
}

#[test]
fn categories_open_into_pages_and_commands() -> Result<()> {
    use KeyCode::{Down, End, Enter, Left, Right, Up};
    let mut app = App::new(crate::demo::sample()?, None, None);
    let items = Scope::Dashboard(&app).items();
    let mut m = Menu::default();
    m.start(&items);
    let key =
        |m: &mut Menu, code| m.press(KeyEvent::new(code, KeyModifiers::NONE), &m.rows(&items));
    // The menu starts with its categories. One command stands for itself.
    let closed = [
        "Appearance",
        "Agent",
        "Plan",
        "Approval",
        "Reset the demo",
        "View",
        "Navigate",
        "All keys",
        "Leave the screen",
    ];
    assert_eq!(names(&m, &items), closed);
    assert_eq!(key(&mut m, Enter), None);
    let open = [
        "Appearance",
        "Theme",
        "Font",
        "Open offline gallery in browser",
    ];
    assert_eq!(names(&m, &items)[..4], open);
    assert_eq!(key(&mut m, Enter), None);
    assert_eq!(names(&m, &items), closed);
    // Right opens an entry, then steps into it.
    key(&mut m, Right);
    key(&mut m, Right);
    assert_eq!(m.selected, 1);
    m.values = vec![("Appearance/Theme", "Tokyo Night".into())];
    let tree = shown(&m, &items, 90, 30)?;
    assert!(tree.contains("▾ Appearance") && tree.contains("▸ Theme · Tokyo Night"));
    assert!(tree.contains("▸ Font") && tree.contains("→/← open, close"));
    key(&mut m, Right);
    assert_eq!(names(&m, &items)[2], "Change theme");
    assert_eq!(
        names(&m, &items).len(),
        closed.len() + 3 + Choice::choices().count() + 1
    );
    key(&mut m, Down);
    assert_eq!(key(&mut m, Enter), Some(Action::Theme(None)));
    key(&mut m, Down);
    let named = Choice::choices().next().unwrap().0;
    assert_eq!(key(&mut m, Enter), Some(Action::Theme(Some(named))));
    assert!(shown(&m, &items, 90, 30)?.contains("▾ Theme · Tokyo Night"));
    assert!(shown(&m, &items, 55, 14)?.contains("↑/↓ select    Enter run"));
    // Left returns to the page, closes it, returns to the category and closes it.
    key(&mut m, Left);
    assert_eq!(m.selected, 1);
    key(&mut m, Left);
    assert_eq!(names(&m, &items)[2], "Font");
    key(&mut m, Left);
    assert_eq!(m.selected, 0);
    key(&mut m, Left);
    assert_eq!(names(&m, &items), closed);
    key(&mut m, Left);
    key(&mut m, End);
    key(&mut m, Left);
    assert_eq!(m.selected, closed.len() - 1);
    key(&mut m, Up);
    assert_eq!(key(&mut m, Enter), Some(Action::Key(KeyCode::Char('?'))));
    // A page lists what belongs to it only where that applies.
    app.view = View::Messages;
    let items = Scope::Dashboard(&app).items();
    let m = Menu {
        open: vec!["View", "View/Messages"],
        ..Menu::default()
    };
    let listed = names(&m, &items);
    let at = listed.iter().position(|name| name == "Messages").unwrap();
    assert_eq!(
        listed[at + 1..at + 4],
        ["Messages", "Filter the messages", "Open threads only"]
    );
    // While text is typed only the appearance commands apply, so they are shown.
    app.input = Input::Prompt;
    let items = Scope::Dashboard(&app).items();
    let mut m = Menu::default();
    m.start(&items);
    assert_eq!(names(&m, &items), open);
    Ok(())
}

#[test]
fn keyboard_filtering_wraps_confirms_and_survives_resizes() -> Result<()> {
    use KeyCode::{Backspace, Char, Down, End, Enter, F, Home, Left, Right, Tab, Up};
    let app = App::new(crate::demo::sample()?, None, None);
    let items = Scope::Dashboard(&app).items();
    let mut m = Menu::default();
    let key =
        |m: &mut Menu, code| m.press(KeyEvent::new(code, KeyModifiers::NONE), &m.rows(&items));
    let count = m.rows(&items).len();
    key(&mut m, Up);
    assert_eq!(m.selected, count - 1);
    key(&mut m, Down);
    assert_eq!(m.selected, 0);
    key(&mut m, Tab);
    assert_eq!(m.selected, 1);
    key(&mut m, End);
    key(&mut m, Home);
    assert_eq!(m.selected, 0);
    // A search lists commands from every category and page.
    m.append("FoNtX");
    assert_eq!(key(&mut m, Enter), None);
    for code in [Down, Up, Left, Right] {
        key(&mut m, code);
    }
    assert!(shown(&m, &items, 90, 30)?.contains("No matches"));
    key(&mut m, Backspace);
    let found = shown(&m, &items, 90, 30)?;
    assert!(found.contains("Font         Change font") && found.contains("Enter run    Esc close"));
    let narrow = shown(&m, &items, 45, 12)?;
    assert!(!found.contains("open, close") && !narrow.contains("Font         Change font"));
    assert!(narrow.contains("Change font"));
    key(&mut m, Left);
    key(&mut m, Right);
    assert_eq!(key(&mut m, Enter), Some(Action::Font(None)));
    m.press(
        KeyEvent::new(Char('u'), KeyModifiers::CONTROL),
        &m.rows(&items),
    );
    assert!(m.query.is_empty());
    key(&mut m, Char('r'));
    m.append("eset demo");
    assert_eq!(key(&mut m, Enter), None);
    assert!(m.confirm);
    key(&mut m, Up);
    assert!(!m.confirm);
    key(&mut m, Enter);
    assert!(shown(&m, &items, 90, 30)?.contains("Enter again to confirm"));
    assert_eq!(key(&mut m, Enter), Some(Action::Key(Char('r'))));
    key(&mut m, F(1));
    assert!(!m.confirm);
    m.error = Some("Open failed".into());
    assert!(shown(&m, &items, 90, 30)?.contains("Open failed"));
    m.append(&"🗺".repeat(90));
    assert_eq!(m.query.chars().count(), 80);
    for (w, h) in [(10, 6), (32, 9), (45, 12), (90, 30)] {
        shown(&m, &items, w, h)?;
        let mut other = Menu::default();
        key(&mut other, End);
        shown(&other, &items, w, h)?;
        other.confirm = true;
        shown(&other, &items, w, h)?;
    }
    assert!(shown(&m, &items, 10, 6)?.contains("Resize"));
    assert!(toggle(KeyEvent::new(Char('p'), KeyModifiers::CONTROL)));
    assert!(!toggle(KeyEvent::new(Char('p'), KeyModifiers::NONE)));
    Ok(())
}
