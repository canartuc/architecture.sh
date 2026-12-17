use super::*;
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
/// A state with its mark. The mark of a running assignment changes with the
/// beat, so that active work looks active.
pub(super) fn marked(state: &str, beat: bool) -> String {
    let mark = match state {
        "Pending" => "⏳",
        "Running" if beat => "🚶",
        "Running" => "🏃",
        "Waiting" => "💬",
        "Passed" => "✅",
        "Failed" => "❌",
        "Unknown" => "❓",
        "YOU" | "Needs you" => "🙋",
        _ => return state.into(),
    };
    format!("{mark} {state}")
}
pub(super) fn center(f: &mut Frame, area: Rect, text: &str, style: Style) {
    let pad = area.width.saturating_sub(text.width() as u16) / 2;
    put(f, area.x + pad, area.y, area.width, text, style);
}
pub(super) fn panel(f: &mut Frame, area: Rect, text: &str, scroll: u16) {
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
    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((scroll, 0));
    f.render_widget(paragraph, area);
}
fn sidebar(f: &mut Frame, app: &App, end: u16) {
    let r = &app.run;
    let mut lines = vec![];
    let mut at = 0;
    let mut slice = "";
    for p in &r.plan.proposal.parts {
        if slice != p.slice {
            slice = &p.slice;
            lines.push((format!("  {}", slice.to_uppercase()), accent()));
        }
        let selected = app.job().is_some_and(|j| j.part == p.id);
        lines.push((
            format!("  {}", p.name),
            if selected { highlight() } else { bold() },
        ));
        for j in r.plan.proposal.jobs.iter().filter(|j| j.part == p.id) {
            let t = &r.tasks[&j.id];
            let state = if app.questions().iter().any(|m| m.from == j.id) {
                "YOU".into()
            } else {
                format!("{:?}", t.status)
            };
            let color = if j.id == app.key() {
                at = lines.len();
                selected_row()
            } else if t.status == Status::Passed {
                good()
            } else if state == "YOU" {
                highlight()
            } else {
                normal()
            };
            lines.push((
                format!(
                    "   {:9} {:6} {}",
                    j.role.chars().take(9).collect::<String>(),
                    j.cli.bin(),
                    marked(&state, app.beat)
                ),
                color,
            ));
        }
    }
    put(f, 1, 2, 30, "ARCHITECT", accent());
    // A coordination turn is the architect at work.
    let lead = if !app.archived && r.tasks[LEAD].status == Status::Running {
        marked("Running", app.beat)
    } else {
        String::new()
    };
    put(
        f,
        1,
        3,
        30,
        &format!("  {:17} {lead}", r.plan.architect.cli.to_string()),
        if app.sel == 0 {
            selected_row()
        } else {
            normal()
        },
    );
    let max = end.saturating_sub(5) as usize;
    let start = (at + 1).saturating_sub(max);
    for (n, (text, style)) in lines.iter().skip(start).take(max).enumerate() {
        put(f, 1, n as u16 + 5, 30, text, *style);
    }
    for y in 2..end {
        put(f, 32, y, 1, "│", dim());
    }
}
fn details(app: &App, links: Vec<String>) -> String {
    let r = &app.run;
    let t = &r.tasks[app.key()];
    let mut text = if let Some(j) = app.job() {
        let names = j
            .needs
            .iter()
            .filter(|id| r.tasks[*id].status != Status::Passed)
            .map(|id| {
                let task = r.plan.job(id).unwrap();
                format!("{} / {}", r.plan.part(&task.part).unwrap().name, task.role)
            })
            .collect::<Vec<_>>();
        let state = marked(&format!("{:?}", t.status), app.beat);
        let mut v = format!("{} · {state}\n", j.task);
        if !names.is_empty() {
            v += &format!("Waiting for {}\n", names.join(", "));
        }
        v += &format!(
            "Scope {}   ·   Check {}\n",
            j.paths.join(", "),
            j.checks.join(", ")
        );
        v += &format!(
            "Skills {}\n",
            r.plan.skills[&j.part]
                .iter()
                .filter(|s| s.enabled)
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        v
    } else {
        format!("{}\n", r.plan.proposal.plan)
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
        "Requested {}   ·   Reported {reported}\n",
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
        text = format!("Ready for human review · no merge\n{}\n{text}", r.summary);
    }
    if r.phase == Phase::Blocked || r.phase == Phase::Paused {
        text = format!(
            "{}\n{}\n{text}",
            r.events.last().cloned().unwrap_or_default(),
            r.decision
        );
    }
    if let Some(m) = r
        .outstanding()
        .find(|q| !r.answered(q.id) && !r.needs_human(q))
    {
        text = format!("{} → {}   {}\n{text}", m.from, m.request.to, m.request.body);
    }
    text
}
pub(super) fn view(app: &App) -> String {
    let r = &app.run;
    if let Input::Answer(mid) = app.input {
        return match r.question(mid) {
            Some(q) => format!(
                "Question #{mid}   ·   {}   ·   {}\n\n{}\n\nRequested answer   {}\n\nEvidence   {}",
                r.plan
                    .settings
                    .get(&q.from)
                    .unwrap_or(&r.plan.architect)
                    .cli,
                q.from,
                q.request.body,
                q.request.required,
                if q.request.artifacts.is_empty() {
                    "None".into()
                } else {
                    q.request.artifacts.join(", ")
                }
            ),
            None => "Question closed. Press Esc to return to the list.".into(),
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
        View::Activity => r
            .events
            .iter()
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
        View::Diff => app.extra.clone(),
        View::Brief => {
            if app.demo() {
                include_str!("../../demo/REVIEW.md").into()
            } else {
                format!(
                    "# {}\n{}\n{}\n{}",
                    r.plan.feature,
                    r.summary,
                    r.tasks
                        .iter()
                        .map(|(key, t)| format!(
                            "## {key} · {}\n{}\n{:?}",
                            t.result, t.evidence, t.changed
                        ))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    r.messages
                        .iter()
                        .filter(
                            |m| m.request.kind == Kind::Decision || m.request.kind == Kind::Answer
                        )
                        .map(|m| format!("- #{} · {}", m.thread, m.request.body))
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            }
        }
        View::Skills => {
            let skills = &r.plan.skills[&app.job().unwrap().part];
            let mut s = String::from("Part skills · shared by every assignment in this part\n");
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
            let action = if app.input == Input::PlanAnswer {
                "Type your answer below. Press Enter to preview it."
            } else {
                "Enter to answer · ↑/↓ to select"
            };
            format!(
                "Questions for you · {} before approval\n\n› {} of {}   {}\n\n{action}\nReview the revised flow before saving.",
                questions.len(),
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
                format!("Questions for you · {} open\n", list.len())
            } else {
                format!(
                    "Messages · {}   filter {}   unresolved {}\n",
                    list.len(),
                    app.filter,
                    app.unresolved
                )
            };
            if app.view == View::Questions && list.is_empty() {
                s += "\nNo replies needed. Press Esc to return to the map.\n";
            }
            // Start at the selection so it can never sit below the fold.
            for (i, m) in list
                .iter()
                .enumerate()
                .skip(app.focus.min(list.len().saturating_sub(1)))
            {
                let state = if m.resolved {
                    "resolved"
                } else if m.held {
                    "held"
                } else if m.delivered {
                    "delivered"
                } else {
                    "queued"
                };
                let cli = r
                    .plan
                    .settings
                    .get(&m.from)
                    .map_or_else(String::new, |v| format!("{} / ", v.cli));
                s += &format!(
                    "\n{} #{} · thread {} · {} · {}{} → {} · {}\n{}\n",
                    if i == app.focus { "›" } else { " " },
                    m.id,
                    m.thread,
                    m.sent,
                    cli,
                    m.from,
                    m.request.to,
                    state,
                    m.request.body
                );
                if !m.request.required.is_empty() {
                    s += &format!("Required answer · {}\n", m.request.required);
                    let dependencies = r
                        .plan
                        .proposal
                        .jobs
                        .iter()
                        .filter(|j| j.needs.contains(&m.from))
                        .map(|j| j.id.as_str())
                        .collect::<Vec<_>>();
                    s += &format!(
                        "Waiting · {}   Direct dependents · {}\n",
                        m.from,
                        dependencies.join(", ")
                    );
                }
                if !m.request.artifacts.is_empty() {
                    s += &format!("Evidence {:?}\n", m.request.artifacts);
                }
            }
            s
        }
        View::Help => HELP_TEXT.into(),
        _ => String::new(),
    }
}
const HELP_TEXT: &str = "Architecture.sh  /  keys\n\n1–9 select a part   0 architect   ↑/↓ assignment   J/K scroll\ng map   o prerequisites   p plan   v Markdown brief   d diff   l events\n/ prompt selected agent   ! human questions   Enter type reply   Enter send\nM messages    Ctrl+P or : commands   Search for theme or font\nF filter messages   u unresolved   h hold/release selected delivery\ns skills   Space enable   + add   d remove custom   Esc return\nc CLI   m model   e effort   0 whole flow\nR Revise with AI   E edit plan JSON in $EDITOR   (live project)\nT edit template   D restore template   P use project .architecture/plan.md\na review approval   ↑/↓ scroll   n decline   R revise\nz pause dispatch   x cancel   w continue   t foreground resume after a turn\n←/→ history   q detach   Esc map   demo: Space step, r reset\n\nLive prompts are queued for the next turn. No implicit wake-ups.\nProvider results are reviewed locally. There is no automatic merge.";
pub(super) fn dashboard(f: &mut Frame, app: &App) {
    let area = f.area();
    let (w, h) = (area.width, area.height);
    if w < 80 || h < 24 {
        put(f, 0, 0, w, "Resize to 80 × 24   ·   q quit", highlight());
        return;
    }
    let r = &app.run;
    let x = if w >= 114 { 34 } else { 1 };
    let width = w - x - 1;
    let dock = if app.input == Input::Prompt { 8 } else { 5 };
    let end = h - dock;
    f.buffer_mut().set_style(Rect::new(0, 0, w, 1), surface());
    f.buffer_mut()
        .set_style(Rect::new(0, end, w, dock), surface());
    put(
        f,
        1,
        0,
        w - 32,
        &format!("architecture.sh   /   {}", r.plan.feature),
        secondary(),
    );
    put(
        f,
        w - 30,
        0,
        29,
        &format!(
            "{} · r{} · {:?}",
            if app.demo() { "DEMO" } else { &r.id },
            r.revision,
            r.phase
        ),
        match r.phase {
            Phase::Blocked | Phase::Cancelled => bad(),
            Phase::Ready => good(),
            Phase::Running => accent(),
            _ => highlight(),
        },
    );
    if x > 1 {
        f.buffer_mut()
            .set_style(Rect::new(0, 1, 33, end - 1), surface());
        sidebar(f, app, end);
    }
    let mut left = x;
    for (v, label) in [
        (View::Map, "g Architecture"),
        (View::Order, "o Order"),
        (View::Plan, "p Plan"),
        (View::Messages, "M Messages"),
        (View::Questions, "! Questions"),
    ] {
        put(
            f,
            left,
            2,
            label.len() as u16,
            label,
            if v == app.view { selected_row() } else { dim() },
        );
        left += label.len() as u16 + 2;
    }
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
    let waiting = if app.input == Input::Browse && app.view != View::Messages {
        app.focused_question()
    } else {
        None
    };
    if questions > 0 {
        put(
            f,
            w - 17,
            2,
            16,
            &format!("{questions} open · !"),
            highlight(),
        );
    }
    let mut y = 4;
    let text = if matches!(app.view, View::Map | View::Order) {
        let size = if app.view == View::Order {
            r.plan.proposal.jobs.len()
        } else {
            r.plan.proposal.parts.len()
        };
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
        let links = graph::draw(
            f,
            r,
            app.key(),
            app.view == View::Order,
            app.beat,
            Rect::new(x, y, width, map_h),
        );
        y += map_h + 1;
        details(app, links)
    } else {
        view(app)
    };
    panel(f, Rect::new(x, y, width, end - y), &text, app.scroll);
    let title = match app.input {
        Input::Approval => format!(
            "APPROVAL   ·   Type {} and Enter   ·   ↑/↓ review",
            &app.expected[..8]
        ),
        Input::Answer(mid) => format!(
            "Reply to {} · question #{mid} · Enter to send",
            app.run.question(mid).map_or("agent", |q| &q.from)
        ),
        Input::Skill => "New skill · Name = instructions or local Markdown path".into(),
        Input::Filter => "Filter by slice, part or assignment".into(),
        Input::Revision => format!(
            "Revise with AI · {} · {}",
            if app.demo() {
                "offline example".to_string()
            } else {
                r.plan.architect.cli.to_string()
            },
            app.job().map_or_else(
                || "whole flow".to_string(),
                |j| format!("{} / {}", j.part, j.id)
            )
        ),
        Input::PlanAnswer => format!(
            "Answer planner · {} · question #{}",
            r.plan.architect.cli,
            app.focus + 1
        ),
        _ => app.title(),
    };
    let border = if app.input == Input::Browse {
        '─'
    } else {
        '━'
    };
    put(
        f,
        1,
        end,
        w - 2,
        &format!(" {title} {}", border.to_string().repeat(w as usize)),
        if app.input == Input::Browse {
            accent()
        } else {
            highlight()
        },
    );
    let c = app.conversations.get(&app.session());
    if dock == 8 {
        for (i, v) in app
            .prompt_history()
            .iter()
            .rev()
            .skip(app.history_offset)
            .take(3)
            .enumerate()
        {
            put(f, 2, end + 3 - i as u16, w - 4, v, dim());
        }
    }
    let msg = if let Some(q) = planning
        && app.input == Input::Browse
    {
        format!("Architect asks  {q}")
    } else if let Some(q) = waiting {
        format!("{} asks  {}", q.from, q.request.body)
    } else if matches!(app.input, Input::Answer(_) | Input::PlanAnswer) && app.entry.is_empty() {
        "▏Type your answer here".into()
    } else if let Some(example) = app.example_request() {
        format!("▏{example}")
    } else if app.input == Input::Revision && app.entry.is_empty() {
        "▏Describe a change, e.g. add a documentation review before sign-off".into()
    } else if app.input == Input::Browse && r.phase == Phase::Paused && questions > 0 {
        "w continue the run to answer pending questions   ·   ! read questions".into()
    } else if app.input == Input::Browse && app.archived {
        "Archived revision · → next revision".into()
    } else if app.input == Input::Browse
        && let Some(chat) = c.filter(|s| !s.draft.is_empty())
    {
        format!("Draft · {}", chat.draft)
    } else if app.input == Input::Browse && r.phase != Phase::Running {
        if app.demo() {
            "R Revise with AI   ·   try a sample change offline".into()
        } else if let Some(draft) = app
            .revision_drafts
            .get(&app.revision_key())
            .filter(|v| !v.is_empty())
        {
            format!("R resume revision · {draft}")
        } else {
            "R Revise with AI   ·   describe a flow change   ·   E edit manually".into()
        }
    } else if app.input == Input::Browse {
        "Press / to prompt this agent".into()
    } else {
        let (left, right) = app.entry.split_at(app.cursor());
        let budget = usize::from(w - 7);
        let mut start = left.len();
        let mut width = 0;
        for (i, ch) in left.char_indices().rev() {
            width += unicode_width::UnicodeWidthChar::width(ch).unwrap_or_default();
            if width > budget {
                break;
            }
            start = i;
        }
        format!("{}▏{right}", &left[start..])
    };
    put(
        f,
        1,
        h - 4,
        w - 2,
        &format!("› {msg}"),
        if waiting.is_some() || planning.is_some() {
            highlight()
        } else if app.input == Input::Browse && !app.archived && r.phase != Phase::Running {
            secondary()
        } else if app.input == Input::Browse {
            dim()
        } else {
            bold()
        },
    );
    let note = if !app.note.is_empty() {
        app.note.as_str()
    } else if waiting.is_some() {
        "Enter to answer   →   type your reply   →   Enter to send"
    } else if app.input == Input::PlanAnswer {
        "Enter previews what goes to the architect. Y sends the request."
    } else if app.example_request().is_some() {
        "Enter previews this example · type a different instruction to add a note"
    } else if app.input == Input::Revision && app.demo() {
        "Offline example · custom text adds a literal note · no model is called"
    } else if app.input == Input::Revision {
        "Enter previews the request. Y sends it. Review the new flow before saving."
    } else if planning.is_some() {
        "Enter to answer   →   type your reply   →   Enter to preview   →   Y to send"
    } else if matches!(app.input, Input::Answer(_)) {
        "Your reply will be attached to this question."
    } else {
        r.events
            .last()
            .and_then(|v| v.split_once("  "))
            .map_or("", |(_, text)| text)
    };
    put(f, 1, h - 3, w - 2, note, highlight());
    let keys = match app.input {
        Input::Answer(_) => "Enter send answer   Esc keep draft   Ctrl-U clear   ↑/↓ read question",
        Input::Revision | Input::PlanAnswer => {
            "Enter preview   Esc keep draft   ←/→ edit   Ctrl-U clear"
        }
        Input::Approval => "Enter approve & run   Esc cancel   ↑/↓ scroll",
        Input::Prompt => "Enter send   ↑/↓ agent   Shift+↑/↓ history   Esc back   Ctrl-U clear",
        Input::Browse if app.archived => {
            "Read-only history   ←/→ revision   p plan   d diff   M messages   q quit"
        }
        Input::Browse => match app.view {
            _ if planning.is_some() && app.view != View::Questions => {
                "Enter answer planner   ! all questions    R revise    E edit manually"
            }
            View::Skills => "↑/↓ select   Space toggle   + add   d remove   J/K scroll   Esc back",
            View::Questions if questions == 0 => "Esc map    M messages",
            View::Questions if r.phase == Phase::Paused => {
                "↑/↓ select question    w continue    Esc map"
            }
            View::Questions => "↑/↓ select question   Enter to answer   Esc map",
            View::Messages => {
                "↑/↓ select   Enter reply   F filter   u unresolved   h hold/release   Esc map"
            }
            _ => match r.phase {
                Phase::Review => "1–9 part   ↑/↓ agent   ←/→ history   R revise   a approve",
                Phase::Blocked | Phase::Declined => "R revise   l activity   d diff   v brief",
                Phase::Ready => "Ready for human review   d diff   v brief   t session   R revise",
                _ if app.demo() => "Space step   ←/→ history   r reset   ↑/↓ agent   ! questions",
                _ => "z pause  w continue  t resume CLI  x cancel  l activity",
            },
        },
        _ => "Enter submit   Esc cancel   Ctrl-U clear",
    };
    put(f, 1, h - 2, w - 2, keys, bold());
    put(
        f,
        1,
        h - 1,
        w - 2,
        if matches!(
            app.input,
            Input::Answer(_) | Input::Revision | Input::PlanAnswer
        ) {
            "←/→ move cursor   Ctrl+A start   Ctrl+E end   Ctrl+P commands"
        } else if !app.demo() && r.phase != Phase::Running {
            "Ctrl+P commands   / revise   ! questions   M messages   ? keys   q detach"
        } else {
            "Ctrl+P commands   / prompt   ! questions   M messages   ? keys   q detach"
        },
        dim(),
    );
}
