// The board of a run. Each step is a card in one of four lanes, and the
// boxed number of a card is the place of its step in the order of the work.
// Only the cards scroll. The lane names and the rest of the screen stay.
use super::*;
use crate::options::wrap;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Lane {
    Waiting,
    Working,
    NeedsYou,
    Done,
}
const LANES: [Lane; 4] = [Lane::Waiting, Lane::Working, Lane::NeedsYou, Lane::Done];
impl Lane {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::Working => "Working",
            Self::NeedsYou => "Needs you",
            Self::Done => "Done",
        }
    }
    fn style(self) -> Style {
        match self {
            Self::Waiting => dim(),
            Self::Working => accent(),
            Self::NeedsYou => highlight(),
            Self::Done => good(),
        }
    }
}
/// One step of the plan, as the screen names it.
pub(super) struct Step<'a> {
    /// The place in the order of the work, from 1.
    pub number: usize,
    pub job: &'a Job,
    pub lane: Lane,
    /// An open question of this step for the human.
    pub question: Option<&'a Message>,
}
/// The steps of the plan in the order of the work.
pub(super) fn steps(app: &App) -> Vec<Step<'_>> {
    let r = &app.run;
    let asked = app.questions();
    let jobs = &r.plan.proposal.jobs;
    let order = r.plan.proposal.sequence();
    let place = |(n, index): (usize, usize)| {
        let job = &jobs[index];
        let question = asked.iter().find(|m| m.from == job.id).copied();
        let lane = match r.tasks[&job.id].status {
            _ if question.is_some() => Lane::NeedsYou,
            Status::Passed => Lane::Done,
            Status::Failed | Status::Unknown => Lane::NeedsYou,
            Status::Running | Status::Waiting => Lane::Working,
            Status::Pending => Lane::Waiting,
        };
        Step {
            number: n + 1,
            job,
            lane,
            question,
        }
    };
    order.into_iter().enumerate().map(place).collect()
}
/// The state of a step in one word. A question for the human comes first.
pub(super) fn word(status: Status, asks_you: bool) -> &'static str {
    match status {
        _ if asks_you => "Needs you",
        Status::Passed => "Done",
        Status::Failed => "Failed",
        Status::Unknown => "Unknown",
        Status::Running => "Working",
        Status::Waiting => "Asking",
        Status::Pending => "Waiting",
    }
}
/// The name of a sender or a receiver: you, the architect or a step.
pub(super) fn name(steps: &[Step], key: &str) -> String {
    match steps.iter().find(|s| s.job.id == key) {
        Some(step) => format!("step {}", step.number),
        None if key == HUMAN => "you".into(),
        None => "the architect".into(),
    }
}
/// A count with its unit, so that it is never read as a step number.
pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        _ => format!("{n} {many}"),
    }
}
/// A text cut to a width. The mark at the end says that it goes on.
pub(super) fn fit(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.into();
    }
    let mut used = 1;
    let keep = |c: &char| {
        used += c.width().unwrap_or(0);
        used <= width
    };
    let mut cut: String = text.chars().take_while(keep).collect();
    cut.truncate(cut.trim_end().len());
    cut + "…"
}
/// The first of some wordings that fits a width, or the last one, cut.
fn first_fit(texts: &[String], width: usize) -> String {
    let fits = texts.iter().find(|t| t.width() <= width);
    fits.map_or_else(|| fit(texts.last().unwrap(), width), String::clone)
}
/// The steps that a step still waits for.
pub(super) fn open_needs(app: &App, steps: &[Step], job: &Job) -> Vec<usize> {
    let open = |id: &&String| app.run.tasks[*id].status != Status::Passed;
    let number = |id: &String| steps.iter().find(|s| s.job.id == *id).map(|s| s.number);
    let mut numbers: Vec<usize> = job.needs.iter().filter(open).filter_map(number).collect();
    numbers.sort_unstable();
    numbers
}
/// The state of a step in a few words, with its mark.
pub(super) fn state(app: &App, steps: &[Step], step: &Step, width: usize) -> (String, Style) {
    let r = &app.run;
    let task = &r.tasks[&step.job.id];
    match task.status {
        Status::Failed => ("❌ failed".into(), bad()),
        Status::Unknown => (fit("❓ result unknown", width), bad()),
        _ if step.lane == Lane::NeedsYou => {
            let files = step.job.paths.join(", ");
            (first_fit(&[step.job.scope(), files], width), dim())
        }
        Status::Passed => (fit("✅ checks passed", width), good()),
        Status::Running => {
            let mark = if app.beat { "🚶" } else { "🏃" };
            (format!("{mark} turn {}", task.turns), accent())
        }
        Status::Waiting => {
            let asked = r.outstanding().find(|m| m.from == step.job.id);
            let who = asked.map_or_else(|| "a peer".into(), |m| name(steps, &m.request.to));
            (fit(&format!("💬 asked {who}"), width), dim())
        }
        Status::Pending => {
            let open = open_needs(app, steps, step.job);
            let list = open.iter().map(usize::to_string).collect::<Vec<_>>();
            let list = list.join(", ");
            let text = match open.len() {
                0 => "ready to start".into(),
                1 => format!("after step {list}"),
                _ => first_fit(
                    &[format!("after steps {list}"), format!("after {list}")],
                    width,
                ),
            };
            (text, dim())
        }
    }
}
/// A row of a card between its two borders, filled to the inner width.
fn row(border: Style, heavy: bool, mut parts: Vec<Span<'static>>, inner: usize) -> Line<'static> {
    let side = if heavy { "┃" } else { "│" };
    let used: usize = parts.iter().map(|s| s.content.width()).sum();
    parts.insert(0, Span::styled(side, border));
    parts.push(Span::raw(" ".repeat(inner.saturating_sub(used))));
    parts.push(Span::styled(side, border));
    Line::from(parts)
}
/// The lines of the card of a step for a lane of a width.
fn card(app: &App, steps: &[Step], step: &Step, width: usize) -> Vec<Line<'static>> {
    let inner = width - 2;
    let selected = app.key() == step.job.id;
    let color = step.lane.style();
    let border = match (selected, step.lane) {
        (_, Lane::NeedsYou) => highlight(),
        (true, _) => accent(),
        _ => dim(),
    };
    let edge = |left: &str, fill: &str, right: &str| {
        Line::styled(format!("{left}{}{right}", fill.repeat(inner)), border)
    };
    let boxed = color.add_modifier(Modifier::BOLD | Modifier::REVERSED);
    let title = clean(step.job.task.trim_end_matches('.'));
    // A wide card keeps a column for the number. A narrow card puts the
    // number at the start of the title, and the other lines use that room.
    let wide = inner >= 23;
    let (number, text) = if wide {
        (format!("{:^4}", step.number), inner - 7)
    } else {
        (format!(" {} ", step.number), inner - 1)
    };
    let indent = if wide { 6 } else { 1 };
    let lead = if wide { 0 } else { number.width() + 1 };
    // The number takes the place of a word in the first line of the title.
    let mut titles = wrap(&format!("{} {title}", "#".repeat(lead)), text);
    titles[0] = titles[0][lead..].trim_start().to_string();
    if titles.len() > 2 {
        // The last row takes what fits of the rest, and a mark.
        titles[1] = fit(&titles[1..].join(" "), text);
        titles.truncate(2);
    }
    let pad = |n: usize| Span::raw(" ".repeat(n));
    let mut lines = vec![if selected {
        edge("┏", "━", "┓")
    } else {
        edge("╭", "─", "╮")
    }];
    for (i, line) in titles.into_iter().enumerate() {
        let mut parts = vec![pad(1)];
        if i == 0 {
            parts.extend([Span::styled(number.clone(), boxed), pad(1)]);
        } else {
            parts.push(pad(indent - 1));
        }
        parts.push(Span::styled(line, bold()));
        lines.push(row(border, selected, parts, inner));
    }
    let cli = app.run.plan.settings[&step.job.id].cli.to_string();
    let who = vec![pad(indent), Span::raw(fit(&cli, text))];
    lines.push(row(border, selected, who, inner));
    let (words, style) = state(app, steps, step, text);
    let what = vec![pad(indent), Span::styled(words, style)];
    lines.push(row(border, selected, what, inner));
    if let Some(question) = step.question {
        let rule = "─".repeat(inner - 2);
        let parts = vec![pad(1), Span::styled(rule, highlight())];
        lines.push(row(border, selected, parts, inner));
        let mut asked = wrap(&clean(&question.request.body), inner - 2);
        if asked.len() > 3 {
            asked[2] = fit(&asked[2..].join(" "), inner - 2);
            asked.truncate(3);
        }
        for line in asked {
            let parts = vec![pad(1), Span::styled(line, highlight())];
            lines.push(row(border, selected, parts, inner));
        }
    }
    lines.push(if selected {
        edge("┗", "━", "┛")
    } else {
        edge("╰", "─", "╯")
    });
    lines
}
/// Draw the four lanes in an area. The cards scroll under the lane names.
pub(super) fn draw(f: &mut Frame, app: &App, steps: &[Step], area: Rect) {
    // A wide terminal has room between the lanes. A narrow one gives each
    // column to the cards.
    let gap = if area.width >= 100 { 2 } else { 1 };
    let lane_w = (area.width - gap - 3 * gap) / 4;
    let view = Rect::new(area.x, area.y + 2, area.width, area.height - 2);
    let mut columns = vec![];
    let mut target = None;
    for lane in LANES {
        let mut lines = vec![];
        let mine = steps.iter().filter(|s| s.lane == lane);
        let mut total = 0;
        for step in mine {
            let top = lines.len();
            lines.extend(card(app, steps, step, lane_w as usize));
            if app.key() == step.job.id {
                target = Some((top as u16, lines.len() as u16));
            }
            total += 1;
        }
        columns.push((lane, total, lines));
    }
    let height = columns.iter().map(|c| c.2.len()).max().unwrap_or(0) as u16;
    let most = height.saturating_sub(view.height);
    let mut offset = app.cards.get().min(most);
    // A step that was selected by its number comes into view.
    if let Some((top, bottom)) = target
        && app.follow.replace(false)
    {
        offset = offset.max(bottom.saturating_sub(view.height)).min(top);
    }
    app.cards.set(offset);
    for (i, (lane, total, lines)) in columns.into_iter().enumerate() {
        let x = area.x + i as u16 * (lane_w + gap);
        let style = lane.style().add_modifier(Modifier::BOLD);
        put(f, x, area.y, lane_w, lane.title(), style);
        let steps = count(total, "step", "steps");
        let at = x + lane_w - steps.width() as u16;
        put(f, at, area.y, lane_w, &steps, dim());
        let rule = "─".repeat(lane_w as usize);
        put(f, x, area.y + 1, lane_w, &rule, lane.style());
        let column = Rect::new(x, view.y, lane_w, view.height);
        f.render_widget(Paragraph::new(lines).scroll((offset, 0)), column);
    }
    // The bar is there only when a card is out of view.
    let x = area.right() - 1;
    let (track, shown) = (u32::from(view.height) - 2, u32::from(view.height));
    let thumb = (track * shown / u32::from(height.max(1))).clamp(1, track);
    let travel = (track - thumb) * u32::from(offset);
    if let Some(start) = travel.checked_div(u32::from(most)) {
        put(f, x, view.y, 1, "▲", dim());
        put(f, x, view.bottom() - 1, 1, "▼", dim());
        for y in 0..track {
            let on = (start..start + thumb).contains(&y);
            let mark = if on { "█" } else { "░" };
            put(f, x, view.y + 1 + y as u16, 1, mark, dim());
        }
    }
}
/// What the run does or needs now, in one sentence.
pub(super) fn headline(app: &App, steps: &[Step]) -> (String, Style) {
    let r = &app.run;
    if app.archived {
        let text = format!("Revision {} is history. It is read only.", r.revision);
        return (text, highlight());
    }
    let asked = app.questions();
    let working = steps.iter().filter(|s| s.lane == Lane::Working).count();
    let plan = r.plan.proposal.questions.len();
    match r.phase {
        Phase::Review if plan == 1 => (
            "The architect has one question for you.".into(),
            highlight(),
        ),
        Phase::Review if plan > 1 => (
            format!("The architect has {plan} questions for you."),
            highlight(),
        ),
        Phase::Review => ("This plan waits for your approval.".into(), highlight()),
        Phase::Declined => ("You declined this plan.".into(), bad()),
        Phase::Paused if super::draw::halt(r).is_some() => (
            "The architect paused the run. It needs you.".into(),
            highlight(),
        ),
        Phase::Paused => ("The run is paused.".into(), highlight()),
        Phase::Blocked => ("The run stopped. It needs you.".into(), bad()),
        Phase::Cancelled => ("The run was cancelled.".into(), bad()),
        Phase::Ready => (
            "All steps are done. The patch is ready for your review.".into(),
            good(),
        ),
        Phase::Running if asked.len() > 1 => (
            format!("{} questions need your answer.", asked.len()),
            highlight(),
        ),
        Phase::Running if asked.iter().any(|m| m.from == LEAD) => {
            ("The architect needs your answer.".into(), highlight())
        }
        Phase::Running if asked.len() == 1 => ("One step needs your answer.".into(), highlight()),
        Phase::Running if working == 1 => ("One step is working.".into(), accent()),
        Phase::Running if working > 1 => (format!("{working} steps are working."), accent()),
        Phase::Running if r.tasks[LEAD].status == Status::Running => {
            ("The architect chooses the next step.".into(), accent())
        }
        Phase::Running => ("No step is working now.".into(), dim()),
    }
}
