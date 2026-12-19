// Three architectures on one screen, before a plan exists. This module draws
// and reads keys. It never talks to an architect: a step tells the caller
// what the human confirmed.
use super::*;
use crate::options::{Alternative, Draft, IDS, wrap};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Page {
    Cards,
    Compare,
    Map,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Browse,
    Prompt,
    SendPrompt,
    SendChoice,
}
/// What the human confirmed with Y, or a wish to leave.
#[derive(PartialEq, Eq, Debug)]
pub(super) enum Step {
    Stay,
    Leave,
    Change(String),
    Choose,
}
pub(super) struct Board {
    pub draft: Draft,
    pub page: Page,
    pub mode: Mode,
    pub entry: String,
    pub note: String,
    /// How far the text is scrolled. The drawing keeps it in range.
    pub scroll: Cell<u16>,
    pub focus: usize,
}
/// The lines of one option for a card of a width.
fn card(option: &Alternative, draft: &Draft, width: usize) -> Vec<(String, Style)> {
    let chosen = option.id == draft.selected;
    let mut lines = vec![(
        format!("{}  {}", option.id, option.name),
        if chosen { highlight() } else { secondary() },
    )];
    if option.id == draft.choices.recommended {
        lines.push((format!("recommended · effort {}", option.effort()), good()));
    } else {
        lines.push((format!("effort {}", option.effort()), dim()));
    }
    if chosen && let Some((_, fields)) = draft.changed() {
        let nothing = fields.is_empty();
        let mark =
            ["~ changed by your prompt", "~ your prompt changed nothing"][usize::from(nothing)];
        lines.push((mark.into(), highlight()));
    }
    // What the app changed in the reply for this option.
    let mine = format!("{} ", option.id);
    let noted = |what: &str| {
        draft
            .notes
            .iter()
            .any(|n| n.starts_with(&mine) && n.contains(what))
    };
    for (what, mark) in [
        (" cut to ", "~ shortened to the limit"),
        (" relationships left out", "~ relationships left out"),
    ] {
        if noted(what) {
            lines.push((mark.into(), dim()));
        }
    }
    lines.push((String::new(), normal()));
    let mut block = |mark: &str, text: &str, style: Style| {
        let indent = " ".repeat(mark.width());
        for (i, line) in wrap(text, width.saturating_sub(mark.width()))
            .iter()
            .enumerate()
        {
            lines.push((
                format!("{}{line}", if i == 0 { mark } else { &indent }),
                style,
            ));
        }
    };
    block("", &option.summary, normal());
    block("", "", normal());
    block("+ ", &option.gain, good());
    block("- ", &option.cost, normal());
    block("! ", &option.risk, highlight());
    block("", "", normal());
    block("Stack  ", &option.tools(), dim());
    block("Parts  ", &option.tally(), dim());
    lines
}
impl Board {
    pub fn new(draft: Draft) -> Self {
        Self {
            // What the app cut from the last reply.
            note: draft.notes.iter().map(|note| format!("{note}. ")).collect(),
            draft,
            page: Page::Cards,
            mode: Mode::Browse,
            entry: String::new(),
            scroll: Cell::new(0),
            focus: 0,
        }
    }
    fn select(&mut self, by: isize) {
        let at = IDS.iter().position(|v| *v == self.draft.selected).unwrap() as isize;
        self.draft.selected = IDS[(at + by).rem_euclid(3) as usize].into();
        self.focus = 0;
    }
    fn open(&mut self, page: Page) {
        self.page = if self.page == page { Page::Cards } else { page };
        self.scroll.set(0);
    }
    pub fn paste(&mut self, text: &str) {
        if self.mode != Mode::Prompt {
            return;
        }
        if self.entry.len() + text.len() <= 4096 {
            self.entry.push_str(text);
        } else {
            self.note = "Paste too long · a prompt holds 4096 bytes".into();
        }
    }
    pub fn key(&mut self, k: KeyEvent) -> Step {
        self.note.clear();
        match (self.mode, k.code) {
            (Mode::SendPrompt, KeyCode::Char('Y')) => return Step::Change(self.entry.clone()),
            (Mode::SendPrompt, _) => self.mode = Mode::Prompt,
            (Mode::SendChoice, KeyCode::Char('Y')) => return Step::Choose,
            (Mode::SendChoice, _) => self.mode = Mode::Browse,
            (Mode::Prompt, KeyCode::Esc) => self.mode = Mode::Browse,
            (Mode::Prompt, KeyCode::Enter) if self.entry.trim().is_empty() => {
                self.note = "Type the change first".into();
            }
            (Mode::Prompt, KeyCode::Enter) => self.mode = Mode::SendPrompt,
            (Mode::Prompt, KeyCode::Backspace) => {
                self.entry.pop();
            }
            (Mode::Prompt, KeyCode::Char('u')) if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.entry.clear();
            }
            (Mode::Prompt, KeyCode::Char(c)) if !chord(k) && self.entry.len() < 4096 => {
                self.entry.push(c);
            }
            (Mode::Prompt, _) => {}
            (_, KeyCode::Char('q')) => return Step::Leave,
            (_, KeyCode::Esc) if self.page == Page::Cards => return Step::Leave,
            (_, KeyCode::Esc) => self.open(self.page),
            (_, KeyCode::Char(c @ '1'..='3')) => {
                self.draft.selected = IDS[c as usize - '1' as usize].into();
                self.focus = 0;
            }
            (_, KeyCode::Left) => self.select(-1),
            (_, KeyCode::Right | KeyCode::Tab) => self.select(1),
            (_, KeyCode::Char('c')) => self.open(Page::Compare),
            (_, KeyCode::Char('g')) => self.open(Page::Map),
            (_, KeyCode::Char('/')) => self.mode = Mode::Prompt,
            (_, KeyCode::Enter) => self.mode = Mode::SendChoice,
            (_, KeyCode::Up) if self.page == Page::Map => {
                self.focus = self.focus.saturating_sub(1);
            }
            (_, KeyCode::Down) if self.page == Page::Map => {
                self.focus = (self.focus + 1).min(self.draft.current().parts.len() - 1);
            }
            (_, KeyCode::Up) => self.scroll.set(self.scroll.get().saturating_sub(2)),
            (_, KeyCode::Down) => self.scroll.set(self.scroll.get().saturating_add(2)),
            _ => {}
        }
        Step::Stay
    }
    /// The selected option with what the last prompt changed in it.
    fn detail(&self) -> String {
        let mut text = self.draft.current().text();
        if let Some((prompt, mut fields)) = self.draft.changed() {
            fields.extend(fields.is_empty().then_some("nothing"));
            text += &format!("\n~ Changed by your prompt: {}", fields.join(", "));
            text += &format!("\n› {prompt}");
        }
        text
    }
    pub fn draw(&self, f: &mut Frame) {
        let draft = &self.draft;
        let chosen = draft.current();
        let cli = draft.architect.cli;
        let id = &chosen.id;
        // The name alone says enough while the model and the effort are not set.
        let who = draft.architect.label();
        let who = who.strip_suffix(" / default / default").unwrap_or(&who);
        let mut aside = who.to_string();
        if draft.tokens > 0 {
            aside += &format!(" · {} tokens", draft.tokens);
        }
        let advice = format!("{cli} recommends {}.", draft.choices.recommended);
        let subline = if f.area().width >= 100 {
            format!("{advice} Your choice asks for a plan. A plan still needs your approval.")
        } else {
            advice
        };
        let asked = &draft.choices.questions;
        // A prompt is also the way to answer a question of the architect.
        let ask = if asked.is_empty() { "" } else { "answer or " };
        let hint = format!(
            "Option {id} is selected. Press / to {ask}change it with a prompt, or Enter to plan it."
        );
        let title = format!("Change option {id} · {cli}");
        let typed = format!("{}▏", self.entry);
        let send = format!("Send this change for option {id} to {cli}? It uses quota.");
        let plan =
            format!("Plan option {id} with {cli}? It uses quota. Work still needs your approval.");
        let (note, entry) = match self.mode {
            Mode::Browse => (self.note.as_str(), ("", hint.as_str(), dim())),
            Mode::Prompt if self.entry.is_empty() => (
                self.note.as_str(),
                (
                    title.as_str(),
                    "▏Describe the change, then press Enter",
                    dim(),
                ),
            ),
            Mode::Prompt => (self.note.as_str(), (title.as_str(), typed.as_str(), bold())),
            Mode::SendPrompt => (send.as_str(), (title.as_str(), typed.as_str(), bold())),
            Mode::SendChoice => (plan.as_str(), ("", hint.as_str(), dim())),
        };
        let keys: &[(&str, &str)] = match self.mode {
            Mode::Prompt => &[
                ("Enter", "confirm"),
                ("Esc", "keep the draft"),
                ("Ctrl+U", "clear"),
            ],
            Mode::SendPrompt => &[("Y", "send"), ("Esc", "edit")],
            Mode::SendChoice => &[("Y", "plan"), ("Esc", "back")],
            Mode::Browse if self.page == Page::Map => &[
                ("←/→", "option"),
                ("c", "compare"),
                ("g", "options"),
                ("/", "change"),
                ("↑/↓", "part"),
                ("Enter", "plan"),
                ("q", "leave"),
            ],
            Mode::Browse => &[
                ("←/→", "option"),
                ("c", "compare"),
                ("g", "map"),
                ("/", "change"),
                ("↑/↓", "scroll"),
                ("Enter", "plan"),
                ("q", "leave"),
            ],
        };
        let mut body = Sheet {
            name: &draft.feature,
            ends: [" · three architectures", ""],
            tabs: &[
                ("Options", self.page == Page::Cards),
                ("Compare", self.page == Page::Compare),
                ("Map", self.page == Page::Map),
            ],
            headline: "Choose one of three architectures.",
            aside: &aside,
            subline: &subline,
            note,
            entry: Some(entry),
            keys,
        }
        .draw(f);
        if body.height == 0 {
            return;
        }
        let w = body.width;
        if let Some(question) = asked.first() {
            let more = match asked.len() {
                1 => String::new(),
                n => format!("   (+{} more in c Compare)", n - 1),
            };
            body.height -= 1;
            let text = format!("? {question}{more}");
            put(f, body.x, body.bottom(), w, &text, highlight());
        }
        match self.page {
            Page::Compare => {
                let mut text = draft.choices.markdown(&draft.feature, Some(w as usize));
                for (i, question) in asked.iter().enumerate() {
                    text += if i == 0 { "\n## Questions\n" } else { "" };
                    text += &format!("- {question}\n");
                }
                panel(f, body, &text, &self.scroll);
            }
            Page::Map => {
                // The map of an option takes its rows first, eight or more.
                let text = self.detail();
                let rows: usize = text.lines().map(|l| wrap(l, w as usize).len()).sum();
                let need = graph::least(chosen.parts.len()).max(8);
                let lines = (rows as u16 + 1).min(body.height.saturating_sub(need + 2));
                let map = Rect::new(body.x, body.y + 1, w, body.height - lines - 2);
                graph::sketch(f, chosen, self.focus, map);
                let below = Rect::new(body.x, body.bottom() - lines, w, lines);
                panel(f, below, &text, &Cell::new(0));
            }
            Page::Cards => {
                // Three cards need room. A narrow terminal shows the selected one.
                let shown: Vec<&Alternative> = if w >= 86 {
                    draft.choices.options.iter().collect()
                } else {
                    vec![chosen]
                };
                let count = shown.len() as u16;
                let cw = (w - 2 * (count - 1)) / count;
                let mut deepest = 0;
                for (i, option) in shown.into_iter().enumerate() {
                    let on = option.id == draft.selected;
                    let rect = Rect::new(body.x + i as u16 * (cw + 2), body.y, cw, body.height);
                    let border = if on {
                        BorderType::Double
                    } else {
                        BorderType::Rounded
                    };
                    f.render_widget(
                        Block::bordered().border_type(border).border_style(if on {
                            highlight()
                        } else {
                            dim()
                        }),
                        rect,
                    );
                    let lines = card(option, draft, cw as usize - 4);
                    let rows = rect.height as usize - 2;
                    let skip = (self.scroll.get() as usize).min(lines.len().saturating_sub(rows));
                    deepest = deepest.max(skip);
                    for (n, (text, style)) in lines.iter().skip(skip).take(rows).enumerate() {
                        put(f, rect.x + 2, rect.y + 1 + n as u16, cw - 4, text, *style);
                    }
                }
                // The longest card sets how far the cards scroll.
                self.scroll.set(deepest as u16);
            }
        }
    }
}

#[cfg(test)]
mod tests;
