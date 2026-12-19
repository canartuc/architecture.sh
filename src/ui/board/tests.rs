use super::*;
use crate::options::sample;
use ratatui::backend::TestBackend;

fn scene(board: &Board, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| board.draw(f)).unwrap();
    let buffer = t.backend().buffer();
    (0..h)
        .map(|y| (0..w).map(|x| buffer[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}
fn press(board: &mut Board, code: KeyCode) -> Step {
    board.key(KeyEvent::new(code, KeyModifiers::NONE))
}
fn write(board: &mut Board, text: &str) {
    for c in text.chars() {
        assert_eq!(press(board, KeyCode::Char(c)), Step::Stay);
    }
}
/// A reply to a prompt on option B.
fn changed(board: &mut Board) {
    board.draft.select("B").unwrap();
    let mut reply = board.draft.choices.clone();
    reply.options[1].cost = "The file grows with each review.".into();
    reply.questions = vec!["Which file name?".into(), "Which folder?".into()];
    board
        .draft
        .apply(
            "Use one file for each review.",
            reply,
            "model / low".into(),
            1234,
        )
        .unwrap();
}
#[test]
fn three_cards_show_each_option_and_the_selection() {
    let mut board = Board::new(sample().unwrap());
    let frame = scene(&board, 120, 34);
    for text in [
        "Markdown review brief · three architectures  ",
        "Options   Compare   Map",
        "Choose one of three architectures.",
        "  Claude Code  \n",
        "Claude Code recommends A. Your choice asks for a plan. A plan still needs your approval.",
        "║ A  Template and checks",
        "│ B  One brief file",
        "│ C  Generated report",
        "recommended · effort small",
        "+ Each brief has the same",
        "- A change to the template needs",
        "! A changed base makes the",
        "Stack  Markdown, JSON (new),",
        "Parts  4 new · 1 existing",
        "› Option A is selected. Press / to change it with a prompt, or Enter to plan it.",
        "←/→ option   c compare   g map   / change   ↑/↓ scroll   Enter plan   q leave",
    ] {
        assert!(frame.contains(text), "{text}\n{frame}");
    }
    assert!(!frame.contains("tokens") && !frame.contains("? "));
    // Each way to select an option.
    for (key, option) in [
        (KeyCode::Char('3'), "C"),
        (KeyCode::Right, "A"),
        (KeyCode::Left, "C"),
        (KeyCode::Tab, "A"),
        (KeyCode::Char('2'), "B"),
    ] {
        assert_eq!(press(&mut board, key), Step::Stay);
        assert_eq!(board.draft.selected, option);
    }
    let frame = scene(&board, 120, 34);
    assert!(frame.contains("║ B  One brief file") && frame.contains("│ A  Template and checks"));
    // A narrow terminal shows the selected card alone. A small one says so.
    let narrow = scene(&board, 80, 24);
    assert!(narrow.contains("║ B  One brief file") && !narrow.contains("Generated report"));
    // It keeps the short end of the title and the keys that matter most.
    assert!(narrow.contains("Markdown review brief · three architectures  "));
    assert!(narrow.contains("Claude Code recommends A.  "));
    let slim = scene(&board, 62, 24);
    assert!(slim.contains("←/→ option   c compare   g map   Enter plan   q leave"));
    assert!(scene(&board, 80, 20).contains("Resize to 60 × 21"));
    assert!(scene(&board, 59, 30).contains("Resize to 60 × 21"));
    // A short card scrolls, and never past its last line.
    board.draft.select("A").unwrap();
    assert!(scene(&board, 80, 21).contains("A  Template and checks"));
    for _ in 0..40 {
        press(&mut board, KeyCode::Down);
    }
    let low = scene(&board, 80, 21);
    assert!(!low.contains("A  Template and checks") && low.contains("Parts  4 new · 1 existing"));
    // The scroll stops at the end of the card, so one key goes back at once.
    let end = board.scroll.get();
    assert!(end < 20, "{end}");
    press(&mut board, KeyCode::Up);
    assert_eq!(board.scroll.get(), end - 2);
    assert_ne!(scene(&board, 80, 21), low);
    assert_eq!(press(&mut board, KeyCode::Char('x')), Step::Stay);
}
#[test]
fn the_comparison_and_the_map_are_pages_of_the_same_screen() {
    let mut board = Board::new(sample().unwrap());
    press(&mut board, KeyCode::Char('c'));
    assert_eq!(board.page, Page::Compare);
    let frame = scene(&board, 120, 34);
    assert!(frame.contains("# Compare the options"));
    assert!(frame.contains("|        | **A · Template and checks**"));
    assert!(frame.contains("| Effort | small"));
    assert!(frame.contains("Recommended: A. It gives fixed sections"));
    press(&mut board, KeyCode::Down);
    assert_eq!(board.scroll.get(), 2);
    // A text that fits the page does not scroll.
    assert!(scene(&board, 120, 34).contains("# Compare the options"));
    assert_eq!(board.scroll.get(), 0);
    // A longer text scrolls, and it stops with its last row on the last row
    // of the page. So one key goes back at once.
    press(&mut board, KeyCode::Down);
    assert!(!scene(&board, 80, 24).contains("# Compare the options"));
    for _ in 0..60 {
        press(&mut board, KeyCode::Down);
    }
    let low = scene(&board, 80, 24);
    let end = board.scroll.get();
    assert!(end < 60 && low.contains("Recommended: A."), "{end} {low}");
    press(&mut board, KeyCode::Up);
    assert_eq!(board.scroll.get(), end - 2);
    // The same key closes a page, and so does Esc.
    press(&mut board, KeyCode::Char('c'));
    assert_eq!((board.page, board.scroll.get()), (Page::Cards, 0));
    press(&mut board, KeyCode::Char('g'));
    assert_eq!(board.page, Page::Map);
    let frame = scene(&board, 120, 34);
    for text in [
        "Git snapshot",
        "existing",
        "Evidence check",
        "sections",
        "A · Template and checks · effort small",
        "Parts · 4 new · 1 existing",
        "←/→ option   c compare   g options   / change   ↑/↓ part   Enter plan   q leave",
    ] {
        assert!(frame.contains(text), "{text}\n{frame}");
    }
    // The arrows move over the parts and stop at both ends.
    press(&mut board, KeyCode::Up);
    assert_eq!(board.focus, 0);
    for _ in 0..9 {
        press(&mut board, KeyCode::Down);
    }
    assert_eq!(board.focus, 4);
    press(&mut board, KeyCode::Char('2'));
    assert_eq!(board.focus, 0);
    assert!(scene(&board, 120, 34).contains("Review brief"));
    // A small screen keeps eight rows for the map and gives the text the rest.
    let small = scene(&board, 60, 21);
    assert!(small.contains("Review brief") && small.contains("B · One brief file"));
    assert!(!small.contains("Stack · Markdown"));
    assert!(scene(&board, 60, 30).contains("Stack · Markdown"));
    assert_eq!(press(&mut board, KeyCode::Esc), Step::Stay);
    assert_eq!(board.page, Page::Cards);
    assert_eq!(press(&mut board, KeyCode::Esc), Step::Leave);
    assert_eq!(press(&mut board, KeyCode::Char('q')), Step::Leave);
}
#[test]
fn a_prompt_and_a_choice_need_a_capital_y() {
    let mut board = Board::new(sample().unwrap());
    board.paste("ignored outside the prompt");
    assert!(board.entry.is_empty());
    press(&mut board, KeyCode::Char('/'));
    assert_eq!(board.mode, Mode::Prompt);
    assert!(scene(&board, 120, 34).contains("Enter confirm   Esc keep the draft   Ctrl+U clear"));
    assert_eq!(press(&mut board, KeyCode::Enter), Step::Stay);
    assert_eq!(
        (board.mode, board.note.as_str()),
        (Mode::Prompt, "Type the change first")
    );
    assert!(scene(&board, 120, 34).contains("Type the change first"));
    // Letters are text here, never commands. A chord is neither.
    write(&mut board, "quit c g 1");
    board.key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT));
    press(&mut board, KeyCode::Left);
    press(&mut board, KeyCode::Backspace);
    assert_eq!(
        (board.entry.as_str(), board.draft.selected.as_str()),
        ("quit c g ", "A")
    );
    board.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert!(board.entry.is_empty());
    board.paste("Keep the index in memory.");
    assert!(scene(&board, 120, 34).contains("› Keep the index in memory.▏"));
    // Esc keeps the draft for later.
    press(&mut board, KeyCode::Esc);
    assert_eq!((board.mode, board.entry.len()), (Mode::Browse, 25));
    press(&mut board, KeyCode::Char('/'));
    press(&mut board, KeyCode::Enter);
    assert_eq!(board.mode, Mode::SendPrompt);
    let frame = scene(&board, 120, 34);
    for text in [
        "Send this change for option A to Claude Code? It uses quota.",
        "┏ Change option A · Claude Code ━",
        "› Keep the index in memory.▏",
        "Y send   Esc edit",
    ] {
        assert!(frame.contains(text), "{text}\n{frame}");
    }
    // Any other key returns to the text. A small y is not a confirmation.
    assert_eq!(press(&mut board, KeyCode::Char('y')), Step::Stay);
    assert_eq!(board.mode, Mode::Prompt);
    press(&mut board, KeyCode::Enter);
    let step = press(&mut board, KeyCode::Char('Y'));
    assert_eq!(step, Step::Change("Keep the index in memory.".into()));
    // A long prompt keeps its end and the cursor in view. Its box grows on
    // a tall screen, and the first row of the text has the mark.
    board.mode = Mode::Prompt;
    board.entry = format!("{}END", "long ".repeat(40));
    let frame = scene(&board, 80, 21);
    assert!(frame.contains("long END▏") && !frame.contains("› long"));
    assert_eq!(frame.matches("┃ ").count(), 2);
    let tall = scene(&board, 80, 40);
    assert!(tall.contains("long END▏") && tall.contains("┃ › long long"));
    assert_eq!(tall.matches("┃ ").count(), 6);
    board.entry.clear();
    assert!(scene(&board, 80, 24).contains("› ▏Describe the change, then press Enter"));
    board.entry = "x".repeat(4090);
    board.paste("1234567");
    assert_eq!(board.note, "Paste too long · a prompt holds 4096 bytes");
    board.paste("123456");
    press(&mut board, KeyCode::Char('z'));
    assert_eq!(board.entry.len(), 4096);
    // A choice asks once more, because planning uses quota.
    board.mode = Mode::Browse;
    press(&mut board, KeyCode::Enter);
    assert_eq!(board.mode, Mode::SendChoice);
    let frame = scene(&board, 120, 34);
    for text in [
        "Plan option A with Claude Code? It uses quota. Work still needs your approval.",
        "› Option A is selected.",
        "Y plan   Esc back",
    ] {
        assert!(frame.contains(text), "{text}\n{frame}");
    }
    assert_eq!(press(&mut board, KeyCode::Esc), Step::Stay);
    assert_eq!(board.mode, Mode::Browse);
    press(&mut board, KeyCode::Enter);
    assert_eq!(press(&mut board, KeyCode::Char('Y')), Step::Choose);
}
#[test]
fn a_changed_option_says_what_the_prompt_changed() {
    let mut board = Board::new(sample().unwrap());
    changed(&mut board);
    let frame = scene(&board, 120, 34);
    for text in [
        "~ changed by your prompt",
        "- The file grows with each",
        "  Claude Code · 1234 tokens  \n",
        "? Which file name?   (+1 more in c Compare)",
        "› Option B is selected. Press / to answer or change it with a prompt, or Enter to plan it.",
    ] {
        assert!(frame.contains(text), "{text}\n{frame}");
    }
    press(&mut board, KeyCode::Char('g'));
    let frame = scene(&board, 120, 34);
    assert!(frame.contains("~ Changed by your prompt: cost"));
    assert!(frame.contains("› Use one file for each review."));
    press(&mut board, KeyCode::Char('c'));
    let frame = scene(&board, 120, 40);
    assert!(frame.contains("## Questions") && frame.contains("- Which folder?"));
    // One question needs no count.
    board.draft.choices.questions.pop();
    let frame = scene(&board, 120, 34);
    assert!(frame.contains("? Which file name?") && !frame.contains("more in c Compare"));
    // The mark stays with option B.
    press(&mut board, KeyCode::Char('1'));
    press(&mut board, KeyCode::Char('c'));
    assert!(!scene(&board, 120, 34).contains("changed by your prompt"));
    // The card of an option says what the app changed in the reply for it.
    let mut board = Board::new(sample().unwrap());
    let frame = scene(&board, 120, 34);
    assert!(!frame.contains("~ shortened") && !frame.contains("~ relationships"));
    board.draft.notes = vec![
        "A summary cut to 2 sentences".into(),
        "A gain has a sentence of more than 25 words".into(),
        "C relationships left out: 2".into(),
    ];
    let frame = scene(&board, 120, 34);
    assert_eq!(frame.matches("~ shortened to the limit").count(), 1);
    assert_eq!(frame.matches("~ relationships left out").count(), 1);
    // A reply that returns the option as it was is not called a change.
    let mut board = Board::new(sample().unwrap());
    let reply = board.draft.choices.clone();
    let apply = board
        .draft
        .apply("Keep it.", reply, "model / low".into(), 9);
    apply.unwrap();
    let frame = scene(&board, 120, 34);
    assert!(frame.contains("~ your prompt changed nothing"));
    assert!(!frame.contains("~ changed by your prompt"));
    press(&mut board, KeyCode::Char('g'));
    assert!(scene(&board, 120, 34).contains("~ Changed by your prompt: nothing"));
}
#[test]
fn a_long_note_keeps_its_last_words() {
    // The refusal of a reply names its rule, so it can be longer than a row.
    let mut board = Board::new(sample().unwrap());
    let short = scene(&board, 100, 30);
    board.note = "Overlapping writes at src/store.rs. The jobs build_stats and wire_command both write there, and each file has one writer".into();
    let frame = scene(&board, 100, 30);
    let rows: Vec<_> = frame.lines().map(str::trim).collect();
    let first = rows
        .iter()
        .position(|r| r.starts_with("Overlapping writes at src/store.rs."));
    assert_eq!(
        rows[first.unwrap() + 1],
        "each file has one writer",
        "{frame}"
    );
    // The cards give the row to the note, and the box and the keys stay.
    assert_eq!(frame.lines().last(), short.lines().last());
    assert!(frame.contains("› Option A is selected."));
    // A note of more than three rows shows its first three.
    board.note = "word ".repeat(120);
    let frame = scene(&board, 80, 24);
    let noted = |row: &&str| row.trim().starts_with("word word");
    assert_eq!(frame.lines().filter(noted).count(), 3);
}
