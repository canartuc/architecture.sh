mod board;
mod draw;
pub(crate) mod font;
mod graph;
mod lanes;
mod palette;
mod revision;
pub(crate) mod theme;
use crate::{model::*, options::Draft, state::*, store::*, *};
use anyhow::{Context, Result, bail, ensure};
use crossterm::{
    cursor,
    event::{KeyEvent, KeyModifiers},
    terminal::{EnterAlternateScreen, LeaveAlternateScreen},
};
use draw::*;
use palette::Scope;
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Paragraph, Wrap},
};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use theme::{Choice, Screen};
use unicode_width::UnicodeWidthStr;

#[derive(Default)]
pub(crate) struct Appearance {
    theme: Option<Choice>,
    font: Option<font::Font>,
}

impl Appearance {
    pub(crate) fn parse<'a>(mut args: &'a [&'a str]) -> Result<(&'a [&'a str], Self)> {
        let mut options = Self::default();
        loop {
            let (flag, name, rest) = match args {
                [flag @ ("--theme" | "--font"), name, rest @ ..] => (*flag, *name, rest),
                [rest @ .., flag @ ("--theme" | "--font"), name]
                    if matches!(rest, ["demo" | "resume" | "new", ..]) =>
                {
                    (*flag, *name, rest)
                }
                _ => return Ok((args, options)),
            };
            if flag == "--theme" {
                ensure!(options.theme.is_none(), "Specify --theme once");
                options.theme = Some(Choice::parse(name)?);
            } else {
                ensure!(options.font.is_none(), "Specify --font once");
                options.font = Some(font::Font::parse(name)?);
            }
            args = rest;
        }
    }
}

fn save_preference(dir: &Path, key: &str, value: &str) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(file, "{value}")?;
    file.persist(dir.join(key))?;
    Ok(())
}

fn screen_mode(output: &mut impl Write, dashboard: bool) -> io::Result<()> {
    if dashboard {
        execute!(
            output,
            EnterAlternateScreen,
            EnableBracketedPaste,
            cursor::Hide
        )
    } else {
        execute!(
            output,
            crossterm::style::ResetColor,
            DisableBracketedPaste,
            LeaveAlternateScreen,
            cursor::Show
        )
    }
}
struct Raw;
impl Raw {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        screen_mode(&mut io::stdout(), true)?;
        Ok(guard)
    }
}
impl Drop for Raw {
    fn drop(&mut self) {
        let _ = screen_mode(&mut io::stdout(), false);
        let _ = terminal::disable_raw_mode();
    }
}
/// Set when the dashboard is asked to end. A process that dies inside a
/// blocking read would leave the terminal and the tab font as they are.
static QUIT: std::sync::LazyLock<std::sync::Arc<std::sync::atomic::AtomicBool>> =
    std::sync::LazyLock::new(Default::default);
fn interrupted() -> Result<()> {
    let quit = QUIT.load(std::sync::atomic::Ordering::Relaxed);
    ensure!(!quit, "Interrupted");
    Ok(())
}
fn next_event() -> Result<Event> {
    loop {
        interrupted()?;
        if event::poll(Duration::from_millis(250))? {
            return Ok(event::read()?);
        }
    }
}
/// Ctrl+Z or Alt+X is not the plain key Z or X. Arrows keep their meaning.
fn chord(k: KeyEvent) -> bool {
    matches!(k.code, KeyCode::Char(_))
        && k.modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}
