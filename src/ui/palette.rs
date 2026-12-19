//! Keep palette actions on the same path as their keyboard shortcuts. In
//! particular, opening approval never supplies a confirmation or sends a prompt.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Scope<'a> {
    Home(bool),
    Dashboard(&'a App),
    Architect(bool),
    Revision,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Theme(Option<Choice>),
    Font(Option<font::Font>),
    Gallery,
    Key(KeyCode),
}

struct Item {
    /// A category, or a category and one of its pages as `Category/Page`.
    group: &'static str,
    label: String,
    shortcut: String,
    action: Action,
}

/// One line of the menu. With an empty search the menu is a tree of
/// categories and their pages. A search lists the matching commands.
#[derive(Clone, Copy)]
enum Row<'a> {
    Node {
        key: &'static str,
        depth: u16,
        count: usize,
        open: bool,
    },
    Leaf {
        item: &'a Item,
        depth: u16,
    },
}

impl Row<'_> {
    fn depth(self) -> u16 {
        match self {
            Self::Node { depth, .. } | Self::Leaf { depth, .. } => depth,
        }
    }
}

/// The last part of a group, such as `Theme` in `Appearance/Theme`.
fn title(group: &str) -> &str {
    group.rsplit('/').next().unwrap_or(group)
}

impl Item {
    fn shortcut(group: &'static str, label: impl Into<String>, key: KeyCode) -> Self {
        Self {
            group,
            label: label.into(),
            shortcut: match key {
                KeyCode::Char(' ') => "Space".into(),
                KeyCode::Char(c) => c.to_string(),
                KeyCode::Left => "←".into(),
                KeyCode::Right => "→".into(),
                KeyCode::Up => "↑".into(),
                KeyCode::Down => "↓".into(),
                KeyCode::F(n) => format!("F{n}"),
                other => format!("{other:?}"),
            },
            action: Action::Key(key),
        }
    }

    fn category(&self) -> &'static str {
        self.group.split('/').next().unwrap_or(self.group)
    }

    fn matches(&self, query: &str) -> bool {
        let (id, extra) = match self.action {
            Action::Theme(Some(choice)) => (choice.id(), "themes colors colours"),
            Action::Theme(None) => ("", "themes colors colours palette"),
            Action::Font(None) => ("", "fonts nerd typeface typography"),
            Action::Font(Some(font)) => (font.id(), "fonts typeface typography"),
            _ => ("", ""),
        };
        let compact = id.replace('-', "");
        let text = format!(
            "{} {} {} {extra} {id} {compact}",
            self.group, self.label, self.shortcut
        )
        .to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|word| text.contains(word))
    }

    fn confirm(&self) -> bool {
        matches!(
            (self.group, self.action),
            (_, Action::Key(KeyCode::Char('x' | 'w' | 'r' | 'D' | 'P')))
                | ("Approval", Action::Key(KeyCode::Char('n')))
                | ("Agent/Skills", Action::Key(KeyCode::Char('d')))
        )
    }
}

fn toggle(k: KeyEvent) -> bool {
    k.code == KeyCode::Char('p') && k.modifiers.contains(KeyModifiers::CONTROL)
}

