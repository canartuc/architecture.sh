use super::*;
pub(super) fn normal() -> Style {
    Style::default()
}
pub(super) fn dim() -> Style {
    normal().fg(Color::DarkGray)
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
pub(super) fn center(f: &mut Frame, area: Rect, text: &str, style: Style) {
    let pad = area.width.saturating_sub(text.width() as u16) / 2;
    put(f, area.x + pad, area.y, area.width, text, style);
}
pub(super) fn panel(f: &mut Frame, area: Rect, text: &str, scroll: u16) {
    let paragraph = Paragraph::new(clean(text))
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
                normal().fg(Color::Black).bg(Color::Cyan)
            } else if t.status == Status::Passed {
                good()
            } else if state == "YOU" {
                highlight()
            } else {
                normal()
            };
            lines.push((
                format!(
                    "   {:9} {:6} {state}",
                    j.role.chars().take(9).collect::<String>(),
                    j.cli.bin()
                ),
                color,
            ));
        }
    }
    put(f, 1, 2, 30, "ARCHITECT", accent());
    put(
        f,
        1,
        3,
        30,
        &format!("  {}", r.plan.architect.cli),
        if app.sel == 0 { highlight() } else { normal() },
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
        let mut v = format!("{} · {:?}\n", j.task, t.status);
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
    text += &format!(
        "Requested {}   ·   Reported {}\n",
        app.settings().label(),
        if t.actual.is_empty() {
            "unknown"
        } else {
            &t.actual
        }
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
    if let Some(q) = app.questions().first() {
        text = format!(
            "{} → You   {}   Enter reply\n{text}",
            q.from, q.request.body
        );
    } else if let Some(m) = r.outstanding().next() {
        text = format!("{} → {}   {}\n{text}", m.from, m.request.to, m.request.body);
    }
    text
}
pub(super) fn view(app: &App) -> String {
    let r = &app.run;
    match app.view {
        View::Plan => format!(
            "{}\n\nOriginal plan\n{}",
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
            for (i, m) in list.iter().enumerate() {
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
const HELP_TEXT: &str = "Architecture.sh  /  keys\n\n1–9 select a part   0 architect   ↑/↓ assignment   J/K scroll\ng map   o prerequisites   p plan   v Markdown brief   d diff   l events\n/ prompt selected agent   ! human questions   Enter answer   M messages\nF filter messages   u unresolved   h hold/release selected delivery\ns skills   Space enable   + add   d remove custom   Esc return\nc CLI   m model   e effort   E edit complete plan JSON in $EDITOR\nT edit template   D restore template   P use project .architecture/plan.md\na review approval   PgUp/PgDn scroll   n decline   R request changes\nz pause dispatch   x cancel   w continue   t foreground resume after a turn\n←/→ history   q detach   Esc map   demo: Space step, r reset\n\nLive prompts are queued for the next turn. No implicit wake-ups.\nProvider results are reviewed locally. There is no automatic merge.";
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
    put(
        f,
        1,
        0,
        w - 32,
        &format!("architecture.sh   /   {}", r.plan.feature),
        bold(),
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
        if r.phase == Phase::Blocked {
            bad()
        } else {
            highlight()
        },
    );
    if x > 1 {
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
            if v == app.view { accent() } else { dim() },
        );
        left += label.len() as u16 + 2;
    }
    let questions = app.questions().len();
    if questions > 0 {
        put(
            f,
            w - 17,
            2,
            16,
            &format!("{questions} needs you"),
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
            "APPROVAL   ·   Type {} and Enter   ·   PgUp/PgDn review",
            &app.expected[..8]
        ),
        Input::Answer(mid) => format!(
            "Reply to {} · human question #{mid}",
            app.run.question(mid).map_or("agent", |q| &q.from)
        ),
        Input::Skill => "New skill · Name = instructions or local Markdown path".into(),
        Input::Filter => "Filter by slice, part or assignment".into(),
        Input::Revision => "Request design changes · Enter to preview".into(),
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
    let msg = if app.input == Input::Browse {
        c.filter(|s| !s.draft.is_empty()).map_or_else(
            || "Press / to prompt this agent".into(),
            |c| format!("Draft · {}", c.draft),
        )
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
        if app.input == Input::Browse {
            dim()
        } else {
            bold()
        },
    );
    let note = if !app.note.is_empty() {
        app.note.as_str()
    } else {
        r.events
            .last()
            .and_then(|v| v.split_once("  "))
            .map_or("", |(_, text)| text)
    };
    put(f, 1, h - 3, w - 2, note, highlight());
    let keys = match app.input {
        Input::Approval => "Enter approve & run   Esc cancel   PgUp/PgDn scroll",
        Input::Prompt => {
            "Enter send   ↑/↓ agent   ←/→ edit   PgUp/Dn history   Esc back   Ctrl-U clear"
        }
        Input::Browse if app.archived => {
            "Read-only history   ←/→ revision   p plan   d diff   M messages   q quit"
        }
        Input::Browse => match app.view {
            View::Skills => "↑/↓ select   Space toggle   + add   d remove   J/K scroll   Esc back",
            View::Questions => "↑/↓ select   Enter answer   Esc map",
            View::Messages => {
                "↑/↓ select   Enter reply   F filter   u unresolved   h hold/release   Esc map"
            }
            _ => match r.phase {
                Phase::Review => {
                    "1–9 part  ↑/↓ agent  c CLI  m model  e effort  s skills  E edit  a approve"
                }
                Phase::Blocked | Phase::Declined => "R revise   l activity   d diff   v brief",
                Phase::Ready => "Ready for human review   d diff   v brief   t session   R revise",
                _ if app.demo() => "Space step   Enter reply   ←/→ history   r reset   ↑/↓ agent",
                _ => "Enter reply  z pause  w continue  t resume CLI  x cancel  l activity",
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
        "/ prompt  ! questions  M messages  J/K scroll  ? keys  Esc map  q detach",
        dim(),
    );
}