/// Pasted text for a one-line field. A terminal sends a carriage return for
/// each line break, and `clean` alone would join the words around it.
fn pasted(text: &str) -> String {
    clean(&text.replace("\r\n", " ").replace(['\r', '\n', '\t'], " "))
}
fn screen(choice: Appearance, f: impl FnOnce(&mut Screen) -> Result<()>) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Open an interactive terminal"
    );
    for signal in [libc::SIGTERM, libc::SIGHUP] {
        signal_hook::flag::register(signal, QUIT.clone())?;
        signal_hook::flag::register(signal, process::STOP.clone())?;
    }
    process::end_on_hangup()?;
    let _raw = Raw::enter()?;
    let mut term = Screen::new(choice)?;
    f(&mut term)
}
fn outside<T>(term: &mut Screen, func: impl FnOnce() -> Result<T>) -> Result<T> {
    screen_mode(&mut io::stdout(), false)?;
    terminal::disable_raw_mode()?;
    let result = func();
    terminal::enable_raw_mode()?;
    screen_mode(&mut io::stdout(), true)?;
    term.clear()?;
    result
}
fn exit(k: KeyEvent) -> bool {
    k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL)
}
fn cycle(values: Vec<String>, current: &str) -> String {
    let pos = values.iter().position(|v| v == current).unwrap_or(0);
    values[(pos + 1) % values.len()].clone()
}
fn configure(s: &mut Settings, caps: &Capabilities, c: char) {
    match c {
        'c' => *s = Settings::new(s.cli.other()),
        'm' => {
            let opts = std::iter::once("default".into())
                .chain(
                    caps.models
                        .keys()
                        .filter(|v| v.as_str() != "default")
                        .cloned(),
                )
                .collect();
            s.model = cycle(opts, &s.model);
            s.effort = "default".into();
        }
        _ => {
            let opts = std::iter::once("default".into())
                .chain(caps.models.get(&s.model).into_iter().flatten().cloned())
                .collect();
            s.effort = cycle(opts, &s.effort);
        }
    }
}
fn edit(text: &str, suffix: &str) -> Result<String> {
    let file = tempfile::Builder::new().suffix(suffix).tempfile()?;
    fs::write(file.path(), text)?;
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    let mut args = editor.split_whitespace();
    ensure!(
        Command::new(args.next().context("Set EDITOR")?)
            .args(args)
            .arg(file.path())
            .status()?
            .success(),
        "Editor cancelled"
    );
    ensure!(
        file.path().metadata()?.len() <= 2_000_000,
        "Edited file too large"
    );
    Ok(fs::read_to_string(file.path())?)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Board,
    Map,
    Order,
    Plan,
    Activity,
    Diff,
    Messages,
    Questions,
    Skills,
    Approval,
    Help,
    Brief,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Input {
    Browse,
    Prompt,
    Answer(u64),
    Approval,
    Filter,
    Skill,
    Revision,
    PlanAnswer,
}
#[derive(Default)]
struct Conversation {
    draft: String,
    history: Vec<String>,
    after: usize,
}
struct App {
    run: Run,
    root: Option<PathBuf>,
    db: Option<Store>,
    sel: usize,
    /// A box of the architecture that has no step, when the arrows chose it.
    spot: Option<usize>,
    view: View,
    input: Input,
    /// How far the text of a view is scrolled. The drawing keeps it in range.
    scroll: Cell<u16>,
    focus: usize,
    entry: String,
    after: usize,
    history_offset: usize,
    filter: String,
    unresolved: bool,
    note: String,
    extra: String,
    conversations: BTreeMap<(u32, String, Cli), Conversation>,
    replies: BTreeMap<(u32, u64), String>,
    revision_drafts: BTreeMap<(u32, String), String>,
    unsaved: BTreeMap<(u32, char), String>,
    archived: bool,
    /// The saved revision under settings that changed and are not saved yet.
    /// While it is set, `run` is the next revision and exists on this screen
    /// only. A saved revision never changes, so the settings wait here.
    base: Option<Run>,
    past: Vec<Run>,
    future: Vec<Run>,
    expected: String,
    /// Alternates while a turn runs, to animate its mark.
    beat: bool,
    /// The CLIs whose models were read in this session.
    asked: BTreeSet<Cli>,
    /// How far the cards of the board are scrolled. The drawing keeps it in
    /// range, because only the drawing knows the size of the cards.
    cards: Cell<u16>,
    /// The selected step must come into view at the next drawing.
    follow: Cell<bool>,
    /// The first digit of a step number, and when it was typed.
    typed: Option<(usize, Instant)>,
}
impl App {
    fn new(run: Run, root: Option<PathBuf>, db: Option<Store>) -> Self {
        Self {
            view: Self::front(&run),
            run,
            root,
            db,
            sel: 0,
            spot: None,
            input: Input::Browse,
            scroll: Cell::new(0),
            focus: 0,
            entry: String::new(),
            after: 0,
            history_offset: 0,
            filter: String::new(),
            unresolved: false,
            note: String::new(),
            extra: String::new(),
            conversations: BTreeMap::new(),
            replies: BTreeMap::new(),
            revision_drafts: BTreeMap::new(),
            unsaved: BTreeMap::new(),
            archived: false,
            base: None,
            past: vec![],
            future: vec![],
            expected: String::new(),
            beat: false,
            asked: BTreeSet::new(),
            cards: Cell::new(0),
            follow: Cell::new(false),
            typed: None,
        }
    }
    fn demo(&self) -> bool {
        self.root.is_none()
    }
    /// A turn is running, so the screen has something to animate.
    fn moving(&self) -> bool {
        !self.archived && self.run.tasks.values().any(|t| t.status == Status::Running)
    }
    fn key(&self) -> &str {
        if self.sel == 0 {
            LEAD
        } else {
            &self.run.plan.proposal.jobs[self.sel - 1].id
        }
    }
    fn settings(&self) -> &Settings {
        if self.sel == 0 {
            &self.run.plan.architect
        } else {
            &self.run.plan.settings[self.key()]
        }
    }
    fn session(&self) -> (u32, String, Cli) {
        (self.run.revision, self.key().into(), self.settings().cli)
    }
    fn job(&self) -> Option<&Job> {
        self.run.plan.job(self.key()).ok()
    }
    /// The view that a plan opens with. A plan that waits for the approval
    /// shows its architecture first, and an approved plan shows its work.
    fn front(run: &Run) -> View {
        match run.phase {
            Phase::Review => View::Map,
            _ => View::Board,
        }
    }
    /// The selected box of the architecture: the box of the selected step,
    /// or the box without a step that the arrows chose. A digit, j or k
    /// selects a step or the architect, and the box of the arrows is gone.
    fn spot(&self) -> Option<usize> {
        let p = &self.run.plan.proposal;
        let boxes = graph::spots(p);
        let Some(job) = self.job() else {
            return self.spot.filter(|i| *i < boxes.len());
        };
        let held = |b: &graph::Spot| b.parts.iter().any(|i| p.parts[*i].id == job.part);
        boxes.iter().position(held)
    }
    /// Go to the next box of the architecture, or to the box before. The
    /// first step of the box is the selected step. A box without a step
    /// selects no step.
    fn walk(&mut self, by: isize) {
        let p = &self.run.plan.proposal;
        let boxes = graph::spots(p);
        let last = boxes.len() as isize - 1;
        let next = match self.spot() {
            Some(at) => (at as isize + by).rem_euclid(last + 1),
            None if by > 0 => 0,
            None => last,
        } as usize;
        let order = p.sequence();
        self.sel = boxes[next].steps.first().map_or(0, |n| order[n - 1] + 1);
        self.spot = Some(next);
        self.follow.set(true);
        self.scroll.set(0);
    }
    fn planning_questions(&self) -> bool {
        !self.archived
            && self.run.phase == Phase::Review
            && !self.run.plan.proposal.questions.is_empty()
    }
    fn revision_key(&self) -> (u32, String) {
        (
            self.run.revision,
            if self.input == Input::PlanAnswer {
                format!("#{}", self.focus)
            } else {
                self.key().into()
            },
        )
    }
    fn begin_revision(&mut self, answer: bool) -> Result<()> {
        if self.demo() && self.run.phase == Phase::Running {
            bail!("The demo runs. Press r to reset it. Then R shows a change of the plan.");
        }
        ensure!(
            self.run.phase != Phase::Running,
            "Pause the run with z before you change the plan."
        );
        if answer {
            let focus = if self.view == View::Questions {
                self.focus
            } else {
                0
            };
            self.switch(View::Questions);
            self.focus = focus;
            self.input = Input::PlanAnswer;
        } else {
            self.input = Input::Revision;
        }
        self.after = 0;
        self.entry = self
            .revision_drafts
            .get(&self.revision_key())
            .cloned()
            .unwrap_or_default();
        Ok(())
    }
    fn example_request(&self) -> Option<&'static str> {
        if !self.demo() || self.input != Input::Revision || !self.entry.is_empty() {
            None
        } else if self.run.phase == Phase::Blocked {
            Some(crate::demo::CORRECTION)
        } else {
            self.run
                .plan
                .part("handoff")
                .is_err()
                .then_some(crate::demo::EXAMPLE)
        }
    }
    fn propose(&mut self, term: &mut Screen) -> Result<()> {
        let request = if self.input == Input::PlanAnswer {
            ensure!(!self.entry.trim().is_empty(), "Type your answer first");
            let question = &self.run.plan.proposal.questions[self.focus];
            ChangeRequest::new(
                &format!("Question: {question}\nAnswer: {}", self.entry),
                None,
            )?
        } else {
            ChangeRequest::new(self.example_request().unwrap_or(&self.entry), self.job())?
        };
        let candidate = if let Some(root) = &self.root {
            let Some(Start::Plan(plan)) = wizard(
                term,
                root,
                self.run.plan.feature.clone(),
                Some((&self.run, &request)),
            )?
            else {
                return Ok(());
            };
            let mut plan = *plan;
            plan.inherit_preferences(&self.run.plan);
            plan.change_request = Some(request);
            Run::new(self.run.id.clone(), self.run.revision + 1, plan)?
        } else {
            crate::demo::suggestion(&self.run, request)?
        };
        if !revision::review(term, &self.run, &candidate, self.demo())? {
            return Ok(());
        }
        let key = self.key().to_owned();
        let draft = self.revision_key();
        if let (Some(db), Some(root)) = (&mut self.db, &self.root) {
            ensure!(
                git::head(root)? == candidate.plan.base,
                "HEAD changed. Preview a fresh proposal."
            );
            self.run = engine::revise(db, &self.run, candidate.plan)?;
        } else {
            self.past.push(std::mem::replace(&mut self.run, candidate));
            self.future.clear();
        }
        self.revision_drafts.remove(&draft);
        self.sel = self
            .run
            .plan
            .proposal
            .jobs
            .iter()
            .position(|j| j.id == key)
            .map_or(0, |i| i + 1);
        self.note = format!("Revision {} needs your approval.", self.run.revision);
        self.switch(Self::front(&self.run));
        Ok(())
    }
    fn questions(&self) -> Vec<&Message> {
        if self.archived || !matches!(self.run.phase, Phase::Running | Phase::Paused) {
            return vec![];
        }
        self.run
            .outstanding()
            .filter(|m| self.run.needs_human(m))
            .collect()
    }
    // Keep the displayed question and the destination of Enter in sync.
    fn focused_question(&self) -> Option<&Message> {
        if self.archived || self.run.phase != Phase::Running {
            return None;
        }
        let open = self.questions();
        if self.view == View::Questions {
            return open.get(self.focus).or_else(|| open.last()).copied();
        }
        // The question of the selected step comes before the others.
        let own = open.iter().find(|q| q.from == self.key());
        own.or_else(|| open.first()).copied()
    }
    fn begin_answer(&mut self, mid: u64) {
        self.entry = self
            .replies
            .get(&(self.run.revision, mid))
            .cloned()
            .unwrap_or_default();
        self.after = 0;
        self.scroll.set(0);
        self.input = Input::Answer(mid);
    }
    fn messages(&self) -> Vec<&Message> {
        let filter = self.filter.to_lowercase();
        self.run
            .messages
            .iter()
            .filter(|m| {
                let matched = [m.from.as_str(), &m.request.to].iter().any(|key| {
                    key.to_lowercase().contains(&filter)
                        || self.run.plan.job(key).is_ok_and(|j| {
                            let p = self.run.plan.part(&j.part).unwrap();
                            format!("{} {} {}", j.id, p.name, p.slice)
                                .to_lowercase()
                                .contains(&filter)
                        })
                });
                matched && (!self.unresolved || self.run.outstanding().any(|q| q.id == m.thread))
            })
            .collect()
    }
    fn switch(&mut self, v: View) {
        self.view = v;
        self.spot = None;
        self.scroll.set(0);
        self.focus = 0;
        self.input = Input::Browse;
        self.entry.clear();
        self.after = 0;
        self.history_offset = 0;
    }
    /// The step number of the selection, or 0 for the architect.
    fn place(&self) -> usize {
        let order = self.run.plan.proposal.sequence();
        let at = order.iter().position(|i| i + 1 == self.sel);
        at.map_or(0, |n| n + 1)
    }
    /// Select a step by its number, or the architect with 0.
    fn pick(&mut self, number: usize) -> Result<()> {
        let order = self.run.plan.proposal.sequence();
        self.sel = match number {
            0 => 0,
            n => order.get(n - 1).context("No such step")? + 1,
        };
        self.spot = None;
        self.follow.set(true);
        self.scroll.set(0);
        Ok(())
    }
    /// A digit selects a step. A second digit soon after the first makes a
    /// number of two digits, if the plan has such a step.
    fn digit(&mut self, digit: usize, before: Option<(usize, Instant)>) -> Result<()> {
        let recent = before.filter(|(_, at)| at.elapsed() < Duration::from_millis(900));
        let steps = self.run.plan.proposal.jobs.len();
        let two = recent.map(|(first, _)| first * 10 + digit);
        let two = two.filter(|n| *n <= steps);
        self.pick(two.unwrap_or(digit))?;
        if two.is_none() && digit > 0 {
            self.typed = Some((digit, Instant::now()));
        }
        Ok(())
    }
    fn select(&mut self, by: isize) {
        // Skills and the patch belong to the step that was selected.
        if matches!(self.view, View::Skills | View::Diff) {
            self.view = View::Board;
            self.focus = 0;
        }
        let max = self.run.plan.proposal.jobs.len() + 1;
        let next = (self.place() as isize + by).rem_euclid(max as isize) as usize;
        let order = self.run.plan.proposal.sequence();
        self.sel = next.checked_sub(1).map_or(0, |n| order[n] + 1);
        self.spot = None;
        self.follow.set(true);
        self.scroll.set(0);
    }
    fn refresh(&mut self) -> Result<()> {
        if let Some(db) = &self.db
            && !self.archived
        {
            let next = db.load(&self.run.id, None)?;
            if let Some(base) = &self.base {
                // Settings that are not saved yet stay while the saved
                // revision under them waits as it was.
                if next.revision == base.revision && next.phase == Phase::Review {
                    self.base = Some(next);
                    return Ok(());
                }
                self.base = None;
                self.sel = 0;
                self.switch(View::Board);
                self.run = next;
                self.note = MOVED.into();
                return Ok(());
            }
            if next.revision != self.run.revision {
                self.sel = 0;
                self.switch(View::Board);
                self.note = "The plan has a newer revision. The screen shows it now.".into();
            }
            // A note about a run that goes on is old when the run stops.
            let stopped = self.run.phase == Phase::Running || self.note == STARTED;
            if next.phase != Phase::Running && stopped {
                self.note.clear();
            }
            self.run = next;
            // A question for the human says more than the note of the start.
            if self.note == STARTED && !self.questions().is_empty() {
                self.note.clear();
            }
        }
        Ok(())
    }
    fn poll_changes(&mut self, last_version: &mut u64, time: u64) -> Result<bool> {
        let db = self.db.as_mut().context("Missing project history")?;
        let version = db.version()?;
        if version == *last_version {
            if self.run.phase != Phase::Running || self.run.expired(time).is_empty() {
                return Ok(false);
            }
            db.change(&self.run.id, self.run.revision, |s| {
                if s.active() {
                    s.expire(time);
                }
                Ok(())
            })?;
        }
        *last_version = version;
        self.refresh()?;
        Ok(true)
    }
    /// Hold a change of the agent settings or of the skills. Each key
    /// changes the plan on this screen only, and the next action that saves
    /// or sends writes all of them as one revision.
    fn tune(&mut self, mut plan: Plan) -> Result<()> {
        ensure!(self.run.phase == Phase::Review, FIXED);
        plan.sync();
        let new = serde_json::to_value(&plan)?;
        if new == serde_json::to_value(&self.run.plan)? {
            self.note = "Nothing changed. The revision stays.".into();
            return Ok(());
        }
        // The key can choose the saved settings again.
        let again = |saved: &mut Run| serde_json::to_value(&saved.plan).ok() == Some(new);
        if let Some(saved) = self.base.take_if(again) {
            self.note = format!(
                "The settings are as saved. Revision {} stays.",
                saved.revision
            );
            self.run = saved;
            return Ok(());
        }
        let saved = self.base.as_ref().unwrap_or(&self.run);
        let mut next = Run::new(saved.id.clone(), saved.revision + 1, plan)?;
        next.event("Settings changed. Not saved.");
        let shown = std::mem::replace(&mut self.run, next);
        self.base.get_or_insert(shown);
        self.note = format!("Revision {} is not saved yet.", self.run.revision);
        Ok(())
    }
    /// Save the settings that changed as one revision.
    fn keep(&mut self) -> Result<()> {
        let Some(base) = self.base.take() else {
            return Ok(());
        };
        // Whatever the store answers, the screen shows a saved revision
        // again. The store refuses if another window changed that revision.
        let next = std::mem::replace(&mut self.run, base);
        if let Some(db) = &mut self.db {
            let saved = engine::revise(db, &self.run, next.plan);
            self.run = saved.context("Your settings were not saved")?;
        } else {
            self.past.push(std::mem::replace(&mut self.run, next));
            self.future.clear();
        }
        self.note = format!("Your settings are saved as revision {}.", self.run.revision);
        Ok(())
    }
    fn replace(&mut self, mut plan: Plan) -> Result<()> {
        ensure!(
            self.run.phase != Phase::Running,
            "Pause the run with z before you change the plan."
        );
        self.keep()?;
        plan.sync();
        plan.validate()?;
        // A new revision archives this one, its approval and its progress.
        // An unchanged plan is worth that only to restart a run that ended.
        if matches!(self.run.phase, Phase::Review | Phase::Paused)
            && serde_json::to_value(&plan)? == serde_json::to_value(&self.run.plan)?
        {
            self.note = "Nothing changed. The revision stays.".into();
            return Ok(());
        }
        if let Some(db) = &mut self.db {
            self.run = engine::revise(db, &self.run, plan)?;
        } else {
            self.past.push(self.run.clone());
            self.future.clear();
            self.run = Run::new(self.run.id.clone(), self.run.revision + 1, plan)?;
        }
        self.sel = self.sel.min(self.run.plan.proposal.jobs.len());
        self.note = format!("Revision {} needs your approval.", self.run.revision);
        Ok(())
    }
    /// Reopen text that failed to parse or validate, so one typo does not
    /// cost the whole edit. Cancelling the editor drops that text.
    fn edit_kept(&mut self, term: &mut Screen, kind: char, now: &str, ext: &str) -> Result<String> {
        let key = (self.run.revision, kind);
        let seed = self.unsaved.remove(&key).unwrap_or_else(|| now.into());
        let edited = outside(term, || edit(&seed, ext))?;
        self.unsaved.insert(key, edited.clone());
        Ok(edited)
    }
    fn start(&mut self) -> Result<()> {
        if let Some(root) = &self.root {
            let mut child = Command::new(std::env::current_exe()?)
                .current_dir(root)
                .args(["runner", &self.run.id])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            self.note = STARTED.into();
        }
        Ok(())
    }
    fn approve(&mut self) -> Result<()> {
        ensure!(
            self.entry == self.expected[..8],
            "Type the eight displayed characters exactly"
        );
        if let (Some(db), Some(root)) = (&mut self.db, &self.root) {
            authorize(db, root, &self.run, &self.expected)?;
            self.refresh()?;
            self.start()?;
        } else {
            self.past.push(self.run.clone());
            self.future.clear();
            self.run.approve(&self.expected)?;
        }
        self.switch(View::Board);
        Ok(())
    }
    fn step(&mut self) -> Result<()> {
        ensure!(
            self.demo(),
            "Space is a key of the demo. A real run goes on by itself."
        );
        let before = self.run.clone();
        crate::demo::step(&mut self.run)?;
        self.past.push(before);
        self.future.clear();
        Ok(())
    }
    fn toggle(&mut self, c: char) -> Result<()> {
        ensure!(self.run.phase == Phase::Review, FIXED);
        let mut p = self.run.plan.clone();
        let cli = if c == 'c' {
            self.settings().cli.other()
        } else {
            self.settings().cli
        };
        // Ask each CLI once in a session. A saved list can be older than the
        // installed CLI or this app, and would offer what approval refuses.
        if !self.demo() && !self.asked.contains(&cli) {
            p.capabilities.insert(cli, provider::discover(cli)?);
            self.asked.insert(cli);
        }
        let caps = p.capabilities.get(&cli).cloned().unwrap_or_default();
        let s = if self.sel == 0 {
            &mut p.architect
        } else {
            p.settings.get_mut(self.key()).unwrap()
        };
        configure(s, &caps, c);
        if self.sel > 0 {
            p.proposal.jobs[self.sel - 1].cli = s.cli;
        }
        self.tune(p)?;
        // A long task pushes the requested settings out of the detail pane,
        // so say what the key just chose.
        self.note = format!("{} · {}", self.settings().label(), self.note);
        Ok(())
    }
    fn edit_skill(&mut self, key: char) -> Result<()> {
        let mut p = self.run.plan.clone();
        let part = &self
            .job()
            .context("Select a step first. The architect has no skills.")?
            .part;
        let skills = p.skills.get_mut(part).unwrap();
        let mut focus = self.focus;
        match key {
            ' ' => skills[self.focus].enabled = !skills[self.focus].enabled,
            'd' => {
                ensure!(
                    self.focus >= 2,
                    "A standard skill stays in the list. Space turns it off."
                );
                skills.remove(self.focus);
                focus -= 1;
            }
            _ => {
                let value = self.entry.trim();
                let (name, text) = if let Some((name, body)) = value.split_once('=') {
                    (name.trim().to_string(), body.trim().to_string())
                } else {
                    let path = Path::new(value);
                    ensure!(
                        path.extension().is_some_and(|s| s == "md")
                            && path.is_file()
                            && path.metadata()?.len() <= 65536,
                        "Use Name = instructions or a local .md file"
                    );
                    (
                        path.file_stem().unwrap().to_string_lossy().into(),
                        fs::read_to_string(path)?,
                    )
                };
                skills.push(Skill {
                    name,
                    text,
                    enabled: true,
                });
                focus = skills.len() - 1;
            }
        }
        self.tune(p)?;
        self.focus = focus;
        Ok(())
    }
    fn prompt(&mut self) -> Result<()> {
        ensure!(
            !self.entry.trim().is_empty() && self.entry.len() <= 4096 && public(&self.entry),
            "Empty, sensitive or oversized input"
        );
        let body = self.entry.clone();
        match self.input {
            Input::Prompt => {
                let key = self.key().to_string();
                if let Some(db) = &mut self.db {
                    ensure!(
                        self.run.active(),
                        "No live run. Use R for a new plan or t for a stopped session."
                    );
                    ensure!(
                        self.run.tasks[&key].status != Status::Passed || key == LEAD,
                        "Completed. Use t to resume explicitly."
                    );
                    db.change(&self.run.id, self.run.revision, |s| {
                        s.human(&key, body.clone(), 0)
                    })?;
                    self.note = "The message waits for the next turn. M shows the delivery.".into();
                } else {
                    self.note = "The demo kept your message. No model is called.".into();
                }
                let c = self.conversations.entry(self.session()).or_default();
                c.history.push(body);
                if c.history.len() > 100 {
                    c.history.remove(0);
                }
                c.draft.clear();
                c.after = 0;
            }
            Input::Approval => self.approve()?,
            Input::Answer(q) => {
                let sender = self
                    .run
                    .question(q)
                    .context("Question changed. Check the current questions before replying.")?
                    .from
                    .clone();
                if let Some(db) = &mut self.db {
                    answer(db, &self.run, q, &body)?;
                    self.refresh()?;
                    if self.db.as_ref().unwrap().lock(&self.run.id).is_ok() {
                        self.start()?;
                    }
                } else {
                    self.past.push(self.run.clone());
                    self.future.clear();
                    self.run.ack(HUMAN, &[q]);
                    self.run.human(&sender, body, q)?;
                }
                self.replies.remove(&(self.run.revision, q));
                self.switch(View::Board);
                let who = lanes::name(&lanes::steps(self), &sender);
                self.note = if self.demo() {
                    format!("Your answer went to {who}. Press Space for the next demo step.")
                } else {
                    format!("Your answer went to {who}. M shows the delivery.")
                };
            }
            Input::Filter => {
                self.filter = body;
                self.focus = 0;
                self.scroll.set(0);
            }
            Input::Skill => self.edit_skill('+')?,
            Input::Revision | Input::PlanAnswer => bail!("Preview your changes before saving"),
            Input::Browse => {}
        }
        self.input = Input::Browse;
        self.entry.clear();
        self.after = 0;
        self.refresh()
    }
    fn save_prompt(&mut self) {
        let c = self.conversations.entry(self.session()).or_default();
        c.draft.clone_from(&self.entry);
        c.after = self.after;
    }
    fn load_prompt(&mut self) {
        let c = self.conversations.entry(self.session()).or_default();
        self.entry.clone_from(&c.draft);
        self.after = c.after;
        self.history_offset = 0;
        self.input = Input::Prompt;
    }
    fn cursor(&self) -> usize {
        let n = self.entry.chars().count().saturating_sub(self.after);
        self.entry
            .char_indices()
            .nth(n)
            .map_or(self.entry.len(), |(i, _)| i)
    }
    fn prompt_history(&self) -> Vec<String> {
        if self.demo() {
            return self
                .conversations
                .get(&self.session())
                .into_iter()
                .flat_map(|c| c.history.iter())
                .map(|v| format!("You › {v}"))
                .collect();
        }
        let steps = lanes::steps(self);
        self.run
            .messages
            .iter()
            .filter(|m| {
                (m.from == HUMAN && m.request.to == self.key())
                    || (m.from == self.key() && m.request.to == HUMAN)
            })
            .map(|m| {
                let who = capital(&lanes::name(&steps, &m.from));
                let status = if m.held {
                    "held"
                } else if m.delivered {
                    "delivered"
                } else {
                    "queued"
                };
                format!("{who} › {status} · {}", m.request.body)
            })
            .collect()
    }
    fn typing(&mut self, k: KeyEvent) -> Result<()> {
        match k.code {
            KeyCode::Esc => {
                if let Input::Answer(mid) = self.input {
                    self.replies
                        .insert((self.run.revision, mid), self.entry.clone());
                }
                if self.input == Input::Prompt {
                    self.save_prompt();
                }
                if matches!(self.input, Input::Revision | Input::PlanAnswer) {
                    self.revision_drafts
                        .insert(self.revision_key(), self.entry.clone());
                }
                if self.input == Input::Approval {
                    self.switch(View::Board);
                }
                self.input = Input::Browse;
                self.entry.clear();
                self.after = 0;
            }
            KeyCode::Enter => self.prompt()?,
            KeyCode::Backspace => {
                if let Some((i, _)) = self.entry[..self.cursor()].char_indices().next_back() {
                    self.entry.remove(i);
                }
            }
            KeyCode::Delete if self.after > 0 => {
                self.entry.remove(self.cursor());
                self.after -= 1;
            }
            KeyCode::Left => self.after = (self.after + 1).min(self.entry.chars().count()),
            KeyCode::Right => self.after = self.after.saturating_sub(1),
            // A Mac laptop has no Home, End or Page keys. Control with A or E
            // and the arrows do the same work, and the hints name only those.
            KeyCode::Home => self.after = self.entry.chars().count(),
            KeyCode::End => self.after = 0,
            KeyCode::Char('a') if k.modifiers == KeyModifiers::CONTROL => {
                self.after = self.entry.chars().count()
            }
            KeyCode::Char('e') if k.modifiers == KeyModifiers::CONTROL => self.after = 0,
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                let back = matches!(k.code, KeyCode::Up | KeyCode::PageUp);
                let arrow = matches!(k.code, KeyCode::Up | KeyCode::Down);
                let shifted = k.modifiers.contains(KeyModifiers::SHIFT);
                if self.input != Input::Prompt {
                    self.page(!back);
                } else if arrow && !shifted {
                    self.save_prompt();
                    self.select(if back { -1 } else { 1 });
                    self.load_prompt();
                } else if back {
                    let most = self.prompt_history().len().saturating_sub(3);
                    self.history_offset = (self.history_offset + 3).min(most);
                } else {
                    self.history_offset = self.history_offset.saturating_sub(3);
                }
            }
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.entry.clear();
                self.after = 0;
            }
            KeyCode::Char(c)
                if !c.is_control()
                    && !chord(k)
                    && self.entry.len() + c.len_utf8() <= 4096
                    && (self.input != Input::Approval
                        || (k.modifiers.is_empty()
                            && c.is_ascii_hexdigit()
                            && self.entry.len() < 8)) =>
            {
                self.entry.insert(self.cursor(), c)
            }
            _ => {}
        }
        Ok(())
    }
    fn page(&mut self, down: bool) {
        let step = |at: u16| match down {
            true => at.saturating_add(3),
            false => at.saturating_sub(3),
        };
        // On the board only the cards scroll.
        if self.view == View::Board && self.input == Input::Browse {
            self.cards.set(step(self.cards.get()));
        } else {
            self.scroll.set(step(self.scroll.get()));
        }
    }
    fn history(&mut self, forward: bool) -> Result<()> {
        if let Some(db) = &self.db {
            let latest = db.load(&self.run.id, None)?;
            let rev = if forward {
                (self.run.revision + 1).min(latest.revision)
            } else {
                self.run.revision.saturating_sub(1).max(1)
            };
            let key = self.key().to_owned();
            self.archived = rev < latest.revision;
            self.run = if self.archived {
                db.load(&self.run.id, Some(rev))?
            } else {
                latest
            };
            self.sel = self
                .run
                .plan
                .proposal
                .jobs
                .iter()
                .position(|j| j.id == key)
                .map_or(0, |i| i + 1);
            self.switch(View::Board);
            return Ok(());
        }
        let (from, to) = if forward {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(v) = from.pop() {
            to.push(std::mem::replace(&mut self.run, v));
        } else if forward && self.run.phase == Phase::Running {
            self.step()?;
        }
        self.switch(View::Board);
        Ok(())
    }
    fn change_view(&mut self, v: View) {
        self.switch(if self.view == v { View::Board } else { v });
    }
    fn handle(&mut self, k: KeyEvent, term: &mut Screen) -> Result<bool> {
        use KeyCode::*;
        let Some(k) = Scope::Dashboard(self).resolve(k, term, |f| dashboard(f, self))? else {
            return Ok(true);
        };
        self.note.clear();
        let typed = self.typed.take();
        if matches!(self.input, Input::Revision | Input::PlanAnswer) && k.code == Enter {
            self.propose(term)?;
            return Ok(true);
        }
        if self.input == Input::Approval && k.code == Enter {
            // The review must be on screen when it is confirmed.
            let size = term.size()?;
            ensure!(
                size.width >= 80 && size.height >= 24,
                "Resize to 80 × 24 before approving"
            );
        }
        if self.input != Input::Browse {
            self.typing(k)?;
            return Ok(true);
        }
        // Ctrl+C and the palette chord were handled before this point.
        if chord(k) {
            return Ok(true);
        }
        // A key that looks or changes one more setting keeps the settings on
        // this screen. Each other key saves them first, as one revision.
        let looks = matches!(
            k.code,
            Esc | Tab
                | Up
                | Down
                | PageUp
                | PageDown
                | Char('0'..='9' | 'j' | 'k' | 'J' | 'K' | 'g' | 'o' | 'p' | 's' | '?' | 'C')
                | Char('l' | 'M' | '!' | 'v')
                | Char('c' | 'm' | 'e')
        ) || (self.view == View::Skills && matches!(k.code, Char('+' | 'd' | ' ')));
        if !looks {
            self.keep()?;
        }
        ensure!(
            !self.archived
                || !matches!(
                    k.code,
                    Enter
                        | Char(
                            'h' | '/'
                                | '+'
                                | ' '
                                | 'c'
                                | 'm'
                                | 'e'
                                | 'a'
                                | 'E'
                                | 'T'
                                | 'P'
                                | 'D'
                                | 'R'
                                | 'n'
                                | 'z'
                                | 'x'
                                | 'w'
                                | 't'
                        )
                ) && !(self.view == View::Skills && k.code == Char('d')),
            "History is read only. Press → for the next revision."
        );
        match k.code {
            Char('q') => return Ok(false),
            Char('C') => term.pick(None, |f| dashboard(f, self))?,
            Esc => self.switch(View::Board),
            Char('g') => self.switch(View::Map),
            Char('!') => self.change_view(View::Questions),
            Char('M') => self.change_view(View::Messages),
            Char('p') => self.change_view(View::Plan),
            Char('o') => self.change_view(View::Order),
            Char('v') => self.change_view(View::Brief),
            Char('l') => self.change_view(View::Activity),
            Char('?') => self.change_view(View::Help),
            Char('J') | PageDown => self.page(true),
            Char('K') | PageUp => self.page(false),
            Char('F') if self.view == View::Messages => {
                self.filter.clear();
                self.input = Input::Filter;
            }
            Char('u') if self.view == View::Messages => {
                self.unresolved = !self.unresolved;
                self.focus = 0;
            }
            Char('h') if self.view == View::Messages => {
                let m = *self
                    .messages()
                    .get(self.focus)
                    .context("Select a message")?;
                let (mid, held) = (m.id, m.held);
                hold(
                    self.db.as_mut().context("The demo holds no delivery.")?,
                    &self.run,
                    mid,
                    !held,
                )?;
                self.refresh()?;
            }
            Char('/') if !self.demo() && self.run.phase != Phase::Running => {
                self.begin_revision(false)?
            }
            Char('/') => self.load_prompt(),
            Char(c @ '0'..='9') => {
                self.digit(c.to_digit(10).unwrap() as usize, typed)?;
                if !matches!(self.view, View::Board | View::Map | View::Order) {
                    self.switch(View::Board);
                }
            }
            Up | Down if self.view == View::Board => self.page(k.code == Down),
            Up if self.view == View::Map => self.walk(-1),
            Down if self.view == View::Map => self.walk(1),
            Up | Down | Char('j' | 'k') => {
                let delta = if matches!(k.code, Up | Char('k')) {
                    -1
                } else {
                    1
                };
                let len = match self.view {
                    View::Skills => self.run.plan.skills[&self.job().unwrap().part].len(),
                    View::Messages => self.messages().len(),
                    View::Questions if self.planning_questions() => {
                        self.run.plan.proposal.questions.len()
                    }
                    View::Questions => self.questions().len(),
                    _ => {
                        self.select(delta);
                        0
                    }
                };
                if len > 0 {
                    self.focus = (self.focus as isize + delta).rem_euclid(len as isize) as usize;
                    self.scroll.set(0);
                }
            }
            Char('s') => {
                if self.sel == 0 {
                    self.sel = 1;
                }
                self.change_view(View::Skills);
            }
            Char(c @ ('+' | 'd' | ' ')) if self.view == View::Skills => {
                ensure!(
                    self.run.phase == Phase::Review,
                    "The skills of an approved plan are fixed. Press R to change the plan first."
                );
                if c == '+' {
                    self.input = Input::Skill;
                } else {
                    self.edit_skill(c)?;
                }
            }
            Char(c @ ('m' | 'e' | 'c')) => self.toggle(c)?,
            Char('a') if self.planning_questions() => {
                self.switch(View::Questions);
                self.note = "Answer the questions of the architect first. Press Enter.".into();
            }
            Char('a') => {
                ensure!(
                    self.run.phase == Phase::Review,
                    "This plan does not wait for an approval."
                );
                self.expected = self.run.digest();
                self.switch(View::Approval);
                self.input = Input::Approval;
            }
            Enter if self.run.phase == Phase::Paused && !self.questions().is_empty() => {
                bail!("The run is paused. Press w to continue, then answer.")
            }
            Enter if self.planning_questions() => self.begin_revision(true)?,
            Enter if self.view == View::Messages => {
                let mid = self
                    .messages()
                    .get(self.focus)
                    .context("Select a message")?
                    .id;
                let question = self
                    .run
                    .question(mid)
                    .context("Select a question that waits for an answer.")?;
                ensure!(
                    !self.demo() || question.request.to == HUMAN,
                    "Press Space for the peer reply of the demo."
                );
                self.begin_answer(mid);
            }
            Enter if let Some(question) = self.focused_question() => {
                let mid = question.id;
                let index = self.questions().iter().position(|q| q.id == mid).unwrap();
                self.switch(View::Questions);
                self.focus = index;
                self.begin_answer(mid);
            }
            Char(' ') if self.demo() => self.step()?,
            Left | Char('b') => self.history(false)?,
            Right | Char('f') => self.history(true)?,
            Char('r') if self.demo() => *self = Self::new(crate::demo::sample()?, None, None),
            Char('R') => self.begin_revision(false)?,
            Char('E' | 'T' | 'D' | 'P') => {
                let mut p = self.run.plan.clone();
                ensure!(
                    self.run.phase != Phase::Running,
                    "Pause the run with z before you edit the plan."
                );
                match k.code {
                    Char('E') => {
                        let root = self.root.clone().context(
                            "The demo has no plan file to edit. Open a project for that.",
                        )?;
                        let text = serde_json::to_string_pretty(&p)?;
                        p = serde_json::from_str(&self.edit_kept(term, 'E', &text, ".json")?)?;
                        p.original = self.run.plan.original.clone();
                        p.planned_with = self.run.plan.planned_with.clone();
                        p.change_request = self.run.plan.change_request.clone();
                        p.sync();
                        p.base = git::head(&root)?;
                        engine::refresh(&mut p)?;
                    }
                    Char('T') => p.template = self.edit_kept(term, 'T', &p.template, ".md")?,
                    Char('P') => {
                        p.template = fs::read_to_string(
                            self.root
                                .as_ref()
                                .context("The demo has no project template.")?
                                .join(".architecture/plan.md"),
                        )?
                    }
                    _ => p.template = TEMPLATE.into(),
                }
                self.replace(p)?;
                self.unsaved.clear();
                self.sel = 0;
                self.switch(View::Plan);
            }
            Char('d') => {
                self.extra = if let Some(db) = &self.db {
                    let key = if self.run.integrated.is_empty() {
                        Some(self.key())
                    } else {
                        None
                    };
                    printable(&git::Repo::path(&db.dir, &self.run).diff(&self.run, key)?)
                } else {
                    include_str!("../demo/REVIEW.md")
                        .lines()
                        .map(|l| format!("+{l}\n"))
                        .collect()
                };
                self.change_view(View::Diff);
            }
            Char('n' | 'z' | 'x') => {
                let cmd = match k.code {
                    Char('n') => "decline",
                    Char('z') => "pause",
                    _ => "cancel",
                };
                if let Some(db) = &mut self.db {
                    control(db, &self.run, cmd)?;
                    self.refresh()?;
                } else if cmd == "decline" && self.run.phase == Phase::Review {
                    self.run.phase = Phase::Declined;
                } else {
                    bail!("Press r to reset the demo.");
                }
            }
            Char('w') => {
                let demo = "Press Space for the next demo step.";
                resume(self.db.as_mut().context(demo)?, &self.run)?;
                self.refresh()?;
                self.start()?;
            }
            Char('t') => self.handoff(term)?,
            Tab => self.switch(match self.view {
                View::Board => View::Map,
                View::Map => View::Plan,
                View::Plan => View::Messages,
                _ => View::Board,
            }),
            _ => {}
        }
        Ok(true)
    }
    fn handoff(&mut self, term: &mut Screen) -> Result<()> {
        let task = &self.run.tasks[self.key()];
        ensure!(
            task.status != Status::Running && !task.session.is_empty() && id(&task.session),
            "This agent has no session to open yet. A session starts with a turn."
        );
        let db = self
            .db
            .as_ref()
            .context("The demo has no session to open.")?;
        let _lock = db.lock(&self.run.id)?;
        let cli = self.settings().cli;
        let dir = git::Repo::path(&db.dir, &self.run).worktree(self.key());
        let temp = tempfile::tempdir()?;
        let cwd = if dir.exists() {
            dir.as_path()
        } else {
            temp.path()
        };
        outside(term, || {
            provider::auth(cli)?;
            let mut cmd = Command::new(cli.bin());
            match cli {
                Cli::Claude => cmd.args([
                    "--restricted",
                    "--strict-mcp-config",
                    "--permission-mode",
                    "plan",
                    "--resume",
                    &task.session,
                ]),
                Cli::Codex => cmd.args(["resume", "--sandbox", "read-only", &task.session]),
            };
            ensure!(
                cmd.current_dir(cwd).status()?.success(),
                "Provider declined resume"
            );
            Ok(())
        })
    }
}
fn run(term: &mut Screen, mut app: App) -> Result<()> {
    let done = watch(term, &mut app);
    // Settings that changed and are not saved yet are one revision, however
    // the dashboard ends.
    let kept = app.keep();
    done.and(kept)
}
fn watch(term: &mut Screen, app: &mut App) -> Result<()> {
    let mut dirty = true;
    let mut last_version = 0;
    loop {
        // A running turn redraws its mark a few times a second. Without one
        // the screen stays still until something changes.
        let moving = app.moving();
        app.beat &= moving;
        if dirty {
            term.draw(|f| draw::dashboard(f, app))?;
        }
        let live = app.db.is_some() && !app.archived;
        let pause = Duration::from_millis(if moving { 400 } else { 650 });
        if (live || moving) && !event::poll(pause)? {
            interrupted()?;
            app.beat ^= moving;
            // A failed poll is shown like a failed key. Drafts stay in memory.
            let changed = live
                && app
                    .poll_changes(&mut last_version, now())
                    .unwrap_or_else(|e| {
                        app.note = clean(&format!("{e:#}"));
                        true
                    });
            dirty = moving || changed;
            continue;
        }
        let ev = next_event()?;
        dirty = true;
        match ev {
            Event::Key(k) if k.kind == KeyEventKind::Press => {
                if exit(k) {
                    break;
                }
                match app.handle(k, term) {
                    Ok(false) => break,
                    Ok(true) => {}
                    Err(e) => app.note = clean(&format!("{e:#}")),
                }
            }
            Event::Paste(text) => {
                if app.input == Input::Approval {
                    app.note = "A paste cannot approve. Type the eight characters.".into();
                    app.entry.clear();
                    app.after = 0;
                } else if app.input != Input::Browse {
                    let text = pasted(&text);
                    if app.entry.len() + text.len() <= 4096 {
                        app.entry.insert_str(app.cursor(), &text);
                    } else {
                        app.note = "Paste too long. This field holds 4096 bytes.".into();
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
pub fn demo(question: bool, choice: Appearance) -> Result<()> {
    let mut app = App::new(crate::demo::sample()?, None, None);
    if question {
        app.sel = 2;
        app.run.approve(&app.run.digest())?;
        for _ in 0..3 {
            app.step()?;
        }
        // A run that works opens on its board.
        app.view = App::front(&app.run);
    }
    screen(choice, |term| run(term, app))
}
/// The list of the requests of a project. Returns the ID of the request to
/// open, which is empty for a new request.
fn home_page(term: &mut Screen, db: &Store, root: &Path) -> Result<Option<String>> {
    // The store lists each revision. A request is one row with its newest
    // revision, and the dashboard steps through the earlier ones.
    let mut list: Vec<(String, u32, String)> = vec![];
    for (id, rev, name) in db.list()? {
        match list.iter_mut().find(|row| row.0 == id) {
            Some(row) => row.1 = row.1.max(rev),
            None => list.push((id, rev, name)),
        }
    }
    let folder = root.file_name().unwrap_or_default().to_string_lossy();
    let folder = format!(" · {folder}");
    let mut sel = 0;
    loop {
        let draw_home = |f: &mut Frame| {
            let (headline, subline) = if list.is_empty() {
                (
                    "This project has no request yet. Press n to describe a change.",
                    "The architect then proposes three architectures for it.",
                )
            } else {
                (
                    "Describe a change, or open an earlier request.",
                    "A request keeps its options, its plan, its messages and its results.",
                )
            };
            let body = Sheet {
                name: "architecture.sh",
                ends: [&folder, ""],
                tabs: &[],
                headline,
                aside: "",
                subline,
                note: "",
                entry: None,
                keys: &[
                    ("n", "new feature"),
                    ("Enter", "open"),
                    ("↑/↓", "select"),
                    ("d", "demo"),
                    ("Ctrl+P", "commands"),
                    ("q", "quit"),
                ],
            }
            .draw(f);
            let count = body.height as usize;
            let skip = (sel + 1usize).saturating_sub(count);
            // Revision 0 marks options that wait for a choice.
            let state = |rev: u32| match rev {
                0 => "3 options · choose one".to_string(),
                _ => format!("revision {rev}"),
            };
            let states = list.iter().map(|row| state(row.1).width());
            let wide = states.max().unwrap_or(0) as u16;
            for (i, (id, rev, name)) in list.iter().enumerate().skip(skip).take(count) {
                let y = body.y + (i - skip) as u16;
                let on = i == sel;
                let state = state(*rev);
                let key = format!("ID {id}");
                let room = body.width.saturating_sub(key.width() as u16 + wide + 4);
                let mark = if on { "› " } else { "  " };
                let style = if on { highlight() } else { normal() };
                let name = lanes::fit(&format!("{mark}{}", clean(name)), room.into());
                put(f, body.x, y, room, &name, style);
                put(f, body.x + room + 2, y, 24, &state, style);
                put(f, body.right() - key.width() as u16, y, 40, &key, dim());
            }
        };
        term.draw(draw_home)?;
        if let Event::Key(k) = next_event()? {
            let Some(k) = Scope::Home(!list.is_empty()).resolve(k, term, draw_home)? else {
                continue;
            };
            if exit(k) {
                return Ok(None);
            }
            match k.code {
                KeyCode::Char('n') => return Ok(Some(String::new())),
                KeyCode::Char('C') => term.pick(None, draw_home)?,
                KeyCode::Char('d') => run(term, App::new(crate::demo::sample()?, None, None))?,
                KeyCode::Char('q') | KeyCode::Esc => return Ok(None),
                KeyCode::Enter => {
                    return Ok(Some(list.get(sel).map(|v| v.0.clone()).unwrap_or_default()));
                }
                KeyCode::Down | KeyCode::Char('j') if sel + 1 < list.len() => sel += 1,
                KeyCode::Up | KeyCode::Char('k') => sel = sel.saturating_sub(1),
                _ => {}
            }
        }
    }
}
/// What a key of the settings says on a plan that was approved.
const FIXED: &str = "An approved plan is fixed. Press R to change the plan first.";
/// What the dashboard says when settings lose the revision that they changed.
const MOVED: &str = "The plan changed in another window. Your settings were not saved.";
/// What the dashboard says after it started the runner of a run.
const STARTED: &str = "The run started. It goes on when you leave with q.";
/// What a screen says after Esc stopped a request.
const CANCELLED: &str = "You cancelled the request.";
/// Wait for a request to an architect. Esc stops the CLI turn.
fn await_turn<T>(
    term: &mut Screen,
    label: &str,
    task: std::thread::JoinHandle<Result<T>>,
) -> Result<T> {
    let began = std::time::Instant::now();
    while !task.is_finished() {
        let time = format!("{} s · Esc cancels the request.", began.elapsed().as_secs());
        term.draw(|f| {
            Sheet {
                name: "architecture.sh",
                ends: [" · a request to the architect", ""],
                tabs: &[],
                headline: label,
                aside: "",
                subline: &time,
                note: "",
                entry: None,
                keys: &[("Esc", "cancel")],
            }
            .draw(f);
        })?;
        if event::poll(Duration::from_millis(120))?
            && let Event::Key(key) = next_event()?
            && (exit(key) || key.code == KeyCode::Esc)
        {
            process::stop();
            break;
        }
    }
    let result = process::joined(task.join(), "Planner");
    if process::STOP.swap(false, std::sync::atomic::Ordering::Relaxed) {
        bail!(CANCELLED);
    }
    result
}
/// What the architect returned for a new request.
enum Start {
    Plan(Box<Plan>),
    Options(Box<Draft>),
}
fn wizard(
    term: &mut Screen,
    root: &Path,
    mut feature: String,
    previous: Option<(&Run, &ChangeRequest)>,
) -> Result<Option<Start>> {
    let mut architect = if let Some((prior, _)) = previous {
        prior.plan.architect.clone()
    } else if provider::probe(Cli::Claude).is_ok() {
        Settings::new(Cli::Claude)
    } else {
        Settings::new(Cli::Codex)
    };
    let payload_for = |name: &str, three: bool| -> Result<serde_json::Value> {
        let base = git::head(root)?;
        Ok(match previous {
            Some((prior, request)) => {
                revision::payload(provider::planning_input(name, root, &base)?, prior, request)
            }
            None if three => provider::options_input(name, root, &base)?,
            None => provider::planning_input(name, root, &base)?,
        })
    };
    let mut caps = Capabilities::default();
    // A new request asks for three architectures first. The human can skip them.
    let mut three = previous.is_none();
    let mut preview = if previous.is_some() {
        Some(payload_for(&feature, three)?)
    } else {
        None
    };
    let scroll = Cell::new(0u16);
    let mut note = String::new();
    loop {
        let draw_wizard = |f: &mut Frame| {
            let who = architect.label();
            let (name, end) = match previous {
                Some((prior, _)) => (
                    prior.plan.feature.as_str(),
                    format!(" · change of revision {}", prior.revision),
                ),
                None => ("architecture.sh", " · new feature".to_string()),
            };
            let typed = format!("{feature}▏");
            let (headline, subline, entry) = match (&preview, previous.is_some(), three) {
                (None, ..) => (
                    "What should change?",
                    "Describe one change in plain words. The architect reads the committed files.",
                    Some(if feature.is_empty() {
                        ("Your request", "▏Type the change, then press Enter", dim())
                    } else {
                        ("Your request", typed.as_str(), bold())
                    }),
                ),
                (Some(_), true, _) => (
                    "This is the exact request for a change of the plan. Nothing is sent yet.",
                    "Y sends it. A request uses quota of your provider.",
                    None,
                ),
                (Some(_), false, true) => (
                    "This is the exact request for three architectures. Nothing is sent yet.",
                    "Y sends it. A request uses quota of your provider.",
                    None,
                ),
                (Some(_), false, false) => (
                    "This is the exact request for a plan. Nothing is sent yet.",
                    "Y sends it. A request uses quota of your provider.",
                    None,
                ),
            };
            let options = if three {
                "three options: on"
            } else {
                "three options: off"
            };
            let keys: &[(&str, &str)] = match (preview.is_some(), previous.is_some()) {
                (false, _) => &[
                    ("Enter", "show the request"),
                    ("Tab", "other architect"),
                    ("Ctrl+P", "commands"),
                    ("Esc", "back"),
                ],
                (true, true) => &[
                    ("Y", "send"),
                    ("m", "model"),
                    ("e", "effort"),
                    ("↑/↓", "scroll"),
                    ("Esc", "back"),
                ],
                (true, false) => &[
                    ("Y", "send"),
                    ("o", options),
                    ("m", "model"),
                    ("e", "effort"),
                    ("Ctrl+P", "commands"),
                    ("↑/↓", "scroll"),
                    ("Esc", "back"),
                ],
            };
            let body = Sheet {
                name,
                ends: [&end, ""],
                tabs: &[],
                headline,
                aside: "",
                subline,
                note: &note,
                entry,
                keys,
            }
            .draw(f);
            // A screen that is too small has no area for the content.
            let room = body.width.saturating_sub(12);
            put(f, body.x, body.y, body.width.min(9), "Architect", bold());
            put(f, body.x + 12, body.y, room, &who, normal());
            let next = "Tab changes the architect. The next screen sets its model and its effort.";
            if preview.is_none() {
                put(f, body.x, body.y + 1, body.width, next, dim());
            }
            if let Some(v) = &preview {
                let text = serde_json::to_string_pretty(v).unwrap();
                let rows = body.height.saturating_sub(2);
                panel(
                    f,
                    Rect::new(body.x, body.y + 2, body.width, rows),
                    &text,
                    &scroll,
                );
            }
        };
        term.draw(draw_wizard)?;
        let ev = match next_event()? {
            Event::Key(k) => {
                match Scope::Architect(preview.is_some()).resolve(k, term, draw_wizard)? {
                    Some(key) => Event::Key(key),
                    None => continue,
                }
            }
            event => event,
        };
        note.clear();
        let reply = (|| -> Result<Option<Start>> {
            if let Event::Paste(v) = &ev
                && preview.is_none()
            {
                let text = pasted(v);
                ensure!(
                    feature.len() + text.len() <= 4096,
                    "Paste too long. A feature holds 4096 bytes."
                );
                feature.push_str(&text);
            }
            if let Event::Key(k) = ev {
                if exit(k) {
                    bail!(CANCELLED);
                }
                match k.code {
                    KeyCode::Esc if preview.is_some() && previous.is_none() => {
                        preview = None;
                        scroll.set(0);
                    }
                    KeyCode::Esc => bail!(CANCELLED),
                    KeyCode::Up => scroll.set(scroll.get().saturating_sub(3)),
                    KeyCode::Down => scroll.set(scroll.get().saturating_add(3)),
                    KeyCode::Char('Y') if preview.is_some() => {
                        let payload = preview.take().unwrap();
                        let name = feature.clone();
                        let settings = architect.clone();
                        let dir = root.to_owned();
                        if three {
                            let task = std::thread::spawn(move || sketch(&name, settings, payload));
                            let label = "The architect works on three architectures.";
                            let draft = await_turn(term, label, task)?;
                            return Ok(Some(Start::Options(Box::new(draft))));
                        }
                        let task =
                            std::thread::spawn(move || planning(&dir, &name, settings, payload));
                        let label = match previous {
                            Some(_) => "The architect works on the change of the plan.",
                            None => "The architect works on the plan.",
                        };
                        return Ok(Some(Start::Plan(Box::new(await_turn(term, label, task)?))));
                    }
                    KeyCode::Char('o') if preview.is_some() && previous.is_none() => {
                        three = !three;
                        scroll.set(0);
                        preview = Some(payload_for(&feature, three)?);
                    }
                    KeyCode::Enter if preview.is_none() => {
                        scroll.set(0);
                        preview = Some(payload_for(&feature, three)?);
                    }
                    KeyCode::Tab => {
                        architect = Settings::new(architect.cli.other());
                        caps = Capabilities::default();
                    }
                    // The letters work on the preview, where no text is typed.
                    KeyCode::F(2 | 3) | KeyCode::Char('m' | 'e')
                        if preview.is_some() || matches!(k.code, KeyCode::F(_)) =>
                    {
                        if caps.models.is_empty() {
                            caps = provider::discover(architect.cli)?;
                        }
                        let model = matches!(k.code, KeyCode::F(2) | KeyCode::Char('m'));
                        configure(&mut architect, &caps, if model { 'm' } else { 'e' });
                    }
                    _ if preview.is_some() => {}
                    KeyCode::Backspace => {
                        feature.pop();
                    }
                    KeyCode::Char(c) if feature.len() < 4096 && !chord(k) => feature.push(c),
                    _ => {}
                }
            }
            Ok(None)
        })();
        match reply {
            Ok(Some(v)) => return Ok(Some(v)),
            Err(e) if e.to_string() == CANCELLED => return Ok(None),
            Err(e) if previous.is_some() => return Err(e),
            Err(e) => {
                note = clean(&format!("{e:#}"));
                scroll.set(0);
            }
            _ => {}
        }
    }
}
/// Show three architectures until the human chooses one or leaves. A prompt
/// or a choice goes to the architect only after Y on this screen.
fn choose(
    term: &mut Screen,
    mut live: Option<(&Path, &mut Store)>,
    draft: Draft,
) -> Result<Option<Run>> {
    use board::{Board, Mode, Step};
    let mut board = Board::new(draft);
    loop {
        term.draw(|f| board.draw(f))?;
        let step = match next_event()? {
            Event::Key(k) if exit(k) => Step::Leave,
            Event::Key(k) if k.kind == KeyEventKind::Press => board.key(k),
            Event::Paste(text) => {
                board.paste(&pasted(&text));
                continue;
            }
            _ => continue,
        };
        let Some((root, db)) = live.as_mut() else {
            match step {
                Step::Stay => continue,
                Step::Leave => return Ok(None),
                Step::Choose => return Ok(Some(crate::demo::sample()?)),
                Step::Change(_) => {
                    board.mode = Mode::Prompt;
                    board.note = "The offline sample does not call an architect".into();
                }
            }
            continue;
        };
        let (root, db): (&Path, &mut Store) = (*root, &mut **db);
        let draft = board.draft.clone();
        let leaving = step == Step::Leave;
        let done = (|| -> Result<Option<Run>> {
            match step {
                Step::Stay => {}
                // Each reply of the architect is saved when it arrives. Only
                // the selection is new here, so a failure must not keep the
                // human on this screen.
                Step::Leave => drop(db.save_draft(&draft)),
                Step::Change(text) => {
                    let base = provider::options_input(&draft.feature, root, &git::head(root)?)?;
                    let input = provider::change_input(base, &draft, &text)?;
                    let task = std::thread::spawn(move || amend(draft, text, input));
                    let label = format!("The architect changes option {}.", board.draft.selected);
                    let next = await_turn(term, &label, task)?;
                    db.save_draft(&next)?;
                    board.note = format!("{}. Nothing is approved.", next.report());
                    for note in &next.notes {
                        board.note += &format!(" {note}.");
                    }
                    board.draft = next;
                    board.entry.clear();
                    board.mode = Mode::Browse;
                }
                Step::Choose => {
                    db.save_draft(&draft)?;
                    let dir = root.to_owned();
                    let id = draft.id.clone();
                    let task = std::thread::spawn(move || settle(&dir, &draft));
                    let label = format!("The architect plans option {}.", board.draft.selected);
                    let plan = await_turn(term, &label, task)?;
                    return Ok(Some(engine::adopt(db, id, plan)?));
                }
            }
            Ok(None)
        })();
        match done {
            Ok(Some(run)) => return Ok(Some(run)),
            Ok(None) if leaving => return Ok(None),
            Ok(None) => {}
            Err(e) => {
                board.mode = if board.mode == Mode::SendPrompt {
                    Mode::Prompt
                } else {
                    Mode::Browse
                };
                board.note = clean(&format!("{e:#}"));
            }
        }
    }
}
pub fn demo_options(choice: Appearance) -> Result<()> {
    screen(choice, |term| {
        let Some(sample) = choose(term, None, crate::options::sample()?)? else {
            return Ok(());
        };
        let mut app = App::new(sample, None, None);
        app.note = "Offline sample · the plan below is fixed for every option".into();
        run(term, app)
    })
}
pub fn project(args: &[&str], choice: Appearance) -> Result<()> {
    let root = match git::root() {
        Err(_) if args.is_empty() => {
            let mut app = App::new(crate::demo::sample()?, None, None);
            app.note = "Offline sample · open a Git repository for live work".into();
            return screen(choice, |term| run(term, app));
        }
        result => result?,
    };
    let mut db = Store::open(&root)?;
    screen(choice, |term| {
        // A request opens on its newest revision. The dashboard steps through
        // the earlier ones.
        let r = loop {
            let id = match args {
                ["resume", id] => id.to_string(),
                [] => match home_page(term, &db, &root)? {
                    None => return Ok(()),
                    Some(id) => id,
                },
                _ => String::new(),
            };
            let draft = if id.is_empty() {
                let feature = args.get(1).copied().unwrap_or_default().into();
                match wizard(term, &root, feature, None)? {
                    Some(Start::Plan(plan)) => break engine::create(&mut db, *plan)?,
                    Some(Start::Options(draft)) => {
                        db.save_draft(&draft)?;
                        Some(*draft)
                    }
                    None => None,
                }
            } else {
                match db.load(&id, None) {
                    Ok(r) => {
                        if r.phase == Phase::Running
                            && let Ok(_lock) = db.lock(&id)
                        {
                            db.change(&id, r.revision, |s| {
                                s.recover();
                                s.expire(now());
                                Ok(())
                            })?;
                        }
                        break db.load(&id, None)?;
                    }
                    // A request with options and no plan yet.
                    Err(e) => Some(db.draft(&id).map_err(|_| e)?),
                }
            };
            if let Some(draft) = draft
                && let Some(r) = choose(term, Some((&root, &mut db)), draft)?
            {
                break r;
            }
            // Esc goes back to the project list it was opened from.
            if !args.is_empty() {
                return Ok(());
            }
        };
        run(term, App::new(r, Some(root), Some(db)))
    })
}

#[cfg(test)]
mod tests;