impl Scope<'_> {
    fn browsing(self) -> bool {
        match self {
            Self::Dashboard(app) => app.input == Input::Browse,
            Self::Architect(preview) => preview,
            _ => true,
        }
    }

    fn items(self) -> Vec<Item> {
        use KeyCode::*;
        let mut items = vec![Item {
            group: "Appearance/Theme",
            label: "Change theme".into(),
            shortcut: if matches!(self, Self::Home(_) | Self::Dashboard(_)) && self.browsing() {
                "C".into()
            } else {
                String::new()
            },
            action: Action::Theme(None),
        }];
        let named = |group, label: &str, action| Item {
            group,
            label: label.into(),
            shortcut: String::new(),
            action,
        };
        for (choice, label) in Choice::choices() {
            items.push(named(
                "Appearance/Theme",
                label,
                Action::Theme(Some(choice)),
            ));
        }
        items.push(named("Appearance/Font", "Change font", Action::Font(None)));
        for (font, label) in font::Font::choices() {
            items.push(named("Appearance/Font", label, Action::Font(Some(font))));
        }
        let gallery = "Open offline gallery in browser";
        items.push(named("Appearance", gallery, Action::Gallery));
        let mut add = |group, label: &str, key| items.push(Item::shortcut(group, label, key));
        match self {
            Self::Home(has_history) => {
                add("Project", "New feature", Char('n'));
                if has_history {
                    add("Project", "Open selected plan", Enter);
                    add("Project", "Previous plan", Up);
                    add("Project", "Next plan", Down);
                }
                add("Project", "Explore offline demo", Char('d'));
                add("Project", "Quit", Char('q'));
            }
            Self::Architect(_) => {
                add("Architect", "Switch CLI", Tab);
                add("Architect", "Cycle model", F(2));
                add("Architect", "Cycle reasoning effort", F(3));
            }
            Self::Revision => {
                add("Preview", "Architecture of the proposal", Char('g'));
                add("Preview", "Order of the proposal", Char('o'));
                add("Preview", "Plan of the proposal", Char('p'));
                add("Preview", "Changes of the proposal", Char('d'));
                add("Preview", "Next step", Down);
                add("Preview", "Previous step", Up);
                add("Preview", "Change your request", Esc);
            }
            Self::Dashboard(app) if self.browsing() => {
                let phase = app.run.phase;
                let editing = !app.archived && phase == Phase::Review;
                let live = !app.archived && !app.demo();
                if !app.archived {
                    if app.planning_questions() || app.focused_question().is_some() {
                        add("Agent", "Answer the question", Enter);
                    }
                    if app.demo() || phase == Phase::Running {
                        add("Agent", "Write to the selected agent", Char('/'));
                    }
                }
                if live {
                    add("Agent", "Open the session in its CLI", Char('t'));
                }
                if editing {
                    add("Agent/Settings", "Switch CLI", Char('c'));
                    add("Agent/Settings", "Cycle model", Char('m'));
                    add("Agent/Settings", "Cycle reasoning effort", Char('e'));
                }
                add("Agent/Skills", "Skills of the selected step", Char('s'));
                if app.view == View::Skills && editing {
                    add("Agent/Skills", "Turn the skill on or off", Char(' '));
                    add("Agent/Skills", "Add custom skill", Char('+'));
                    add("Agent/Skills", "Remove custom skill", Char('d'));
                }
                if !app.archived && phase != Phase::Running {
                    add("Plan", "Change the plan with a prompt", Char('R'));
                    if !app.demo() {
                        add("Plan", "Edit the plan as JSON", Char('E'));
                    }
                    add("Plan/Template", "Edit the template", Char('T'));
                    if !app.demo() {
                        add("Plan/Template", "Use the project template", Char('P'));
                    }
                    add("Plan/Template", "Use the default template", Char('D'));
                }
                if editing {
                    add("Approval", "Read and approve the plan", Char('a'));
                    add("Approval", "Decline the plan", Char('n'));
                }
                if live {
                    if phase == Phase::Running {
                        add("Run", "Pause", Char('z'));
                    }
                    if matches!(phase, Phase::Running | Phase::Paused) {
                        add("Run", "Continue", Char('w'));
                    }
                    if matches!(phase, Phase::Running | Phase::Paused | Phase::Blocked) {
                        add("Run", "Cancel", Char('x'));
                    }
                } else if !app.archived {
                    if app.view != View::Skills && phase == Phase::Running {
                        add("Demo", "Next demo step", Char(' '));
                    }
                    add("Demo", "Reset the demo", Char('r'));
                }
                add("View", "Board", Esc);
                add("View", "Architecture of the solution", Char('g'));
                add("View", "Order of the steps", Char('o'));
                add("View", "Plan", Char('p'));
                add("View", "Review as Markdown", Char('v'));
                if app.view != View::Skills {
                    add("View", "Patch", Char('d'));
                }
                add("View", "Activity", Char('l'));
                add("View", "Questions for you", Char('!'));
                add("View/Messages", "Messages", Char('M'));
                if app.view == View::Messages {
                    add("View/Messages", "Filter the messages", Char('F'));
                    add("View/Messages", "Open threads only", Char('u'));
                    if live {
                        add("View/Messages", "Hold or release a delivery", Char('h'));
                    }
                }
                if app.view == View::Board {
                    add("Navigate", "Scroll the cards up", Up);
                    add("Navigate", "Scroll the cards down", Down);
                    add("Navigate", "Previous step", Char('k'));
                    add("Navigate", "Next step", Char('j'));
                } else {
                    add("Navigate", "Previous selection", Up);
                    add("Navigate", "Next selection", Down);
                }
                add("Navigate", "Scroll the text up", Char('K'));
                add("Navigate", "Scroll the text down", Char('J'));
                add("Navigate/History", "Go back", Left);
                add("Navigate/History", "Go forward", Right);
                add("Navigate/Select", "Architect", Char('0'));
                // A step of two digits has no single key. Its number is typed.
                for step in lanes::steps(app).iter().take(9) {
                    let label = format!("Step {} · {}", step.number, clean(&step.job.task));
                    let digit = char::from_digit(step.number as u32, 10).unwrap();
                    add("Navigate/Select", &label, Char(digit));
                }
                add("Help", "All keys", Char('?'));
                add("Project", "Leave the screen", Char('q'));
            }
            Self::Dashboard(_) => {}
        }
        items
    }

    /// Consume only the palette interaction. A colon stays literal in every editor.
    pub(super) fn resolve(
        self,
        k: KeyEvent,
        term: &mut Screen,
        backdrop: impl Fn(&mut Frame),
    ) -> Result<Option<KeyEvent>> {
        if !toggle(k) && !(self.browsing() && k.code == KeyCode::Char(':')) {
            return Ok(Some(k));
        }
        let mut items = self.items();
        // A page shows its current value, and so does the command that changes it.
        let mut state = Menu {
            values: vec![
                ("Appearance/Theme", term.theme_label().to_string()),
                ("Appearance/Font", term.fonts.label().to_string()),
            ],
            ..Menu::default()
        };
        for item in &mut items {
            match item.action {
                Action::Theme(None) => item.label += &format!(" · {}", state.values[0].1),
                Action::Font(None) => item.label += &format!(" · {}", state.values[1].1),
                _ => {}
            }
        }
        state.start(&items);
        loop {
            let rows = state.rows(&items);
            term.draw(|f| {
                backdrop(f);
                state.draw(f, &rows);
            })?;
            let key = match next_event()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => k,
                Event::Paste(text) if !state.confirm => {
                    state.append(&pasted(&text));
                    continue;
                }
                _ => continue,
            };
            if exit(key) || toggle(key) || key.code == KeyCode::Esc {
                return Ok(None);
            }
            if let Some(action) = state.press(key, &rows) {
                let result = match action {
                    Action::Key(code) => return Ok(Some(KeyEvent::new(code, KeyModifiers::NONE))),
                    Action::Theme(start) => term.pick(start, &backdrop),
                    Action::Font(start) => term.pick_font(start, &backdrop),
                    Action::Gallery => font::gallery(&[]),
                };
                if let Err(e) = result {
                    state.error = Some(clean(&e.to_string()));
                    continue;
                }
                return Ok(None);
            }
        }
    }
}

