use super::*;
use lanes::Step;
pub(super) fn normal() -> Style {
    Style::default()
}
pub(super) fn dim() -> Style {
    normal().fg(Color::DarkGray)
}
pub(super) fn surface() -> Style {
    normal().bg(Color::DarkGray)
}
pub(super) fn selected_row() -> Style {
    accent().add_modifier(Modifier::REVERSED)
}
pub(super) fn secondary() -> Style {
    bold().fg(Color::Magenta)
}
pub(super) fn links() -> Style {
    normal().fg(Color::Blue)
}
pub(super) fn bold() -> Style {
    normal().add_modifier(Modifier::BOLD)
}
pub(super) fn accent() -> Style {
    bold().fg(Color::Cyan)
}
pub(super) fn highlight() -> Style {
    bold().fg(Color::Yellow)
}
pub(super) fn good() -> Style {
    normal().fg(Color::Green)
}
pub(super) fn bad() -> Style {
    bold().fg(Color::Red)
}
pub(super) fn put(f: &mut Frame, x: u16, y: u16, w: u16, text: &str, style: Style) {
    if y < f.area().height && x < f.area().width {
        let text = clean(text).replace('\n', " ");
        f.buffer_mut().set_stringn(x, y, text, w as usize, style);
    }
}
/// Clear the area of an overlay. A wide mark that starts in the column before
/// it would cover the left border, so such a mark is removed as well.
pub(super) fn clear(f: &mut Frame, area: Rect) {
    f.render_widget(ratatui::widgets::Clear, area);
    for y in area.top()..area.bottom() {
        if let Some(cell) = f.buffer_mut().cell_mut((area.x.wrapping_sub(1), y))
            && cell.symbol().width() > 1
        {
            cell.set_symbol(" ");
        }
    }
}
/// A state with its mark. The mark of a working step changes with the beat,
/// so that active work looks active.
pub(super) fn marked(state: &str, beat: bool) -> String {
    let mark = match state {
        "Waiting" => "⏳",
        "Working" if beat => "🚶",
        "Working" => "🏃",
        "Asking" => "💬",
        "Done" => "✅",
        "Failed" => "❌",
        "Unknown" => "❓",
        "Needs you" => "🙋",
        _ => return state.into(),
    };
    format!("{mark} {state}")
}
pub(super) fn center(f: &mut Frame, area: Rect, text: &str, style: Style) {
    let pad = area.width.saturating_sub(text.width() as u16) / 2;
    put(f, area.x + pad, area.y, area.width, text, style);
}
/// A text with word wrap in an area. The drawing keeps the scroll in range,
/// because only the drawing knows the rows of the text: the last row of the
/// text stops at the last row of the area.
pub(super) fn panel(f: &mut Frame, area: Rect, text: &str, scroll: &Cell<u16>) {
    let lines = printable(text)
        .lines()
        .map(|line| {
            let style = if line.starts_with('#') {
                accent()
            } else if line.starts_with('+') {
                good()
            } else if line.starts_with('−') || (line.starts_with('-') && !line.starts_with("- "))
            {
                bad()
            } else if line.starts_with("~ ") {
                highlight()
            } else if line.starts_with("› ") {
                secondary()
            } else {
                normal()
            };
            ratatui::text::Line::styled(line.to_string(), style)
        })
        .collect::<Vec<_>>();
    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    let rows = paragraph.line_count(area.width) as u16;
    scroll.set(scroll.get().min(rows.saturating_sub(area.height)));
    f.render_widget(paragraph.scroll((scroll.get(), 0)), area);
}
/// How long ago a time was, in a few characters.
pub(super) fn since(seconds: u64) -> String {
    match seconds {
        0..60 => "now".into(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86400),
    }
}
fn ago(then: u64) -> String {
    since(crate::state::now().saturating_sub(then))
}
/// An event of the run log as a sentence for the screen. The log keeps its
/// short form with the ID of a job, and the screen names the step by its
/// number. Only the place of an ID in each kind of event is read, so a word
/// of a report stays as it is. An event of another form stays as it is.
/// A text of the architect with no job ID in brackets after a step. The
/// screen names a step by its number, and the ID says nothing to the human.
pub(super) fn unnamed(text: &str, plan: &Proposal) -> String {
    let drop = |text: String, job: &Job| text.replace(&format!(" ({})", job.id), "");
    plan.jobs.iter().fold(text.to_string(), drop)
}
pub(super) fn spoken(event: &str, plan: &Proposal) -> String {
    let who = |key: &str| capital(&plan.who(key));
    let known = |key: &str| [LEAD, HUMAN].contains(&key) || plan.jobs.iter().any(|j| j.id == key);
    let (first, rest) = event.split_once(' ').unwrap_or((event, ""));
    let words: Vec<&str> = rest.split(' ').collect();
    match (first, &words[..]) {
        ("Proposal", _) => "The plan is ready. No step started.".into(),
        ("Revision", _) => "A new revision. It needs your approval.".into(),
        ("Settings", _) => "You changed settings. This revision is not saved yet.".into(),
        ("Archived", _) => "A newer revision replaced this one.".into(),
        ("Explicit", _) => "You continued the run.".into(),
        ("Human:", ["decline"]) => "You declined the plan.".into(),
        ("Human:", ["pause"]) => "You paused the run.".into(),
        ("Human:", ["cancel"]) => "You cancelled the run.".into(),
        ("Human", ["approved", revision, code]) => {
            let revision = revision.trim_start_matches('r');
            let code: String = code.chars().take(8).collect();
            format!("You approved revision {revision} with the code {code}.")
        }
        ("Hold", [mid, "true"]) => format!("You hold message {}.", mid.trim_end_matches(':')),
        ("Hold", [mid, "false"]) => format!("You released message {}.", mid.trim_end_matches(':')),
        ("Escalated", [thread, "to", to]) => {
            format!("Question {thread} now waits for {}.", plan.who(to))
        }
        ("Message", [mid, from, "→", to, "·", kind]) => {
            let (from, to) = (plan.who(from), plan.who(to));
            format!("Message {mid} · {from} → {to} · {}", kind.to_lowercase())
        }
        ("Blocked", [key, ..]) if known(key.trim_end_matches(':')) => {
            let why = rest.split_once(": ").map_or("", |v| v.1);
            format!("{} stopped the run: {why}", who(key.trim_end_matches(':')))
        }
        ("Architect", [kind, key, ..]) => {
            let reason = rest.split_once(" · ").map_or("", |v| v.1);
            let does = match *kind {
                "Dispatch" => format!("starts {}", plan.who(key)),
                "Hold" => "waits".into(),
                "RequestRevision" => "asks for a change of the plan".into(),
                _ => "sums up the run".into(),
            };
            format!("The architect {does}: {}", unnamed(reason, plan))
        }
        (key, ["started", ..]) if known(key) => format!("{} started a turn.", who(key)),
        (key, ["awaiting", "reply"]) if known(key) => format!("{} waits for a reply.", who(key)),
        (key, ["resolved", thread]) if known(key) => {
            format!("{} closed thread {thread}.", who(key))
        }
        (key, ["eased", ..]) if known(key) => {
            let who = who(key);
            format!("{who} waits for one answer at a time. Its new message needs no answer.")
        }
        (key, ["lost", ..]) if known(key) => {
            let why = rest.split_once(" · ").map_or("", |v| v.1);
            format!("{} wrote a message that the app left out: {why}", who(key))
        }
        (key, ["kept", thread]) if known(key) => {
            let who = who(key);
            format!("{who} cannot close thread {thread}. Only its asker can, after an answer.")
        }
        (key, ["repeated", thread]) if known(key) => {
            let who = who(key);
            format!("{who} sent message {thread} twice. The app kept the first one.")
        }
        (key, ["repaired", thread]) if known(key) => {
            let who = who(key);
            format!("{who} waits, so the app made question {thread} one that needs an answer.")
        }
        (key, ["passed", ..]) if known(key) => {
            // The log holds the result tree and the changed files as a list.
            let files = rest.rsplit_once(" · ").map_or("", |v| v.1);
            let files = files.replace(['[', ']', '"'], "");
            let changed = if files.is_empty() { "no file" } else { &files };
            format!("{} passed. It changed {changed}.", who(key))
        }
        (key, _) if known(key) => format!("{} {rest}", who(key)),
        _ => event.into(),
    }
}
/// A text with a capital first letter, to start a sentence with a name.
pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(chars).collect()
}
/// The selected step, or nothing for the architect.
fn chosen<'a>(app: &App, steps: &'a [Step<'a>]) -> Option<&'a Step<'a>> {
    steps.iter().find(|s| s.job.id == app.key())
}
/// Who the prompt bar writes to: a step or the architect, with the CLI.
fn target(app: &App, steps: &[Step]) -> String {
    let who = lanes::name(steps, app.key());
    format!("{who} · {}", app.settings().cli)
}
/// The text under the architecture: the selected box with its purpose, its
/// steps and its relationships. With no box selected, the plan in the words
/// of the architect and each relationship.
fn about(app: &App, steps: &[Step], links: &[String], rows: u16, width: u16) -> String {
    let r = &app.run;
    let p = &r.plan.proposal;
    let boxes = graph::spots(p);
    let stack = r
        .plan
        .option
        .as_ref()
        .map(|o| format!("Stack · {}", o.tools()));
    // An arrow has a name on a wide screen only, so the text names each one.
    let links: Vec<String> = links.iter().map(|l| l.replace("   ·   ", " · ")).collect();
    let Some(spot) = app.spot().map(|i| &boxes[i]) else {
        let mut lines: Vec<&str> = stack.iter().map(String::as_str).collect();
        lines.push(&p.plan);
        lines.extend(links.iter().map(String::as_str));
        return lines.join("\n");
    };
    let parts: Vec<&Part> = spot.parts.iter().map(|i| &p.parts[*i]).collect();
    let whole = p.parts.len() <= graph::MOST;
    let mut head = vec![spot.name.clone()];
    match parts[0].state {
        _ if !whole => head.push(lanes::count(parts.len(), "part", "parts")),
        Some(state) => head.push(state.word().into()),
        None => {}
    }
    if whole && p.idle(parts[0]) {
        head.push("no step".into());
    } else if !spot.steps.is_empty() {
        head.push(graph::places(&spot.steps));
    }
    let head = head.join(" · ");
    // A few rows hold the relationships. The box in the map has the name,
    // the state and the steps.
    if rows < 3 {
        let all = lanes::fit(&links.join("   "), width.into());
        return match (rows, links.is_empty()) {
            (_, true) => head,
            (1, _) => all,
            _ => format!("{head}\n{all}"),
        };
    }
    let mut text = vec![head];
    if whole {
        text.push(parts[0].purpose.clone());
    } else {
        let names: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
        text.push(format!("Parts · {}", names.join(", ")));
    }
    // The relationships get the rows first, because a small screen has no
    // name on an arrow. The name and the purpose take the rows that are left.
    text.truncate(usize::from(rows).saturating_sub(links.len()));
    text.extend(links);
    for step in steps.iter().filter(|s| spot.steps.contains(&s.number)) {
        let mut line = format!("Step {} · {}", step.number, step.job.task);
        // A step that waits for its turn has nothing to say yet.
        let status = r.tasks[&step.job.id].status;
        let word = lanes::word(status, step.question.is_some());
        if word != "Waiting" {
            line += &format!(" · {}", marked(word, app.beat));
        }
        text.push(line);
    }
    text.extend(stack);
    text.join("\n")
}
fn details(app: &App, steps: &[Step], links: Vec<String>) -> String {
    let r = &app.run;
    let t = &r.tasks[app.key()];
    let mut text = if let Some(step) = chosen(app, steps) {
        let j = step.job;
        let mut v = format!("Step {} of {} · {}\n", step.number, steps.len(), j.task);
        let word = lanes::word(t.status, step.question.is_some());
        v += &marked(word, app.beat);
        if t.turns > 0 {
            v += &format!(" · turn {}", t.turns);
        }
        v += "\n";
        let open = lanes::open_needs(app, steps, j);
        if !open.is_empty() {
            let list = open.iter().map(usize::to_string).collect::<Vec<_>>();
            v += &format!("Waits for step {}\n", list.join(", "));
        }
        v += &format!(
            "{}   ·   Checks: {}\n",
            capital(&j.scope()),
            j.checks.join("; ")
        );
        v += &format!(
            "Skills: {}\n",
            r.plan.skills[&j.part]
                .iter()
                .filter(|s| s.enabled)
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        v
    } else {
        let mut v = format!("{}\n", r.plan.proposal.plan);
        // A coordination turn is the architect at work.
        if !app.archived && t.status == Status::Running {
            v += &format!("The architect · {}\n", marked("Working", app.beat));
        }
        v
    };
    // Until its first coordination turn, the architect's only report is the
    // one from planning, if it planned with these settings.
    let planned = r.plan.planned_with.as_ref();
    let planned = planned.filter(|p| app.job().is_none() && p.requested == r.plan.architect);
    let reported = match planned {
        _ if !t.actual.is_empty() => &t.actual,
        Some(record) => &record.reported,
        None => "unknown",
    };
    text += &format!(
        "Asked for {}   ·   Provider reported {reported}\n",
        app.settings().label()
    );
    text += &links.join("\n");
    if !t.evidence.is_empty() {
        text += &format!(
            "\n{}\n{} → {}\nChanged {:?}",
            t.evidence, t.source, t.result, t.changed
        );
    }
    if r.phase == Phase::Ready {
        text = format!("{}\n{text}", unnamed(&r.summary, &r.plan.proposal));
    }
    if r.phase == Phase::Blocked || r.phase == Phase::Paused {
        text = format!("{}\n{text}", r.decision);
    }
    if let Some(m) = r
        .outstanding()
        .find(|q| !r.answered(q.id) && !r.needs_human(q))
    {
        text = format!(
            "{} asks {}: {}\n{text}",
            capital(&lanes::name(steps, &m.from)),
            lanes::name(steps, &m.request.to),
            m.request.body
        );
    }
    text
}
pub(super) fn view(app: &App, steps: &[Step]) -> String {
    let r = &app.run;
    let files = |list: &[String]| match list {
        [] => "none".to_string(),
        _ => list.join(", "),
    };
    if let Input::Answer(mid) = app.input {
        return match r.question(mid) {
            Some(q) => format!(
                "Question from {} · {}\n\n{}\n\nWanted answer: {}\n\nFiles: {}",
                lanes::name(steps, &q.from),
                r.plan
                    .settings
                    .get(&q.from)
                    .unwrap_or(&r.plan.architect)
                    .cli,
                q.request.body,
                q.request.required,
                files(&q.request.artifacts)
            ),
            None => "This question is closed. Press Esc to return to the list.".into(),
        };
    }
    match app.view {
        View::Plan => format!(
            "{}{}\n\nOriginal plan\n{}",
            r.plan
                .chosen()
                .map(|text| format!("# Chosen architecture\n{text}\n\n"))
                .unwrap_or_default(),
            r.plan.render().unwrap_or_default(),
            r.plan.original
        ),
        View::Approval => crate::review(r).unwrap_or_default(),
        View::Activity => (r.events.iter().rev())
            .map(|event| {
                let (at, text) = event.split_once("  ").unwrap_or(("", event));
                let text = spoken(text, &r.plan.proposal);
                format!("{} · {text}", ago(at.parse().unwrap_or(0)))
            })
            .collect::<Vec<_>>()
            .join("\n"),
        View::Diff => app.extra.clone(),
        View::Brief => {
            if app.demo() {
                include_str!("../../demo/REVIEW.md").into()
            } else {
                // Each step in the order of the work, with what it reported.
                let summary = unnamed(&r.summary, &r.plan.proposal);
                let mut s = format!("# {}\n{summary}\n", r.plan.feature);
                for step in steps {
                    let t = &r.tasks[&step.job.id];
                    s += &format!("\n## Step {} · {}\n", step.number, step.job.task);
                    for (label, text) in [
                        ("", t.evidence.clone()),
                        ("Changed files: ", t.changed.join(", ")),
                        ("Result tree ", t.result.clone()),
                    ] {
                        if !text.is_empty() {
                            s += &format!("{label}{text}\n");
                        }
                    }
                }
                let decision =
                    |m: &&Message| matches!(m.request.kind, Kind::Decision | Kind::Answer);
                let said: Vec<_> = (r.messages.iter().filter(decision))
                    .map(|m| format!("- #{} · {}", m.thread, m.request.body))
                    .collect();
                if !said.is_empty() {
                    s += &format!("\n## Decisions and answers\n{}\n", said.join("\n"));
                }
                s
            }
        }
        View::Skills => {
            let part = &app.job().unwrap().part;
            let skills = &r.plan.skills[part];
            let mut s = format!(
                "Skills of {} · each step of this part uses them\n",
                r.plan.part(part).unwrap().name
            );
            for (i, v) in skills.iter().enumerate() {
                s += &format!(
                    "{} [{}] {}\n",
                    if i == app.focus { "›" } else { " " },
                    if v.enabled { "x" } else { " " },
                    v.name
                );
            }
            s + "\n" + &skills[app.focus].text
        }
        View::Questions if app.planning_questions() => {
            let questions = &r.plan.proposal.questions;
            // The box and the line of keys say how to answer.
            format!(
                "› Question {} of {}\n\n{}\n\nYour answer changes the plan. You review the change before you save it.",
                app.focus + 1,
                questions.len(),
                questions[app.focus]
            )
        }
        View::Questions | View::Messages => {
            let list = if app.view == View::Questions {
                app.questions()
            } else {
                app.messages()
            };
            let mut s = if app.view == View::Questions {
                format!("{}\n", lanes::count(list.len(), "question", "questions"))
            } else {
                let mut head = lanes::count(list.len(), "message", "messages");
                if !app.filter.is_empty() {
                    head += &format!(" · filter {}", app.filter);
                }
                if app.unresolved {
                    head += " · open threads only";
                }
                head + "\n"
            };
            if app.view == View::Questions && list.is_empty() {
                s += "\nNo question waits for you. Press Esc to return to the board.\n";
            }
            // Start at the selection so it can never sit below the fold.
            for (i, m) in list
                .iter()
                .enumerate()
                .skip(app.focus.min(list.len().saturating_sub(1)))
            {
                let state = if m.resolved {
                    "closed"
                } else if m.held {
                    "held"
                } else if m.delivered {
                    "delivered"
                } else {
                    "waits for delivery"
                };
                let about = if m.thread == m.id {
                    String::new()
                } else {
                    format!(" · about #{}", m.thread)
                };
                s += &format!(
                    "\n{} #{} · {} → {} · {state}{about} · {}\n{}\n",
                    if i == app.focus { "›" } else { " " },
                    m.id,
                    lanes::name(steps, &m.from),
                    lanes::name(steps, &m.request.to),
                    ago(m.sent),
                    m.request.body
                );
                if !m.request.required.is_empty() {
                    s += &format!("Wanted answer: {}\n", m.request.required);
                    let dependents = steps
                        .iter()
                        .filter(|step| step.job.needs.contains(&m.from))
                        .map(|step| format!("step {}", step.number))
                        .collect::<Vec<_>>();
                    // A closed question holds no step.
                    if !dependents.is_empty() && !m.resolved {
                        s += &format!("Waits for this answer: {}\n", dependents.join(", "));
                    }
                }
                if !m.request.artifacts.is_empty() {
                    s += &format!("Files: {}\n", files(&m.request.artifacts));
                }
            }
            s
        }
        View::Help => HELP_TEXT.into(),
        _ => String::new(),
    }
}
const HELP_TEXT: &str = "# Steps
1–9          select a step by its number. For 10 and more, type the two digits quickly
j k          next or previous step          0   the architect
↑ ↓          scroll the cards, or select a part or a row          J K   scroll a text

# Views
Tab          next view: Board, Architecture, Plan, Messages          Esc   back to the Board
g architecture   o order   p plan   M messages   ! questions for you
l activity   d patch   v review as Markdown   s skills   ? this list

# Talk
Enter        answer the question that waits for you
/            write to the selected step during a run
F filter the messages   u open threads only   h hold or release a delivery

# Plan
a            approve: type the eight characters, then press Enter
R            change the plan with a prompt          E   edit the plan as JSON
c agent   m model   e effort   s skills: Space on or off, + add, d remove
T edit the template   D default template   P project template   n decline the plan

# Run
z pause   w continue   x cancel   t open the session of a step in its CLI
← →          earlier and later revisions          Ctrl+P or :   commands, themes and fonts
q            leave the screen. A started run goes on.          Demo: Space next step, r reset

A message for a step waits for its next turn. Nothing wakes a step.
You review each result. The app never merges and never pushes.";
/// One sentence that says what the view shows.
/// The text of an entry of the log, with no time.
fn entry(event: &str) -> &str {
    event.split_once("  ").map_or(event, |v| v.1)
}
/// The hold of the architect that paused the run, if the human did not pause
/// the run after it.
pub(super) fn halt(r: &Run) -> Option<&str> {
    let cause = |text: &&str| {
        let architect = text.starts_with("Architect Hold") || text.starts_with("Architect Request");
        architect || text.starts_with("Human: pause")
    };
    let last = r.events.iter().rev().map(|event| entry(event)).find(cause);
    last.filter(|text| r.phase == Phase::Paused && text.starts_with("Architect"))
}
fn subline(app: &App, width: u16) -> String {
    let r = &app.run;
    // A run that stopped, or that the architect paused, says why.
    let why = match r.phase {
        Phase::Blocked => r.events.last().map(|event| entry(event)),
        _ => halt(r),
    };
    if let Some(text) = why.filter(|_| matches!(app.view, View::Board | View::Map)) {
        let said = spoken(text, &r.plan.proposal).replace('\n', " ");
        return lanes::fit(&clean(&said), width.into());
    }
    // Settings that are not saved yet say when the app saves them.
    if app.base.is_some() && matches!(app.view, View::Board | View::Map | View::Skills) {
        let n = r.revision;
        let long = format!(
            "Your settings are revision {n}. The app saves it when you approve, change the plan or leave."
        );
        let short = "The app saves your settings when you approve or leave.";
        return if long.width() <= width as usize {
            long
        } else {
            short.into()
        };
    }
    let (long, short) = match app.view {
        View::Board => (
            "A boxed number is the place of a step in the order. A card moves to the right as its step makes progress.",
            "A boxed number is the place of a step in the order.",
        ),
        View::Map if r.plan.proposal.parts.len() > graph::MOST => (
            "The plan has too many parts for one screen. Each box is a group of parts, and an arrow is a relationship.",
            "Each box is a group of parts. An arrow is a relationship.",
        ),
        View::Map => (
            "Each box is a part of the solution. An arrow says what goes from one part to the other.",
            "Each box is a part of the solution. An arrow is a relationship.",
        ),
        View::Order => (
            "An arrow goes from a step to the step that waits for it.",
            "",
        ),
        View::Plan => ("The plan of the architect, as you approve it.", ""),
        View::Messages => ("The messages between the steps, the architect and you.", ""),
        View::Questions => ("The questions that wait for your answer.", ""),
        View::Skills => (
            "A skill is a set of instructions that the agent of a step gets.",
            "",
        ),
        View::Approval => (
            "Read what you approve. Nothing starts before you type the eight characters.",
            "",
        ),
        View::Activity => ("What the app did. The newest line is first.", ""),
        View::Diff => ("The changes as a patch. Nothing is merged.", ""),
        View::Brief => ("The result of the run as a Markdown review.", ""),
        View::Help => ("Each key of this screen.", ""),
    };
    if long.width() <= width as usize {
        long.into()
    } else {
        short.into()
    }
}
/// The first line of a screen: what it is about, and its views at the right.
/// The long end of the title gives way to the short one on a narrow screen.
pub(super) fn heading(f: &mut Frame, x: u16, name: &str, ends: [&str; 2], tabs: &[(&str, bool)]) {
    let w = f.area().width;
    let total = (tabs.iter().map(|t| t.0.len() as u16 + 3).sum::<u16>()).saturating_sub(1);
    let mut left = w - x - total;
    let room = left - x - 2;
    for (tab, on) in tabs {
        let style = if *on { selected_row() } else { dim() };
        put(f, left, 0, w, &format!(" {tab} "), style);
        left += tab.len() as u16 + 3;
    }
    // A long name is cut before the long end gives way, while the end
    // leaves the name half of the room.
    let fits = name.width() + ends[0].width() <= room as usize;
    let end = ends[usize::from(!fits && ends[0].width() * 2 > room as usize)];
    let title = lanes::fit(&clean(name), room as usize - end.width());
    put(f, x, 0, room, &title, bold());
    put(f, x + title.width() as u16, 0, room, end, dim());
}
/// The keys of one line: each key and what it does. The last two stay when
/// the line is too wide, because they say how to see each key and how to leave.
pub(super) fn hints(f: &mut Frame, x: u16, y: u16, width: u16, mut keys: Vec<(String, String)>) {
    let size = |keys: &[(String, String)]| -> usize {
        let cells = keys.iter().map(|(k, v)| k.width() + v.width() + 4);
        cells.sum::<usize>().saturating_sub(3)
    };
    while size(&keys) > width as usize && keys.len() > 2 {
        keys.remove(keys.len() - 3);
    }
    let mut at = x;
    for (key, label) in keys {
        put(f, at, y, width, &key, bold());
        at += key.width() as u16 + 1;
        put(f, at, y, width, &label, dim());
        at += label.width() as u16 + 3;
    }
}
/// A typed text in rows of a width. A row ends after a space where it can,
/// and at the width where a word is longer than a row. Each space stays, so
/// the last row always holds the cursor.
pub(super) fn fold(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut used = 0;
    for c in clean(text).replace('\n', " ").chars() {
        let cell = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + cell > width {
            let row = rows.last_mut().unwrap();
            // The word that does not fit moves to the next row as a whole.
            let cut = row.rfind(' ').map_or(row.len(), |at| at + 1);
            let word = row.split_off(cut);
            used = word.width();
            rows.push(word);
        }
        rows.last_mut().unwrap().push(c);
        used += cell;
    }
    rows
}
/// The frame that a screen outside the dashboard shares with it: the title
/// line, a headline with one line below it, a note, one box and the keys.
pub(super) struct Sheet<'a> {
    pub name: &'a str,
    /// What follows the name, and what follows it on a narrow screen.
    pub ends: [&'a str; 2],
    pub tabs: &'a [(&'a str, bool)],
    pub headline: &'a str,
    /// A few words at the right of the headline, shown if they fit.
    pub aside: &'a str,
    pub subline: &'a str,
    pub note: &'a str,
    /// The title of the box and its text. A box without a title takes no
    /// text now and holds a hint.
    pub entry: Option<(&'a str, &'a str, Style)>,
    pub keys: &'a [(&'a str, &'a str)],
}
impl Sheet<'_> {
    /// Draw the frame and return the area for the content of the screen. A
    /// screen that is too small gets no area.
    pub(super) fn draw(&self, f: &mut Frame) -> Rect {
        let a = f.area();
        if a.width < 60 || a.height < 21 {
            put(f, 0, 0, a.width, "Resize to 60 × 21", highlight());
            return Rect::default();
        }
        let x = if a.width >= 100 { 2 } else { 1 };
        let width = a.width - 2 * x;
        heading(f, x, self.name, self.ends, self.tabs);
        put(f, x, 2, width, self.headline, bold());
        let aside = self.aside.width() as u16;
        if self.headline.width() as u16 + aside + 3 <= width {
            put(f, x + width - aside, 2, aside, self.aside, dim());
        }
        put(f, x, 3, width, self.subline, dim());
        let mut end = a.height - 1;
        if let Some((title, text, style)) = self.entry {
            let lines = fold(text, usize::from(width) - 6);
            // The box grows with its text on a tall screen only.
            let rows = lines.len().min(usize::from((a.height - 21) / 3) + 1);
            end -= rows as u16 + 2;
            let open = !title.is_empty();
            let mut frame = Block::bordered()
                .border_type(if open {
                    BorderType::Thick
                } else {
                    BorderType::Rounded
                })
                .border_style(if open { highlight() } else { accent() });
            if open {
                frame = frame.title(format!(" {title} "));
            }
            f.render_widget(frame, Rect::new(x, end, width, rows as u16 + 2));
            let first = lines.len() - rows;
            for (i, line) in lines[first..].iter().enumerate() {
                let mark = if first + i == 0 { "› " } else { "  " };
                let text = format!("{mark}{line}");
                put(f, x + 2, end + 1 + i as u16, width - 4, &text, style);
            }
        }
        // A long note, such as the refusal of a reply, takes up to three
        // rows, so that its last words stay on the screen.
        let notes = fold(self.note, usize::from(width));
        let rows = notes.len().min(3) as u16;
        for (i, line) in notes.iter().take(3).enumerate() {
            put(f, x, end - rows + i as u16, width, line, highlight());
        }
        let key = |(key, label): &(&str, &str)| (key.to_string(), label.to_string());
        hints(
            f,
            x,
            a.height - 1,
            width,
            self.keys.iter().map(key).collect(),
        );
        Rect::new(x, 5, width, end - rows - 5)
    }
}
pub(super) fn dashboard(f: &mut Frame, app: &App) {
    let area = f.area();
    let (w, h) = (area.width, area.height);
    if w < 80 || h < 24 {
        put(f, 0, 0, w, "Resize to 80 × 24   ·   q quit", highlight());
        return;
    }
    let r = &app.run;
    let steps = lanes::steps(app);
    let x = if w >= 100 { 2 } else { 1 };
    let width = w - 2 * x;
    let dock = if app.input == Input::Prompt { 8 } else { 5 };
    let browse = app.input == Input::Browse;
    // The four views of the Tab key, and the open view if it is another one.
    let mut tabs = vec![
        ("Board", app.view == View::Board),
        ("Architecture", app.view == View::Map),
        ("Plan", app.view == View::Plan),
        ("Messages", app.view == View::Messages),
    ];
    let other = match app.view {
        View::Order => "Order",
        View::Questions => "Questions",
        View::Skills => "Skills",
        View::Approval => "Approval",
        View::Activity => "Activity",
        View::Diff => "Patch",
        View::Brief => "Review",
        View::Help => "Keys",
        _ => "",
    };
    if !other.is_empty() {
        tabs.push((other, true));
    }
    let tag = match &app.base {
        Some(_) => "not saved",
        None if app.demo() => "offline demo",
        None => &r.id,
    };
    let long = format!(" · revision {} · {tag}", r.revision);
    let short = format!(" · revision {}", r.revision);
    heading(f, x, &r.plan.feature, [&long, &short], &tabs);
    let (headline, style) = lanes::headline(app, &steps);
    put(f, x, 2, width, &headline, style);
    put(f, x, 3, width, &subline(app, width), dim());
    let planning = if app.planning_questions() {
        r.plan
            .proposal
            .questions
            .get(if app.view == View::Questions {
                app.focus
            } else {
                0
            })
    } else {
        None
    };
    let questions = if planning.is_some() {
        r.plan.proposal.questions.len()
    } else {
        app.questions().len()
    };
    let waiting = if browse && app.view != View::Messages {
        app.focused_question()
    } else {
        None
    };
    // A question for the human and a text that the human types take up to
    // three rows of the box. The rows of a typed text follow the cursor.
    let ask = if app.view == View::Questions {
        // The list of questions shows the question in full.
        None
    } else if let Some(q) = planning
        && browse
    {
        Some(format!("The architect asks: {q}"))
    } else {
        let name = |q: &Message| capital(&lanes::name(&steps, &q.from));
        // A step that read an answer of the human and still waits asks again.
        let told = |q: &Message| {
            let answer = |m: &Message| m.thread == q.id && m.from == HUMAN && m.delivered;
            ["asks", "asks again"][usize::from(r.messages.iter().any(answer))]
        };
        waiting.map(|q| format!("{} {}: {}", name(q), told(q), q.request.body))
    };
    let room = usize::from(width) - 6;
    let asked = ask.is_some();
    let typing = !browse && !app.entry.is_empty();
    let (boxed, first) = if let Some(text) = ask {
        (crate::options::wrap(&clean(&text), room), 0)
    } else if typing {
        let (left, right) = app.entry.split_at(app.cursor());
        let rows = fold(&format!("{left}▏{right}"), room);
        let at = rows.iter().position(|row| row.contains('▏')).unwrap();
        (rows, at.saturating_sub(2))
    } else {
        (vec![], 0)
    };
    let extra = (boxed.len() - first).clamp(1, 3) as u16 - 1;
    let end = h - dock - extra;
    let mut y = 5;
    let text = match app.view {
        View::Board if !matches!(app.input, Input::Answer(_)) => {
            // A narrow terminal gives its two side columns to the cards.
            let (at, size) = if w >= 100 { (x, width) } else { (0, w) };
            lanes::draw(f, app, &steps, Rect::new(at, y, size, end - y));
            String::new()
        }
        View::Map => {
            // The architecture takes its rows first. The text gets the rest.
            let p = &r.plan.proposal;
            let room = end - y;
            let map_h = graph::height(graph::spots(p).len(), room);
            let links = graph::draw(f, p, app.spot(), Rect::new(x, y, width, map_h));
            y += map_h + u16::from(room > map_h + 1);
            about(app, &steps, &links, end - y, width)
        }
        View::Order => {
            let size = r.plan.proposal.jobs.len();
            let map_h = (end - y - 3).clamp(
                10,
                if size <= 2 {
                    10
                } else if size <= 4 {
                    15
                } else {
                    19
                },
            );
            let area = Rect::new(x, y, width, map_h);
            let links = graph::order(f, r, app.key(), app.beat, area);
            y += map_h + 1;
            details(app, &steps, links)
        }
        _ => view(app, &steps),
    };
    panel(f, Rect::new(x, y, width, end - y), &text, &app.scroll);
    if dock == 8 {
        for (i, v) in app
            .prompt_history()
            .iter()
            .rev()
            .skip(app.history_offset)
            .take(3)
            .enumerate()
        {
            put(f, x + 2, h - 6 - extra - i as u16, width - 4, v, dim());
        }
    }
    let note = if !app.note.is_empty() {
        app.note.as_str()
    } else if app.input == Input::PlanAnswer {
        "Enter shows what goes to the architect. Y sends it."
    } else if app.example_request().is_some() {
        "Enter shows this example. Type a different instruction to add a note."
    } else if app.input == Input::Revision && app.demo() {
        "Offline example. Your text becomes a note, and no model is called."
    } else if app.input == Input::Revision {
        "Enter shows the request. Y sends it. You review the new plan before you save it."
    } else if app.input == Input::Prompt {
        "The message waits for the next turn of this agent."
    } else {
        ""
    };
    put(f, x, h - 5 - extra, width, note, highlight());
    let title = match app.input {
        Input::Approval => format!(
            "Approve revision {} · type {}",
            r.revision,
            &app.expected[..8]
        ),
        Input::Answer(mid) => format!(
            "Your answer to {} · question #{mid}",
            app.run
                .question(mid)
                .map_or("the agent".into(), |q| lanes::name(&steps, &q.from))
        ),
        Input::Skill => "New skill".into(),
        Input::Filter => "Filter the messages".into(),
        Input::Revision => format!(
            "Change the plan · {} · {}",
            if app.demo() {
                "offline example".to_string()
            } else {
                r.plan.architect.cli.to_string()
            },
            chosen(app, &steps).map_or_else(
                || "whole plan".to_string(),
                |step| format!("step {}", step.number)
            )
        ),
        Input::PlanAnswer => format!(
            "Your answer to the architect · {} · question {}",
            r.plan.architect.cli,
            app.focus + 1
        ),
        Input::Prompt => format!("Message for {}", target(app, &steps)),
        Input::Browse => String::new(),
    };
    let mut frame = Block::bordered()
        .border_type(if browse {
            BorderType::Rounded
        } else {
            BorderType::Thick
        })
        .border_style(if browse { accent() } else { highlight() });
    if !browse {
        frame = frame.title(format!(" {title} "));
    }
    f.render_widget(frame, Rect::new(x, h - 4 - extra, width, 3 + extra));
    let c = app.conversations.get(&app.session());
    let empty = !browse && app.entry.is_empty();
    let msg = if empty && matches!(app.input, Input::Answer(_) | Input::PlanAnswer) {
        "▏Type your answer, then press Enter".into()
    } else if let Some(example) = app.example_request() {
        format!("▏{example}")
    } else if empty && app.input == Input::Revision {
        "▏Describe a change, for example: add a documentation review before sign-off".into()
    } else if empty && app.input == Input::Approval {
        format!(
            "▏Type {}, then press Enter to approve and start",
            &app.expected[..8]
        )
    } else if empty && app.input == Input::Prompt {
        "▏Type a message, then press Enter".into()
    } else if empty && app.input == Input::Filter {
        "▏Type a part of a name, then press Enter".into()
    } else if empty {
        "▏Name = instructions, or the path of a Markdown file".into()
    } else if browse && r.phase == Phase::Paused && questions > 0 {
        "Press w to continue the run. Then you can answer the questions.".into()
    } else if browse && halt(r).is_some() {
        "Press l to read the reason. Then press w to continue, or R to change the plan".into()
    } else if browse && app.view == View::Questions && questions > 0 {
        "Press Enter to answer this question".into()
    } else if browse && app.archived {
        "This revision is history. Press → for the next one.".into()
    } else if browse && let Some(chat) = c.filter(|s| !s.draft.is_empty()) {
        format!("Draft: {}", chat.draft)
    } else if browse && r.phase != Phase::Running {
        if app.demo() {
            "Press R to try a change of the plan with a prompt".into()
        } else if let Some(draft) = app
            .revision_drafts
            .get(&app.revision_key())
            .filter(|v| !v.is_empty())
        {
            format!("Press R to go on with your change: {draft}")
        } else {
            "Press R to change the plan with a prompt, or E to edit it".into()
        }
    } else {
        format!("Press / to write to {}", target(app, &steps))
    };
    let style = if asked {
        highlight()
    } else if typing {
        bold()
    } else {
        dim()
    };
    let rows = if boxed.is_empty() { vec![msg] } else { boxed };
    for (i, row) in rows.iter().skip(first).take(3).enumerate() {
        let mark = if first + i == 0 { "› " } else { "  " };
        // A fourth row means that the last shown row is not the end.
        let more = if asked && i == 2 && rows.len() > 3 {
            "…"
        } else {
            ""
        };
        let text = lanes::fit(&format!("{mark}{row}{more}"), usize::from(width) - 4);
        put(f, x + 2, h - 3 - extra + i as u16, width - 4, &text, style);
    }
    let key = |key: &str, label: &str| (key.to_string(), label.to_string());
    let keys = match app.input {
        Input::Answer(_) => vec![
            key("Enter", "send"),
            key("Esc", "keep the draft"),
            key("↑/↓", "read the question"),
            key("Ctrl+U", "clear"),
        ],
        Input::Revision | Input::PlanAnswer => vec![
            key("Enter", "preview"),
            key("Esc", "keep the draft"),
            key("←/→", "move"),
            key("Ctrl+U", "clear"),
        ],
        Input::Approval => vec![
            key("Enter", "approve and start"),
            key("↑/↓", "scroll"),
            key("Esc", "cancel"),
        ],
        Input::Prompt => vec![
            key("Enter", "send"),
            key("↑/↓", "other step"),
            key("Shift+↑/↓", "earlier messages"),
            key("Esc", "back"),
            key("Ctrl+U", "clear"),
        ],
        Input::Filter | Input::Skill => vec![
            key("Enter", "done"),
            key("Esc", "cancel"),
            key("Ctrl+U", "clear"),
        ],
        Input::Browse => {
            let all = [key("?", "all keys"), key("q", "quit")];
            let mut keys = match app.view {
                _ if app.archived => vec![key("←/→", "revision"), key("d", "patch")],
                _ if planning.is_some() && app.view != View::Questions => vec![
                    key("Enter", "answer"),
                    key("!", "all questions"),
                    key("R", "change the plan"),
                ],
                View::Skills => vec![
                    key("↑/↓", "select"),
                    key("Space", "on or off"),
                    key("+", "add"),
                    key("d", "remove"),
                    key("Esc", "back"),
                ],
                View::Questions if questions == 0 => vec![key("Esc", "board")],
                View::Questions if r.phase == Phase::Paused => vec![
                    key("↑/↓", "question"),
                    key("w", "continue"),
                    key("Esc", "board"),
                ],
                View::Questions => vec![
                    key("Enter", "answer"),
                    key("↑/↓", "question"),
                    key("Esc", "board"),
                ],
                View::Messages => vec![
                    key("Enter", "reply"),
                    key("↑/↓", "message"),
                    key("F", "filter"),
                    key("u", "open only"),
                    key("h", "hold"),
                    key("Esc", "board"),
                ],
                _ if waiting.is_some() => vec![key("Enter", "answer")],
                _ => match r.phase {
                    Phase::Review => vec![key("a", "approve"), key("R", "change the plan")],
                    Phase::Blocked | Phase::Declined => vec![
                        key("R", "change the plan"),
                        key("l", "activity"),
                        key("d", "patch"),
                    ],
                    Phase::Ready => vec![
                        key("d", "patch"),
                        key("v", "review"),
                        key("R", "change the plan"),
                    ],
                    Phase::Cancelled => vec![key("l", "activity"), key("d", "patch")],
                    Phase::Paused if halt(r).is_some() => vec![
                        key("w", "continue"),
                        key("l", "activity"),
                        key("x", "cancel"),
                    ],
                    Phase::Paused => vec![key("w", "continue"), key("x", "cancel")],
                    Phase::Running if app.demo() => {
                        vec![key("Space", "next demo step"), key("r", "reset")]
                    }
                    Phase::Running => {
                        vec![key("/", "message"), key("z", "pause"), key("x", "cancel")]
                    }
                },
            };
            if matches!(app.view, View::Board | View::Map | View::Order) {
                // "1 step" would read as a count, so one step gets a verb.
                keys.push(match steps.len() {
                    1 => key("1", "select the step"),
                    n => key(&format!("1–{n}"), "step"),
                });
                let arrows = match app.view {
                    View::Board => "scroll",
                    View::Map => "part",
                    _ => "step",
                };
                keys.push(key("↑/↓", arrows));
            }
            keys.push(key("Tab", "next view"));
            keys.push(key("Ctrl+P", "commands"));
            keys.extend(all);
            keys
        }
    };
    hints(f, x, h - 1, width, keys);
}
