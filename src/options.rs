// Three architectures for one request. The architect proposes them, and the
// human compares them, changes one by prompt and chooses one. A choice only
// starts planning. It never approves work.
use crate::model::*;
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub const IDS: [&str; 3] = ["A", "B", "C"];
/// The most words that Simplified Technical English allows in a sentence
/// that describes. The request asks the architect for 20.
const WORDS: usize = 25;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Small,
    Medium,
    Large,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Existing,
    Changed,
    New,
}
impl Origin {
    /// The state in one word, as the screen shows it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Existing => "existing",
            Self::Changed => "changed",
            Self::New => "new",
        }
    }
}
/// A language, a library, a data store or a service.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub name: String,
    pub new: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub state: Origin,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    /// A, B or C.
    pub id: String,
    /// 2 to 4 words.
    pub name: String,
    /// 1 or 2 sentences of up to 20 words each. Text after sentence 2 is cut.
    pub summary: String,
    /// Exactly 1 sentence of up to 20 words. Text after it is cut.
    pub gain: String,
    /// Exactly 1 sentence of up to 20 words. Text after it is cut.
    pub cost: String,
    /// Exactly 1 sentence of up to 20 words. Text after it is cut.
    pub risk: String,
    pub effort: Effort,
    pub stack: Vec<Tool>,
    pub parts: Vec<Component>,
    pub edges: Vec<Edge>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Alternatives {
    pub options: Vec<Alternative>,
    /// A, B or C.
    pub recommended: String,
    /// Exactly 1 sentence of up to 20 words. Text after it is cut.
    pub reason: String,
    pub questions: Vec<String>,
}
fn words(text: &str) -> usize {
    text.split_whitespace().count()
}
/// The sentences of a text. A sentence ends at a full stop, a question mark
/// or an exclamation mark that a space or the end follows.
fn sentences(text: &str) -> Vec<&str> {
    let mut list = vec![];
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let last = chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        if matches!(c, '.' | '?' | '!') && last {
            list.push(&text[start..=i]);
            start = i + 1;
        }
    }
    list.push(&text[start..]);
    list.retain(|s| !s.trim().is_empty());
    list
}
/// Hold a text to a number of sentences. A reply costs quota, so a text
/// over its limit is cut and a note says so. The reply is not refused.
fn shorten(what: &str, text: &mut String, most: usize, notes: &mut Vec<String>) {
    let list = sentences(text);
    if list.len() > most {
        let unit = if most == 1 { "sentence" } else { "sentences" };
        notes.push(format!("{what} cut to {most} {unit}"));
        *text = list[..most].concat().trim().to_string();
    }
    if sentences(text).iter().any(|s| words(s) > WORDS) {
        notes.push(format!("{what} has a sentence of more than {WORDS} words"));
    }
}
/// A short name, such as the name of an option, a part or a library.
fn label(text: &str, most: usize) -> bool {
    (1..=most).contains(&words(text)) && text.len() <= 48
}
/// A relationship that the map of an option can draw.
fn sound(parts: &[Component], edge: &Edge) -> bool {
    let known = |key: &String| parts.iter().any(|p| p.id == *key);
    let named = !edge.relation.trim().is_empty() && edge.relation.len() <= 48;
    known(&edge.from) && known(&edge.to) && named
}
/// Break a text into lines of a width. A word wider than a line is cut.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(2);
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let mut rest = word;
        while !rest.is_empty() {
            let line = lines.last_mut().unwrap();
            let gap = usize::from(!line.is_empty());
            if line.width() + gap + rest.width() <= width {
                line.push_str(&" "[..gap]);
                line.push_str(rest);
                break;
            }
            if gap == 1 {
                lines.push(String::new());
                continue;
            }
            let mut used = 0;
            let cut = rest
                .char_indices()
                .find(|(_, c)| {
                    used += c.width().unwrap_or(0);
                    used > width
                })
                .map_or(rest.len(), |(i, _)| i);
            // The word is wider than a line, so a part of it always remains.
            line.push_str(&rest[..cut]);
            rest = &rest[cut..];
            lines.push(String::new());
        }
    }
    lines
}
impl Alternative {
    pub fn count(&self, state: Origin) -> usize {
        self.parts.iter().filter(|p| p.state == state).count()
    }
    /// The parts by state, for example `1 new · 2 changed · 1 existing`.
    pub fn tally(&self) -> String {
        [Origin::New, Origin::Changed, Origin::Existing]
            .into_iter()
            .filter(|s| self.count(*s) > 0)
            .map(|s| format!("{} {}", self.count(s), s.word()))
            .collect::<Vec<_>>()
            .join(" · ")
    }
    pub fn tools(&self) -> String {
        self.stack
            .iter()
            .map(|t| format!("{}{}", t.name, if t.new { " (new)" } else { "" }))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn effort(&self) -> String {
        format!("{:?}", self.effort).to_lowercase()
    }
    /// The option in a few lines, as the plan and the approval show it.
    pub fn text(&self) -> String {
        format!(
            "{} · {} · effort {}\n{}\n+ {}\n- {}\n! {}\nStack · {}\nParts · {}",
            self.id,
            self.name,
            self.effort(),
            self.summary,
            self.gain,
            self.cost,
            self.risk,
            self.tools(),
            self.tally()
        )
    }
    /// What makes two options the same design under different names.
    fn shape(&self) -> [BTreeSet<String>; 2] {
        let fold = |names: Vec<&String>| names.into_iter().map(|n| n.to_lowercase()).collect();
        [
            fold(self.stack.iter().map(|t| &t.name).collect()),
            fold(self.parts.iter().map(|p| &p.name).collect()),
        ]
    }
    /// Cut each text at its limit. A note names each text that changed or
    /// that holds a long sentence.
    fn tidy(&mut self, notes: &mut Vec<String>) {
        let id = self.id.clone();
        shorten(&format!("{id} summary"), &mut self.summary, 2, notes);
        shorten(&format!("{id} gain"), &mut self.gain, 1, notes);
        shorten(&format!("{id} cost"), &mut self.cost, 1, notes);
        shorten(&format!("{id} risk"), &mut self.risk, 1, notes);
        // A relationship is for the map of the option only. One that names
        // an unknown part, or that has no short name, can't be drawn. It is
        // left out, and a paid reply is not refused for it.
        let before = self.edges.len();
        self.edges.retain(|edge| sound(&self.parts, edge));
        self.edges.truncate(24);
        let gone = before - self.edges.len();
        if gone > 0 {
            notes.push(format!("{id} relationships left out: {gone}"));
        }
    }
    pub fn validate(&self) -> Result<()> {
        let at = format!("Option {}", self.id);
        ensure!(
            IDS.contains(&self.id.as_str()) && label(&self.name, 5),
            "Each option needs the ID A, B or C and a name of 2 to 4 words"
        );
        let texts = [&self.summary, &self.gain, &self.cost, &self.risk];
        ensure!(
            texts.iter().all(|t| !t.trim().is_empty() && t.len() <= 600),
            "{at}: the summary, the gain, the cost and the risk each need a text of up to 600 bytes"
        );
        // One message for each rule, so the human sees what to ask for.
        let (stack, parts) = (self.stack.len(), self.parts.len());
        ensure!(
            (1..=8).contains(&stack),
            "{at} has {stack} stack items. An option names 1 to 8"
        );
        ensure!(
            (1..=9).contains(&parts),
            "{at} has {parts} parts. An option names 1 to 9"
        );
        let names = self.stack.iter().map(|t| &t.name);
        ensure!(
            names
                .chain(self.parts.iter().map(|p| &p.name))
                .all(|name| label(name, 5)),
            "{at}: each stack item and each part needs a name of 1 to 4 words and up to 48 bytes"
        );
        let mut folded = BTreeSet::new();
        ensure!(
            self.parts.iter().all(|p| {
                let key = p.id.to_ascii_lowercase();
                id(&p.id) && ![LEAD, HUMAN].contains(&key.as_str()) && folded.insert(key)
            }),
            "{at}: each part needs a short ID of its own. human and architect are taken"
        );
        ensure!(
            self.parts.iter().any(|p| p.state != Origin::Existing),
            "{at}: one part or more must be changed or new"
        );
        ensure!(
            self.edges.len() <= 24 && self.edges.iter().all(|e| sound(&self.parts, e)),
            "{at}: a relationship joins two parts of the option and has a name of up to 48 bytes"
        );
        Ok(())
    }
}
impl Alternatives {
    pub fn get(&self, option: &str) -> Result<&Alternative> {
        self.options
            .iter()
            .find(|o| o.id == option)
            .context("Choose option A, B or C")
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.options.iter().map(|o| o.id.as_str()).eq(IDS),
            "The architect must return exactly three options with the IDs A, B and C"
        );
        ensure!(
            serde_json::to_vec(self)?.len() <= 100_000
                && public_strings(&serde_json::to_value(self)?)
                && self.questions.len() <= 8,
            "Oversized or sensitive options"
        );
        for option in &self.options {
            option.validate()?;
        }
        ensure!(
            IDS.contains(&self.recommended.as_str())
                && !self.reason.trim().is_empty()
                && self.reason.len() <= 600,
            "The architect must recommend option A, B or C and give a reason of up to 600 bytes"
        );
        Ok(())
    }
    /// A note for each two options with the same stack and the same parts.
    /// A small request has one stack, so the reply is kept and the human
    /// sees the note.
    pub fn alike(&self) -> Vec<String> {
        let mut notes = vec![];
        for (i, a) in self.options.iter().enumerate() {
            for b in &self.options[i + 1..] {
                if a.shape() == b.shape() {
                    let pair = format!("Options {} and {}", a.id, b.id);
                    notes.push(format!("{pair} have the same stack and parts"));
                }
            }
        }
        // One short line says it when no option differs.
        if notes.len() == 3 {
            notes = vec!["The three options have the same stack and parts".into()];
        }
        notes
    }
    /// Cut each text of a reply at its limit and return the notes.
    pub fn tidy(&mut self) -> Vec<String> {
        let mut notes = vec![];
        for option in &mut self.options {
            option.tidy(&mut notes);
        }
        shorten("reason", &mut self.reason, 1, &mut notes);
        notes
    }
    /// The comparison as a Markdown table. With a width, each cell is wrapped
    /// so that the table fits a terminal of that width.
    pub fn markdown(&self, feature: &str, width: Option<usize>) -> String {
        let cell = |text: &str| text.replace('\n', " ").replace('|', "\\|");
        let head: Vec<_> = self
            .options
            .iter()
            .map(|o| {
                let name = cell(&format!("{} · {}", o.id, o.name));
                if o.id == self.recommended {
                    format!("**{name}**")
                } else {
                    name
                }
            })
            .collect();
        let row = |name: &str, pick: fn(&Alternative) -> String| {
            let mut cells = vec![name.to_string()];
            cells.extend(self.options.iter().map(|o| cell(&pick(o))));
            cells
        };
        let rows = [
            [vec![String::new()], head].concat(),
            row("Builds", |o| o.summary.clone()),
            row("Stack", Alternative::tools),
            row("Gain", |o| o.gain.clone()),
            row("Cost", |o| o.cost.clone()),
            row("Risk", |o| o.risk.clone()),
            row("Effort", Alternative::effort),
            row("Parts", Alternative::tally),
        ];
        let mut out = format!(
            "# Compare the options\n\nRequest: {}\n\n",
            feature.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        // The first column holds the longest row name, which is 6 wide.
        let wide = width.map(|w| (w.saturating_sub(19) / 3).max(12));
        let widths = [6, wide.unwrap_or(0), wide.unwrap_or(0), wide.unwrap_or(0)];
        for (n, cells) in rows.iter().enumerate() {
            let lines: Vec<Vec<String>> = cells
                .iter()
                .zip(widths)
                .map(|(text, w)| match wide {
                    Some(_) => wrap(text, w),
                    None => vec![text.clone()],
                })
                .collect();
            for i in 0..lines.iter().map(Vec::len).max().unwrap_or(1) {
                for (column, w) in lines.iter().zip(widths) {
                    let text = column.get(i).map_or("", String::as_str);
                    let pad = w.saturating_sub(text.width());
                    out += &format!("| {text}{} ", " ".repeat(pad));
                }
                out += "|\n";
            }
            if n == 0 {
                for w in widths {
                    out += &format!("|{}", "-".repeat(w.max(1) + 2));
                }
                out += "|\n";
            }
        }
        out + &format!("\nRecommended: {}. {}\n", self.recommended, self.reason)
    }
}
/// The options of one request, before a plan exists.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub id: String,
    pub feature: String,
    pub architect: Settings,
    pub choices: Alternatives,
    pub selected: String,
    /// Each change that the human asked for: the option and the text.
    pub prompts: Vec<[String; 2]>,
    /// The option that the last prompt replaced.
    pub before: Option<Alternative>,
    pub reported: String,
    pub tokens: u64,
    /// What the app cut from the last reply, for example `B summary cut to
    /// 2 sentences`.
    #[serde(default)]
    pub notes: Vec<String>,
}
impl Draft {
    pub fn new(
        feature: &str,
        architect: Settings,
        mut choices: Alternatives,
        reported: String,
        tokens: u64,
    ) -> Result<Self> {
        let mut notes = choices.tidy();
        notes.extend(choices.alike());
        let draft = Self {
            id: fresh_id(feature),
            feature: feature.into(),
            architect,
            selected: choices.recommended.clone(),
            choices,
            prompts: vec![],
            before: None,
            reported,
            tokens,
            notes,
        };
        draft.validate()?;
        Ok(draft)
    }
    pub fn validate(&self) -> Result<()> {
        self.choices.validate()?;
        ensure!(
            id(&self.id)
                && !self.feature.trim().is_empty()
                && self.feature.len() <= 4096
                && public(&self.feature)
                && public(&self.reported)
                && IDS.contains(&self.selected.as_str())
                && self.prompts.len() <= 64
                && self
                    .prompts
                    .iter()
                    .all(|[option, text]| IDS.contains(&option.as_str())
                        && ChangeRequest::new(text, None).is_ok())
                && self
                    .before
                    .as_ref()
                    .is_none_or(|old| old.validate().is_ok())
                && self.notes.len() <= 16
                && self.notes.iter().all(|n| public(n) && n.len() <= 80),
            "Invalid options record"
        );
        Ok(())
    }
    pub fn current(&self) -> &Alternative {
        self.choices.get(&self.selected).unwrap()
    }
    pub fn select(&mut self, option: &str) -> Result<()> {
        self.selected = self.choices.get(option)?.id.clone();
        Ok(())
    }
    /// Take the architect's reply to a prompt on the selected option. The
    /// other two options stay as they were, so the comparison stays stable.
    pub fn apply(
        &mut self,
        text: &str,
        mut reply: Alternatives,
        reported: String,
        tokens: u64,
    ) -> Result<()> {
        let mut notes = reply.tidy();
        reply.validate()?;
        ensure!(self.prompts.len() < 64, "This request holds 64 prompts");
        let text = ChangeRequest::new(text, None)?.text;
        let mut next = self.clone();
        let at = IDS.iter().position(|v| *v == self.selected).unwrap();
        // The other two options of the reply are not used, so their notes
        // say nothing about this record.
        let other = |n: &String, v: &str| v != self.selected && n.starts_with(&format!("{v} "));
        notes.retain(|n| !IDS.iter().any(|v| other(n, v)));
        let fresh = reply.options[at].clone();
        next.before = Some(std::mem::replace(&mut next.choices.options[at], fresh));
        notes.extend(next.choices.alike());
        next.notes = notes;
        next.choices.recommended = reply.recommended;
        next.choices.reason = reply.reason;
        next.choices.questions = reply.questions;
        next.prompts.push([self.selected.clone(), text]);
        next.reported = reported;
        next.tokens = self.tokens.saturating_add(tokens);
        next.validate()?;
        *self = next;
        Ok(())
    }
    /// The last prompt on the selected option, and the fields it changed.
    /// One line on what the last prompt did. An architect can return the
    /// selected option as it was, and the human paid for that reply too.
    pub fn report(&self) -> String {
        let still = self.changed().is_some_and(|(_, fields)| fields.is_empty());
        let verb = if still { "did not change" } else { "changed" };
        format!("Option {} {verb}", self.selected)
    }
    pub fn changed(&self) -> Option<(&str, Vec<&'static str>)> {
        let now = self.current();
        let [option, text] = self.prompts.last()?;
        let old = self.before.as_ref().filter(|_| *option == now.id)?;
        let fields = [
            ("name", old.name != now.name),
            ("summary", old.summary != now.summary),
            ("gain", old.gain != now.gain),
            ("cost", old.cost != now.cost),
            ("risk", old.risk != now.risk),
            ("effort", old.effort != now.effort),
            ("stack", old.stack != now.stack),
            ("parts", old.parts != now.parts || old.edges != now.edges),
        ];
        Some((
            text,
            fields
                .into_iter()
                .filter_map(|(name, differs)| differs.then_some(name))
                .collect(),
        ))
    }
}
/// The sample that the offline demo shows.
pub fn sample() -> Result<Draft> {
    let choices = serde_json::from_str(include_str!("../examples/options.json"))?;
    let architect = Settings::new(Cli::Claude);
    let mut draft = Draft::new(
        "Markdown review brief",
        architect,
        choices,
        "sample".into(),
        0,
    )?;
    draft.id = "demo".into();
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn choices() -> Alternatives {
        sample().unwrap().choices
    }
    fn refused(edit: impl FnOnce(&mut Alternatives), reason: &str) {
        let mut reply = choices();
        edit(&mut reply);
        let error = reply.validate().unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
    }
    #[test]
    fn the_sample_is_three_short_options() -> Result<()> {
        let draft = sample()?;
        assert_eq!((draft.id.as_str(), draft.selected.as_str()), ("demo", "A"));
        let a = draft.current();
        assert_eq!(a.tally(), "4 new · 1 existing");
        assert_eq!(a.tools(), "Markdown, Git");
        assert_eq!(
            draft.choices.get("C")?.tools(),
            "Markdown, JSON (new), Python (new)"
        );
        assert_eq!(a.count(Origin::Changed), 0);
        let text = a.text();
        assert!(text.starts_with("A · Template and checks · effort small\nAgents fill"));
        assert!(text.contains("\n+ Each brief") && text.contains("\nParts · 4 new · 1 existing"));
        assert!(draft.choices.get("D").is_err());
        Ok(())
    }
    #[test]
    fn a_sentence_ends_before_a_space_or_the_end() {
        assert_eq!(sentences("One. Two? Three!"), ["One.", " Two?", " Three!"]);
        assert_eq!(sentences("Version 1.2 works."), ["Version 1.2 works."]);
        assert_eq!(sentences("No full stop"), ["No full stop"]);
        assert!(sentences("  ").is_empty());
    }
    #[test]
    fn a_text_over_its_limit_is_cut_and_noted() -> Result<()> {
        let cut = |text: &str, most| {
            let (mut text, mut notes) = (text.to_string(), vec![]);
            shorten("Text", &mut text, most, &mut notes);
            (text, notes.join(" · "))
        };
        assert_eq!(cut("One. Two.", 2), ("One. Two.".into(), String::new()));
        let (text, note) = cut("One. Two. Three.", 2);
        assert_eq!(
            (text.as_str(), note.as_str()),
            ("One. Two.", "Text cut to 2 sentences")
        );
        assert_eq!(cut("One. Two.", 1).1, "Text cut to 1 sentence");
        // A long sentence stays, with a note.
        let long = format!("{}.", vec!["word"; 26].join(" "));
        assert_eq!(
            cut(&long, 1),
            (
                long.clone(),
                "Text has a sentence of more than 25 words".into()
            )
        );
        assert_eq!(cut(&long.replacen("word ", "", 1), 1).1, "");
        // A reply of the architect is cut before it is checked, so a paid
        // reply is never refused for its length.
        let mut reply = choices();
        reply.options[0].summary = "One. Two. Three.".into();
        reply.options[1].gain = "It is small. It is safe.".into();
        reply.options[2].risk = long.clone();
        reply.reason = "It is small. It is safe.".into();
        let draft = Draft::new(
            "Add search",
            Settings::new(Cli::Codex),
            reply.clone(),
            "x".into(),
            1,
        )?;
        assert_eq!(
            draft.notes,
            [
                "A summary cut to 2 sentences",
                "B gain cut to 1 sentence",
                "C risk has a sentence of more than 25 words",
                "reason cut to 1 sentence"
            ]
        );
        let options = &draft.choices.options;
        assert_eq!(options[0].summary, "One. Two.");
        assert_eq!(
            (options[1].gain.as_str(), options[2].risk.as_str()),
            ("It is small.", long.as_str())
        );
        assert_eq!(draft.choices.reason, "It is small.");
        // A prompt keeps the notes of the selected option and of the reason.
        let mut next = sample()?;
        next.select("B")?;
        next.apply("Shorter", reply, "x".into(), 1)?;
        assert_eq!(
            next.notes,
            ["B gain cut to 1 sentence", "reason cut to 1 sentence"]
        );
        assert_eq!(
            next.choices.options[0].summary,
            sample()?.choices.options[0].summary
        );
        // A stored record with a note that is no note is refused.
        next.notes = vec!["x".repeat(81)];
        assert!(next.validate().is_err());
        Ok(())
    }
    #[test]
    fn text_wraps_at_words_and_cuts_a_long_word() {
        assert_eq!(wrap("a bb ccc", 4), ["a bb", "ccc"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap("ab cdefgh ij", 3), ["ab", "cde", "fgh", "ij"]);
        assert_eq!(wrap("", 5), [""]);
        // A wide character takes two columns, and a width has a floor of two.
        assert_eq!(wrap("日本語", 4), ["日本", "語"]);
        assert_eq!(wrap("abc", 0), ["ab", "c"]);
    }
    #[test]
    fn each_rule_refuses_a_reply() {
        refused(|r| drop(r.options.pop()), "exactly three options");
        refused(|r| r.options[1].id = "D".into(), "exactly three options");
        refused(
            |r| r.questions = vec!["Why?".into(); 9],
            "Oversized or sensitive",
        );
        refused(
            |r| r.options[0].gain = "It stores password=hunter2secret safely.".into(),
            "Oversized or sensitive",
        );
        refused(
            |r| r.options[0].name = "A name of six words is long".into(),
            "a name of 2 to 4 words",
        );
        refused(
            |r| r.options[0].summary = " ".into(),
            "Option A: the summary, the gain, the cost and the risk each need a text",
        );
        refused(
            |r| r.options[1].gain = "word ".repeat(121),
            "Option B: the summary, the gain, the cost and the risk each need a text",
        );
        refused(
            |r| r.options[0].stack.clear(),
            "Option A has 0 stack items. An option names 1 to 8",
        );
        refused(
            |r| {
                let part = r.options[2].parts[0].clone();
                r.options[2].parts.resize(10, part);
            },
            "Option C has 10 parts. An option names 1 to 9",
        );
        let name = "each stack item and each part needs a name of 1 to 4 words";
        refused(
            |r| r.options[0].stack[0].name = "one two three four five six".into(),
            name,
        );
        refused(|r| r.options[0].parts[0].name = "x".repeat(49), name);
        refused(
            |r| {
                r.options[0]
                    .parts
                    .iter_mut()
                    .for_each(|p| p.state = Origin::Existing)
            },
            "Option A: one part or more must be changed or new",
        );
        let own = "Option A: each part needs a short ID of its own";
        refused(|r| r.options[0].parts[1].id = "SNAPSHOT".into(), own);
        refused(|r| r.options[0].parts[1].id = "human".into(), own);
        let joins = "Option A: a relationship joins two parts of the option";
        refused(|r| r.options[0].edges[0].to = "missing".into(), joins);
        refused(|r| r.options[0].edges[0].relation = " ".into(), joins);
        refused(|r| r.options[0].edges[0].relation = "x".repeat(49), joins);
        // A reply of the architect loses such a relationship before the
        // check, and each other relationship stays.
        let mut loose = choices();
        let count = loose.options[0].edges.len();
        assert!(count >= 2);
        loose.options[0].edges[0].to = "missing".into();
        loose.options[0].edges[1].relation = "one two three four".into();
        assert_eq!(loose.tidy(), ["A relationships left out: 1"]);
        assert_eq!(loose.options[0].edges.len(), count - 1);
        assert_eq!(loose.options[0].edges[0].relation, "one two three four");
        loose.validate().unwrap();
        // Two options with one stack and one part list are kept, with a note.
        // A small request has no three stacks.
        let mut small = choices();
        for at in [1, 2] {
            small.options[at].stack = small.options[0].stack.clone();
            small.options[at].parts = small.options[0].parts.clone();
            small.options[at].edges.clear();
        }
        small.options[2].stack[0].name = "MARKDOWN".into();
        small.validate().unwrap();
        assert_eq!(
            small.alike(),
            ["The three options have the same stack and parts"]
        );
        small.options[2].stack[0].name = "Text".into();
        assert_eq!(
            small.alike(),
            ["Options A and B have the same stack and parts"]
        );
        assert!(choices().alike().is_empty());
        refused(
            |r| r.recommended = "D".into(),
            "must recommend option A, B or C",
        );
        refused(|r| r.reason.clear(), "give a reason of up to 600 bytes");
        // An option that stands alone, as a plan stores it, needs its ID too.
        let mut alone = choices().options.remove(0);
        alone.id = "Z".into();
        assert!(alone.validate().is_err());
    }
    #[test]
    fn the_comparison_is_markdown_for_a_file_and_for_a_terminal() {
        let mut reply = choices();
        reply.options[1].gain = "One file | one reader.".into();
        let file = reply.markdown("Markdown\nreview  brief", None);
        assert!(file.starts_with("# Compare the options\n\nRequest: Markdown review brief\n\n"));
        assert!(file.contains("|        | **A · Template and checks** | B · One brief file | C · Generated report |\n|--------|---|---|---|\n"));
        assert!(file.contains("| Builds | Agents fill a Markdown template from a pinned Git snapshot. A separate check verifies each evidence link before sign-off. | One agent"));
        assert!(file.contains("| One file \\| one reader. |"));
        assert!(file.contains("| Effort | small | small | large |\n"));
        assert!(file.ends_with(
            "\nRecommended: A. It gives fixed sections and a separate check with no new tool.\n"
        ));
        for width in [56, 76, 116] {
            let screen = reply.markdown("Markdown review brief", Some(width));
            let table: Vec<_> = screen.lines().filter(|l| l.starts_with('|')).collect();
            assert!(table.len() > 12 && table.iter().all(|l| l.width() <= width.max(55)));
            assert!(
                table.iter().all(|l| l.width() == table[0].width()),
                "{screen}"
            );
            // The rule follows the heading, which wraps in a narrow table.
            let rule = table
                .iter()
                .position(|l| l.starts_with("|--------|-"))
                .unwrap();
            assert_eq!(rule == 1, width == 116);
        }
    }
    #[test]
    fn a_prompt_changes_the_selected_option_and_no_other() -> Result<()> {
        let mut draft = sample()?;
        assert!(draft.changed().is_none());
        assert!(draft.select("D").is_err());
        draft.select("B")?;
        let before = draft.clone();
        let mut reply = choices();
        reply.options[0].name = "The architect rewrote A".into();
        reply.options[1].summary = "One agent writes the brief into one file.".into();
        reply.options[1].effort = Effort::Medium;
        reply.options[1].edges.pop();
        reply.recommended = "B".into();
        reply.reason = "It is the smallest change.".into();
        reply.questions = vec!["Which file name?".into()];
        draft.apply(
            "  Keep it in one file.  ",
            reply.clone(),
            "model / low".into(),
            7,
        )?;
        assert_eq!(draft.choices.options[0], before.choices.options[0]);
        assert_eq!(draft.choices.options[2], before.choices.options[2]);
        assert_eq!(draft.before.as_ref(), Some(&before.choices.options[1]));
        assert_eq!(
            draft.prompts,
            [["B".to_string(), "Keep it in one file.".into()]]
        );
        assert_eq!((draft.tokens, draft.reported.as_str()), (7, "model / low"));
        assert_eq!(draft.choices.recommended, "B");
        assert_eq!(draft.choices.questions, ["Which file name?"]);
        let (prompt, fields) = draft.changed().unwrap();
        assert_eq!(prompt, "Keep it in one file.");
        assert_eq!(fields, ["summary", "effort", "parts"]);
        assert_eq!(draft.report(), "Option B changed");
        // The mark belongs to the option that the prompt changed.
        draft.select("A")?;
        assert!(draft.changed().is_none());
        // An architect can return the option as it was. The app says so.
        let mut still = sample()?;
        still.apply("Change nothing.", choices(), "model / low".into(), 3)?;
        assert_eq!(still.changed(), Some(("Change nothing.", vec![])));
        assert_eq!(still.report(), "Option A did not change");
        // A refused reply or prompt leaves the options as they were.
        draft.select("B")?;
        let kept = serde_json::to_string(&draft)?;
        assert!(draft.apply(" ", reply.clone(), String::new(), 1).is_err());
        let mut twin = reply.clone();
        twin.options[1].stack = twin.options[0].stack.clone();
        twin.options[1].parts = twin.options[0].parts.clone();
        twin.options[1].edges.clear();
        twin.options[0].stack.pop();
        // A changed option with the stack and the parts of another option is
        // kept, and a note says so.
        let mut copy = draft.clone();
        copy.apply("Copy A", twin, String::new(), 1)?;
        assert_eq!(
            copy.notes,
            ["Options A and B have the same stack and parts"]
        );
        let mut bad = reply.clone();
        bad.recommended = "D".into();
        assert!(draft.apply("Change", bad, String::new(), 1).is_err());
        assert_eq!(serde_json::to_string(&draft)?, kept);
        draft.prompts = vec![["B".into(), "More".into()]; 64];
        let error = draft
            .apply("One more", reply, String::new(), 1)
            .unwrap_err();
        assert_eq!(error.to_string(), "This request holds 64 prompts");
        Ok(())
    }
    #[test]
    fn a_saved_record_is_checked_again() -> Result<()> {
        let draft = sample()?;
        for edit in [
            (|d: &mut Draft| d.selected = "Z".into()) as fn(&mut Draft),
            |d| d.id = "-bad".into(),
            |d| d.feature = " ".into(),
            |d| d.prompts.push(["B".into(), " ".into()]),
            |d| d.prompts.push(["Z".into(), "Change".into()]),
            |d| {
                let mut old = d.choices.options[0].clone();
                old.summary.clear();
                d.before = Some(old);
            },
        ] {
            let mut broken = draft.clone();
            edit(&mut broken);
            let error = broken.validate().unwrap_err().to_string();
            assert_eq!(error, "Invalid options record");
        }
        let mut reply = choices();
        reply.options.pop();
        assert!(
            Draft::new(
                "Feature",
                Settings::new(Cli::Codex),
                reply,
                String::new(),
                0
            )
            .is_err()
        );
        let fresh = Draft::new(
            "Feature",
            Settings::new(Cli::Codex),
            choices(),
            "m / e".into(),
            3,
        )?;
        assert!(id(&fresh.id) && fresh.id.len() == 12 && fresh.selected == "A");
        Ok(())
    }
}