#[derive(Default)]
struct Menu {
    query: String,
    selected: usize,
    confirm: bool,
    error: Option<String>,
    /// The categories and pages that are expanded.
    open: Vec<&'static str>,
    /// The current value of a page, shown beside its name.
    values: Vec<(&'static str, String)>,
}

impl Menu {
    fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }
    /// A menu with one category has nothing to choose between, so it starts open.
    fn start(&mut self, items: &[Item]) {
        let first = items[0].category();
        if items.iter().all(|item| item.category() == first) {
            self.open.push(first);
        }
    }
    fn rows<'a>(&self, items: &'a [Item]) -> Vec<Row<'a>> {
        let mut rows = vec![];
        if self.searching() {
            let found = items.iter().filter(|item| item.matches(&self.query));
            rows.extend(found.map(|item| Row::Leaf { item, depth: 0 }));
            return rows;
        }
        let mut seen = vec![];
        for item in items {
            let category = item.category();
            if !seen.contains(&category) {
                seen.push(category);
                let inside: Vec<_> = items.iter().filter(|i| i.category() == category).collect();
                self.branch(&mut rows, category, &inside, 0);
            }
        }
        rows
    }
    /// Add a category or page and, when it is open, its entries. A single
    /// entry stands for itself.
    fn branch<'a>(
        &self,
        rows: &mut Vec<Row<'a>>,
        key: &'static str,
        inside: &[&'a Item],
        depth: u16,
    ) {
        if let [item] = inside {
            rows.push(Row::Leaf { item, depth });
            return;
        }
        let mut entries: Vec<Vec<&Item>> = vec![];
        for item in inside {
            if item.group == key {
                entries.push(vec![item]);
            } else if !entries.iter().any(|entry| entry[0].group == item.group) {
                let page = inside.iter().filter(|i| i.group == item.group);
                entries.push(page.copied().collect());
            }
        }
        let open = self.open.contains(&key);
        rows.push(Row::Node {
            key,
            depth,
            count: entries.len(),
            open,
        });
        if open {
            for entry in entries {
                self.branch(rows, entry[0].group, &entry, depth + 1);
            }
        }
    }
    fn append(&mut self, text: &str) {
        self.error = None;
        self.query
            .extend(text.chars().take(80 - self.query.chars().count()));
        self.selected = 0;
    }
    fn press(&mut self, k: KeyEvent, rows: &[Row]) -> Option<Action> {
        use KeyCode::*;
        self.error = None;
        let current = rows.get(self.selected).copied();
        if k.code == Enter {
            match current? {
                Row::Node {
                    key, open: true, ..
                } => self.open.retain(|k| *k != key),
                Row::Node { key, .. } => self.open.push(key),
                Row::Leaf { item, .. } if self.confirm || !item.confirm() => {
                    return Some(item.action);
                }
                Row::Leaf { .. } => self.confirm = true,
            }
            return None;
        }
        self.confirm = false;
        match (k.code, current) {
            (Up, Some(_)) => self.selected = (self.selected + rows.len() - 1) % rows.len(),
            (Down | Tab, Some(_)) => self.selected = (self.selected + 1) % rows.len(),
            (Home, _) => self.selected = 0,
            (End, _) => self.selected = rows.len().saturating_sub(1),
            // An open entry leads to its first line. Its lines lead back to it.
            (Right, Some(Row::Node { open: true, .. })) => self.selected += 1,
            (Right, Some(Row::Node { key, .. })) => self.open.push(key),
            (
                Left,
                Some(Row::Node {
                    key, open: true, ..
                }),
            ) => self.open.retain(|k| *k != key),
            (Left, Some(row)) => {
                let mut above = rows[..self.selected].iter();
                self.selected = above
                    .rposition(|r| r.depth() < row.depth())
                    .unwrap_or(self.selected);
            }
            (Backspace, _) => {
                self.query.pop();
                self.selected = 0;
            }
            (Char('u'), _) if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.query.clear();
                self.selected = 0;
            }
            (Char(c), _)
                if !k
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                    && !c.is_control() =>
            {
                self.append(&c.to_string())
            }
            _ => {}
        }
        None
    }
    fn draw(&self, f: &mut Frame, rows: &[Row]) {
        let a = f.area();
        if a.width < 32 || a.height < 9 {
            put(f, 0, 0, a.width, "Resize to 32 × 9 · Esc back", highlight());
            return;
        }
        let w = a.width.saturating_sub(4).clamp(32, 68);
        let h = a.height.saturating_sub(4).clamp(9, 19);
        let rect = Rect::new((a.width - w) / 2, (a.height - h) / 2, w, h);
        let (x, y) = (rect.x + 2, rect.y + 1);
        let span = w - 4;
        clear(f, rect);
        f.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .style(surface())
                .border_style(accent()),
            rect,
        );
        put(f, x, y, span, "Command palette", accent());
        let count = format!(
            "{} / {}",
            usize::from(!rows.is_empty()) + self.selected,
            rows.len()
        );
        put(
            f,
            x + span - count.len() as u16,
            y,
            count.len() as u16,
            &count,
            dim(),
        );
        let mut text = self.query.as_str();
        while text.width() > span as usize - 4 {
            text = &text[text.chars().next().unwrap().len_utf8()..];
        }
        if text.is_empty() {
            put(f, x, y + 1, span, "› Type to search…", dim());
        } else {
            put(f, x, y + 1, span, &format!("› {text}▏"), bold());
        }
        let visible = (h - 6) as usize;
        let start = (self.selected + 1).saturating_sub(visible);
        let group: u16 = if w >= 53 { 13 } else { 0 };
        if rows.is_empty() {
            put(f, x, y + 3, span, "No matches · Ctrl+U clear", highlight());
        }
        for (i, row) in rows.iter().enumerate().skip(start).take(visible) {
            let line = y + 3 + (i - start) as u16;
            let active = i == self.selected;
            let style = if active { selected_row() } else { normal() };
            if active {
                put(
                    f,
                    x - 1,
                    line,
                    span + 2,
                    &format!("›{:width$}", "", width = span as usize + 1),
                    style,
                );
            }
            let (left, label, right) = match *row {
                Row::Node {
                    key,
                    depth,
                    count,
                    open,
                } => {
                    let value = self.values.iter().find(|value| value.0 == key);
                    let value = value.map_or(String::new(), |value| format!(" · {}", value.1));
                    let mark = if open { '▾' } else { '▸' };
                    let label = format!("{mark} {}{value}", title(key));
                    (1 + depth * 2, label, count.to_string())
                }
                Row::Leaf { item, depth } if self.searching() => {
                    let name = title(item.group);
                    put(
                        f,
                        x + 1,
                        line,
                        group.saturating_sub(1),
                        name,
                        style.patch(dim()),
                    );
                    (1 + depth + group, item.label.clone(), item.shortcut.clone())
                }
                Row::Leaf { item, depth } => {
                    (3 + depth * 2, item.label.clone(), item.shortcut.clone())
                }
            };
            let key_width = right.width() as u16;
            put(
                f,
                x + left,
                line,
                span.saturating_sub(left + key_width + 1),
                &label,
                style,
            );
            let side = if matches!(row, Row::Node { .. }) {
                dim()
            } else {
                accent()
            };
            put(
                f,
                x + span - key_width,
                line,
                key_width,
                &right,
                if active { style } else { side },
            );
        }
        let hint = if let Some(error) = &self.error {
            error.as_str()
        } else if self.confirm {
            "Enter again to confirm · Esc cancel"
        } else if w < 48 {
            "↑↓ move  Enter run  Esc back"
        } else if w < 60 || self.searching() {
            "↑/↓ select    Enter run    Esc close"
        } else {
            "↑/↓ select    →/← open, close    Enter run    Esc close"
        };
        put(
            f,
            x,
            rect.bottom() - 2,
            span,
            hint,
            if self.confirm || self.error.is_some() {
                highlight()
            } else {
                dim()
            },
        );
    }
}

#[cfg(test)]
mod tests;
