// Three architectures on one screen, before a plan exists. This module draws
// and reads keys. It never talks to an architect: a step tells the caller
// what the human confirmed.
use super::*;
use crate::options::{Alternative, Draft, IDS, wrap};
use unicode_width::UnicodeWidthChar;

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
    pub scroll: u16,
    pub focus: usize,
}
/// The end of a text that fits a width, so that a cursor stays in view.
fn tail(text: &str, width: usize) -> &str {
    let mut used = 0;
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .last()
        .map_or(text.len(), |(i, _)| i);
    &text[start..]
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
            note: draft.notes.join(" · "),
            draft,
            page: Page::Cards,
            mode: Mode::Browse,
            entry: String::new(),
            scroll: 0,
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
        self.scroll = 0;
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
            (_, KeyCode::Up) => self.scroll = self.scroll.saturating_sub(2),
            (_, KeyCode::Down) => self.scroll = self.scroll.saturating_add(2),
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
        let a = f.area();
        let w = a.width.saturating_sub(4);
        // The map of an option needs eight rows above its text.
        if a.height < 21 || w < 56 {
            put(f, 0, 0, a.width, "Enlarge the terminal to 60 × 21", bold());
            return;
        }
        let draft = &self.draft;
        let chosen = draft.current();
        let cli = draft.architect.cli;
        put(
            f,
            2,
            1,
            w,
            &format!("architecture.sh   /   {}", draft.feature),
            accent(),
        );
        let tab = |on: bool| if on { highlight() } else { bold() };
        put(f, 2, 3, 14, "1 2 3 Option", tab(self.page == Page::Cards));
        put(f, 17, 3, 9, "c Compare", tab(self.page == Page::Compare));
        put(f, 29, 3, 5, "g Map", tab(self.page == Page::Map));
        let advice = format!("{cli} recommends {}", draft.choices.recommended);
        let x = 2 + w.saturating_sub(advice.width() as u16);
        put(f, x.max(37), 3, w, &advice, good());
        let asked = &draft.choices.questions;
        let end = a.height - 5 - u16::from(!asked.is_empty());
        if let Some(question) = asked.first() {
            let more = match asked.len() {
                1 => String::new(),
                n => format!("   (+{} more in c Compare)", n - 1),
            };
            put(f, 2, end, w, &format!("? {question}{more}"), highlight());
        }
        let body = Rect::new(2, 5, w, end - 5);
        match self.page {
            Page::Compare => {
                let mut text = draft.choices.markdown(&draft.feature, Some(w as usize));
                for (i, question) in asked.iter().enumerate() {
                    text += if i == 0 { "\n## Questions\n" } else { "" };
                    text += &format!("- {question}\n");
                }
                panel(f, body, &text, self.scroll);
            }
            Page::Map => {
                let text = self.detail();
                let rows: usize = text.lines().map(|l| wrap(l, w as usize).len()).sum();
                let lines = (rows as u16 + 1).min(body.height - 10);
                let map = Rect::new(2, 6, w, body.height - lines - 2);
                graph::sketch(f, chosen, self.focus, map);
                let below = Rect::new(2, body.bottom() - lines, w, lines);
                panel(f, below, &text, 0);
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
                for (i, option) in shown.into_iter().enumerate() {
                    let on = option.id == draft.selected;
                    let rect = Rect::new(2 + i as u16 * (cw + 2), 5, cw, body.height);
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
                    let skip = (self.scroll as usize).min(lines.len().saturating_sub(rows));
                    for (n, (text, style)) in lines.iter().skip(skip).take(rows).enumerate() {
                        put(f, rect.x + 2, rect.y + 1 + n as u16, cw - 4, text, *style);
                    }
                }
            }
        }
        // The name alone says enough while the model and the effort are not set.
        let who = draft.architect.label();
        let who = who.strip_suffix(" / default / default").unwrap_or(&who);
        let mut status = format!(" {who}  ·  option {} selected  ·  not approved ", chosen.id);
        if draft.tokens > 0 {
            status += &format!(" ·  {} tokens ", draft.tokens);
        }
        let rule = "─".repeat((w as usize).saturating_sub(status.width()));
        put(f, 2, a.height - 4, w, &format!("{status}{rule}"), accent());
        let id = &chosen.id;
        // A prompt is also the way to answer a question of the architect.
        let ask = if asked.is_empty() { "" } else { "answer or " };
        let (line, style) = match self.mode {
            Mode::Browse => (
                format!("› /  {ask}change option {id} with a prompt   ·   Enter  plan option {id}"),
                dim(),
            ),
            Mode::Prompt => (
                format!("› {}▏", tail(&self.entry, w as usize - 4)),
                normal(),
            ),
            Mode::SendPrompt => (
                format!(
                    "Send this change for option {id} to {cli}? It uses quota.   Y send   Esc edit"
                ),
                highlight(),
            ),
            Mode::SendChoice => (
                format!(
                    "Plan option {id} with {cli}? It uses quota. Work still needs your approval.   Y plan   Esc back"
                ),
                highlight(),
            ),
        };
        put(f, 2, a.height - 3, w, &line, style);
        let hint = match self.mode {
            Mode::Prompt => "Enter confirm   Esc keep the draft   Ctrl+U clear",
            Mode::Browse if self.page == Page::Map => {
                "1–3 or ←/→ option   ↑/↓ part   c compare   g cards   q leave"
            }
            Mode::Browse => "1–3 or ←/→ option   ↑/↓ scroll   c compare   g map   q leave",
            _ => "",
        };
        put(f, 2, a.height - 2, w, hint, dim());
        put(f, 2, a.height - 1, w, &self.note, highlight());
    }
}

#[cfg(test)]
mod tests;
