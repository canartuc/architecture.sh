use super::*;
use ratatui::text::{Line, Span};
use std::collections::BTreeMap;

/// The most boxes of an architecture. A plan with more parts shows one box
/// for each group of its parts, so that the architecture fits one screen.
pub(super) const MOST: usize = 9;

#[derive(Clone)]
struct Node {
    title: String,
    /// The two lines under the title, each with its style.
    lines: [(String, Style); 2],
    selected: bool,
}
#[derive(Clone)]
struct Link {
    from: usize,
    to: usize,
    text: String,
}
/// A box of the architecture: a part of the plan, or a group of parts.
pub(super) struct Spot {
    pub name: String,
    /// The parts in the box, as indexes of the proposal.
    pub parts: Vec<usize>,
    /// The numbers of the steps that work on the box.
    pub steps: Vec<usize>,
}
/// The boxes of the architecture of a plan. A plan with more parts than one
/// screen holds gets a box for each slice, in the order of the plan, and the
/// last box takes the slices that are left.
pub(super) fn spots(p: &Proposal) -> Vec<Spot> {
    let mut boxes: Vec<Spot> = vec![];
    let whole = p.parts.len() <= MOST;
    for (i, part) in p.parts.iter().enumerate() {
        let name = if whole { &part.name } else { &part.slice };
        let found = boxes.iter().position(|b| !whole && b.name == *name);
        let at = found.unwrap_or_else(|| {
            if boxes.len() == MOST {
                boxes[MOST - 1].name = "Other parts".into();
                return MOST - 1;
            }
            boxes.push(Spot {
                name: name.clone(),
                parts: vec![],
                steps: vec![],
            });
            boxes.len() - 1
        });
        boxes[at].parts.push(i);
        boxes[at].steps.extend(p.steps(&part.id));
        boxes[at].steps.sort_unstable();
    }
    boxes
}
/// The steps of a box in words: `step 2`, `steps 2, 3` or `5 steps`.
pub(super) fn places(steps: &[usize]) -> String {
    let list: Vec<String> = steps.iter().map(usize::to_string).collect();
    match steps.len() {
        0 => String::new(),
        1 => format!("step {}", list[0]),
        2 | 3 => format!("steps {}", list.join(", ")),
        n => format!("{n} steps"),
    }
}
/// The color of a state word.
fn tone(state: &str) -> Style {
    match state {
        "Done" | "new" => good(),
        "Working" => accent(),
        "Needs you" | "Asking" | "changed" => highlight(),
        "Failed" | "Unknown" => bad(),
        "Waiting" => dim(),
        _ => draw::links(),
    }
}
/// The steps in the order of the work, and what each step waits for.
fn chain(r: &Run, who: &str, beat: bool) -> (Vec<Node>, Vec<Link>) {
    let p = &r.plan.proposal;
    let steps: Vec<&Job> = p.sequence().into_iter().map(|i| &p.jobs[i]).collect();
    let number = |id: &str| steps.iter().position(|j| j.id == id).unwrap();
    // A question for the human counts while the run can take the answer.
    let live = matches!(r.phase, Phase::Running | Phase::Paused);
    let asks = |id: &str| live && r.outstanding().any(|m| r.needs_human(m) && m.from == id);
    let mut nodes = vec![];
    let mut links = vec![];
    for (i, j) in steps.iter().enumerate() {
        let state = lanes::word(r.tasks[&j.id].status, asks(&j.id));
        nodes.push(Node {
            title: format!("Step {}", i + 1),
            lines: [
                (format!("{} · {}", j.role, j.cli), dim()),
                (draw::marked(state, beat), tone(state)),
            ],
            selected: who == j.id,
        });
        for need in &j.needs {
            links.push(Link {
                from: number(need),
                to: i,
                text: "in this order".into(),
            });
        }
    }
    (nodes, links)
}
/// The architecture of the plan: a box for each part with its state and its
/// steps, and the relationships that the architect named.
fn parts(p: &Proposal, spot: Option<usize>) -> (Vec<Node>, Vec<Link>) {
    let boxes = spots(p);
    let whole = p.parts.len() <= MOST;
    let mut nodes = vec![];
    for (i, b) in boxes.iter().enumerate() {
        let part = &p.parts[b.parts[0]];
        let state = match part.state {
            _ if !whole => lanes::count(b.parts.len(), "part", "parts"),
            Some(state) => state.word().into(),
            None => String::new(),
        };
        let steps = if whole && p.idle(part) {
            "no step".into()
        } else {
            places(&b.steps)
        };
        nodes.push(Node {
            title: b.name.clone(),
            lines: [(state.clone(), tone(&state)), (steps, dim())],
            selected: spot == Some(i),
        });
    }
    let at = |id: &str| {
        let holds = |b: &Spot| b.parts.iter().any(|i| p.parts[*i].id == id);
        boxes.iter().position(holds).unwrap()
    };
    let mut links: Vec<Link> = vec![];
    for edge in &p.edges {
        let (from, to) = (at(&edge.from), at(&edge.to));
        let twin = links.iter_mut().find(|l| (l.from, l.to) == (from, to));
        match twin {
            // The parts of one group have no arrow between them.
            _ if !whole && from == to => {}
            Some(link) if !whole => link.text = "relationships".into(),
            _ => links.push(Link {
                from,
                to,
                text: edge.relation.clone(),
            }),
        }
    }
    (nodes, links)
}

const JOINTS: [char; 16] = [
    ' ', '╵', '╶', '└', '╷', '│', '┌', '├', '╴', '┘', '─', '┴', '┐', '┤', '┬', '┼',
];
const HEAVY: [char; 16] = [
    ' ', '╹', '╺', '┗', '╻', '┃', '┏', '┣', '╸', '┛', '━', '┻', '┓', '┫', '┳', '╋',
];
type Point = (u16, u16);
#[derive(Default)]
struct LineMap {
    cells: BTreeMap<Point, (usize, bool)>,
    heads: Vec<(Point, char, bool)>,
}
impl LineMap {
    fn connect(&mut self, points: &[Point], active: bool) {
        let mut arrow = ' ';
        for pair in points.windows(2) {
            let (mut x, mut y) = pair[0];
            let (u, v) = pair[1];
            while (x, y) != (u, v) {
                let (a, b, head, next) = if x < u {
                    (2, 8, '▶', (x + 1, y))
                } else if x > u {
                    (8, 2, '◀', (x - 1, y))
                } else if y < v {
                    (4, 1, '▼', (x, y + 1))
                } else {
                    (1, 4, '▲', (x, y - 1))
                };
                for (pt, bits) in [((x, y), a), (next, b)] {
                    let val = self.cells.entry(pt).or_default();
                    val.0 |= bits;
                    val.1 |= active;
                }
                (x, y) = next;
                arrow = head;
            }
        }
        self.heads.push((*points.last().unwrap(), arrow, active));
    }
}
/// The steps in their order. A plan with many steps shows them in pages.
pub(super) fn order(f: &mut Frame, r: &Run, who: &str, beat: bool, area: Rect) -> Vec<String> {
    let (nodes, links) = chain(r, who, beat);
    let grid = paged(&nodes, &links, area);
    render(f, nodes, links, &grid, false, area)
}
/// The architecture of the plan on one screen. `spot` is the selected box.
pub(super) fn draw(f: &mut Frame, p: &Proposal, spot: Option<usize>, area: Rect) -> Vec<String> {
    let (nodes, links) = parts(p, spot);
    chart(f, nodes, links, area)
}
/// The map of one option: each part with its state, and the relations.
pub(super) fn sketch(
    f: &mut Frame,
    option: &crate::options::Alternative,
    focus: usize,
    area: Rect,
) -> Vec<String> {
    let nodes = option
        .parts
        .iter()
        .enumerate()
        .map(|(i, part)| Node {
            title: part.name.clone(),
            lines: [
                (part.state.word().into(), tone(part.state.word())),
                (String::new(), dim()),
            ],
            selected: i == focus,
        })
        .collect();
    let at = |key: &str| option.parts.iter().position(|p| p.id == key).unwrap();
    let links = option
        .edges
        .iter()
        .map(|edge| Link {
            from: at(&edge.from),
            to: at(&edge.to),
            text: edge.relation.clone(),
        })
        .collect();
    chart(f, nodes, links, area)
}
/// Draw all boxes on one screen, or say that the area is too small.
fn chart(f: &mut Frame, nodes: Vec<Node>, links: Vec<Link>, area: Rect) -> Vec<String> {
    match whole(nodes.len(), &links, area) {
        Some(grid) => render(f, nodes, links, &grid, true, area),
        None => {
            let text = "Make the window larger to see the architecture.";
            put(f, area.x, area.y, area.width, text, highlight());
            vec![]
        }
    }
}
/// Where the boxes are, and how large.
struct Grid {
    /// The row and the column of each box that shows.
    cells: Vec<Option<(u16, u16)>>,
    cols: u16,
    bw: u16,
    bh: u16,
    gap: u16,
    space: u16,
}
/// The pages of the order view: the page of the selected step shows.
fn paged(nodes: &[Node], links: &[Link], area: Rect) -> Grid {
    let compact = area.width >= 76 && nodes.iter().all(|n| n.title.width() <= 16);
    let columns = if nodes.len() > 4 && (area.width >= 90 || compact) {
        3
    } else {
        2
    };
    let rows = if area.height >= 18 { 3 } else { 2 };
    let capacity = columns * rows;
    let selected = nodes.iter().position(|n| n.selected);
    let first = selected.unwrap_or(0) / capacity * capacity;
    let last = (first + capacity).min(nodes.len());
    let cols = columns.min(last - first) as u16;
    let count = (last - first).div_ceil(columns) as u16;
    let gap = if cols == 2 { 15 } else { 9 };
    let bw = ((area.width - 4 - gap * (cols - 1)) / cols).min(36);
    let bh = if area.height >= count * 5 + (count - 1) * 3 {
        5
    } else {
        4
    };
    let space = if count == 1 {
        0
    } else {
        ((area.height - count * bh) / (count - 1)).min(5)
    };
    let grid = |index: usize, flip: u16| {
        let i = (index - first) as u16;
        let row = i / cols;
        let col = if flip & (1 << row) == 0 {
            i % cols
        } else {
            cols - 1 - i % cols
        };
        (row, col)
    };
    // Keep the first row fixed. Try both orientations for subsequent rows,
    // preferring adjacent endpoints and then a continuous reading order.
    let flip = (0..(1u16 << count))
        .step_by(2)
        .min_by_key(|mask| {
            let distance: u32 = links
                .iter()
                .filter(|l| (first..last).contains(&l.from) && (first..last).contains(&l.to))
                .map(|l| {
                    let (a, b) = grid(l.from, *mask);
                    let (c, d) = grid(l.to, *mask);
                    u32::from(a.abs_diff(c) + b.abs_diff(d))
                })
                .sum();
            (distance, mask ^ 0b010)
        })
        .unwrap();
    let cell = |i: usize| (first..last).contains(&i).then(|| grid(i, flip));
    Grid {
        cells: (0..nodes.len()).map(cell).collect(),
        cols,
        bw,
        bh,
        gap,
        space,
    }
}
/// What a relationship costs between two cells. Neighbours cost nothing,
/// and a line around a box costs more than a line with one corner.
fn reach(a: usize, b: usize, cols: usize) -> usize {
    let (dy, dx) = ((a / cols).abs_diff(b / cols), (a % cols).abs_diff(b % cols));
    match dy + dx {
        0 | 1 => 0,
        far => 2 * far - 1 + usize::from(dy == 0 || dx == 0),
    }
}
/// The search for the cells of the boxes.
struct Search<'a> {
    links: &'a [Link],
    cols: usize,
    cells: usize,
    /// How many more placements the search can try.
    budget: usize,
    at: Vec<usize>,
    best: (usize, usize, Vec<usize>),
}
impl Search<'_> {
    /// Put box `i` and each box after it. `sum` is the cost of the lines
    /// between the boxes before `i`, and `moved` is how far those are from
    /// the order of the plan.
    fn place(&mut self, i: usize, sum: usize, moved: usize) {
        if (sum, moved) >= (self.best.0, self.best.1) {
            return;
        }
        if i == self.at.len() {
            self.best = (sum, moved, self.at.clone());
            return;
        }
        for cell in 0..self.cells {
            if self.at[..i].contains(&cell) {
                continue;
            }
            if self.budget == 0 {
                return;
            }
            self.budget -= 1;
            self.at[i] = cell;
            let other = |l: &Link| match (l.from == i, l.to == i) {
                (true, false) if l.to < i => Some(l.to),
                (false, true) if l.from < i => Some(l.from),
                _ => None,
            };
            let lines = self.links.iter().filter_map(other);
            let cost: usize = lines.map(|j| reach(cell, self.at[j], self.cols)).sum();
            self.place(i + 1, sum + cost, moved + i.abs_diff(cell));
        }
    }
}
/// Give each box a cell of the grid, so that two boxes with a relationship
/// are neighbours where that is possible. Of two equal answers, the one
/// nearer to the order of the plan wins. The search stops at its budget and
/// keeps the best answer so far, which is the order of the plan at the start.
fn arrange(n: usize, cols: usize, rows: usize, links: &[Link], budget: usize) -> Vec<usize> {
    let start: Vec<usize> = (0..n).collect();
    let pairs = links.iter().filter(|l| l.from != l.to);
    let sum = pairs.map(|l| reach(l.from, l.to, cols)).sum();
    let mut search = Search {
        links,
        cols,
        cells: cols * rows,
        budget,
        at: start.clone(),
        best: (sum, 0, start),
    };
    search.place(0, 0, 0);
    search.best.2
}
thread_local! {
    /// The last arrangement, because the search is the same for each frame.
    static LAST: std::cell::RefCell<(Vec<usize>, Vec<usize>)> = const {
        std::cell::RefCell::new((vec![], vec![]))
    };
}
/// The columns and the rows of a grid for a number of boxes.
fn shape(n: usize) -> (usize, usize) {
    let cols = match n {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    (cols, n.div_ceil(cols).max(1))
}
/// The fewest rows of the screen that hold a number of boxes.
pub(super) fn least(boxes: usize) -> u16 {
    shape(boxes).1 as u16 * 3
}
/// The rows that the architecture takes of `room` rows. The text under it
/// keeps a few rows where that is possible: the rows between the boxes get
/// smaller first, then the boxes.
pub(super) fn height(boxes: usize, room: u16) -> u16 {
    let rows = shape(boxes).1 as u16;
    let need = |bh: u16, space: u16| rows * bh + (rows - 1) * space;
    let sizes = [need(5, 3), need(5, 2), need(3, 2)];
    let fits = sizes.into_iter().find(|h| h + 4 <= room);
    fits.unwrap_or(room.min(need(3, 2)))
}
/// All boxes on one screen. The boxes get smaller before a box is left out,
/// and an area that is too small for the smallest boxes gets no grid.
fn whole(n: usize, links: &[Link], area: Rect) -> Option<Grid> {
    let (cols, rows) = shape(n);
    let (c, count) = (cols as u16, rows as u16);
    let gap = match (c, area.width) {
        (3, 100..) => 12,
        (3, 90..) => 9,
        (3, _) => 5,
        _ => 15,
    };
    let bw = (area.width.saturating_sub(4 + gap * (c - 1)) / c).min(36);
    if n == 0 || n > MOST || bw < 12 || area.height < count * 3 {
        return None;
    }
    // A tall box holds the state and the steps. A short box has them in its
    // border. Two rows between the boxes hold a line with a corner.
    let tall = area.height >= count * 5 + (count - 1) * 2;
    let bh = if tall { 5 } else { 3 };
    let space = match count {
        1 => 0,
        _ => ((area.height - count * bh) / (count - 1)).min(5),
    };
    let mut key = vec![n, cols, rows];
    key.extend(links.iter().flat_map(|l| [l.from, l.to]));
    let at = LAST.with_borrow_mut(|(old, at)| {
        if *old != key {
            *at = arrange(n, cols, rows, links, 200_000);
            *old = key;
        }
        at.clone()
    });
    let cell = |i: usize| Some(((at[i] / cols) as u16, (at[i] % cols) as u16));
    Some(Grid {
        cells: (0..n).map(cell).collect(),
        cols: c,
        bw,
        bh,
        gap,
        space,
    })
}
fn render(
    f: &mut Frame,
    nodes: Vec<Node>,
    links: Vec<Link>,
    grid: &Grid,
    named: bool,
    area: Rect,
) -> Vec<String> {
    let Grid {
        cols,
        bw,
        bh,
        gap,
        space,
        ..
    } = *grid;
    let shown = |i: usize| grid.cells[i].is_some();
    let selected = nodes.iter().position(|n| n.selected);
    let start = area.x + (area.width - bw * cols - gap * (cols - 1)) / 2;
    let position = |index: usize| {
        let (row, col) = grid.cells[index].unwrap();
        Rect::new(
            start + col * (bw + gap),
            area.y + row * (bh + space),
            bw,
            bh,
        )
    };
    let mut paths = LineMap::default();
    let mut labels = vec![];
    let mut detail = vec![];
    let mut neighbors = std::collections::BTreeSet::new();
    for link in &links {
        let (a, b) = (link.from, link.to);
        let active = nodes[a].selected || nodes[b].selected;
        if active || selected.is_none() {
            detail.push(format!(
                "{} → {}   ·   {}",
                nodes[a].title, nodes[b].title, link.text
            ));
        }
        if active {
            neighbors.extend([a, b]);
        }
        if !shown(a) || !shown(b) {
            continue;
        }
        let (s, t) = (position(a), position(b));
        let (sy, ty) = (s.y + bh / 2, t.y + bh / 2);
        let (sx, tx) = (s.x + bw / 2, t.x + bw / 2);
        if a == b {
            paths.connect(
                &[
                    (s.right() - 1, sy),
                    (s.right(), sy),
                    (s.right() + 1, sy),
                    (s.right() + 1, sy - 1),
                    (s.right(), sy - 1),
                ],
                active,
            );
        } else if sy == ty && sx.abs_diff(tx) == bw + gap {
            // Start on the border, drawn last, so the first visible stroke
            // touches the source even when it immediately turns a corner.
            let (l, end) = if sx < tx {
                (s.right() - 1, t.x - 1)
            } else {
                (s.x, t.right())
            };
            paths.connect(&[(l, sy), (end, ty)], active);
            labels.push((
                s.right().min(t.right()),
                sy - 1,
                gap,
                link.text.clone(),
                active,
            ));
        } else if sx == tx && sy.abs_diff(ty) == bh + space {
            // Boxes that touch have no row for an arrow.
            if space == 0 {
                continue;
            }
            let (l, end) = if sy < ty {
                (s.bottom() - 1, t.y - 1)
            } else {
                (s.y, t.bottom())
            };
            paths.connect(&[(sx, l), (tx, end)], active);
            labels.push((
                sx + 2,
                s.bottom().min(t.bottom()),
                bw / 2 - 2,
                link.text.clone(),
                active,
            ));
        } else if space < 2 {
            // A line with a corner needs two rows between the boxes. The
            // text under the map names this relationship.
        } else if sy != ty {
            let y = if ty > sy { s.bottom() } else { s.y - 1 };
            let end = if ty > sy { t.y - 1 } else { t.bottom() };
            // Use the nearest third of each box. This leaves the vertical
            // centerline clear for a second, directly aligned dependency.
            let start_x = if sx < tx {
                s.right() - bw / 3
            } else {
                s.x + bw / 3
            };
            let target_x = if sx > tx {
                t.right() - bw / 3
            } else {
                t.x + bw / 3
            };
            let bus = if tx > sx {
                t.x - gap / 2
            } else {
                t.right() + gap / 2
            };
            let bus = bus.clamp(area.x + 1, area.right() - 2);
            let near = if ty > sy {
                end.saturating_sub(1)
            } else {
                end + 1
            };
            paths.connect(
                &[
                    (start_x, if ty > sy { s.bottom() - 1 } else { s.y }),
                    (start_x, y),
                    (bus, y),
                    (bus, near),
                    (target_x, near),
                    (target_x, end),
                ],
                active,
            );
            if space >= 4 {
                labels.push((bus + 1, y.min(end) + 1, 13, link.text.clone(), active));
            }
        } else {
            // A long same-row edge must point back into the target column.
            let (border, y, end) = if s.y > area.y {
                (s.y, s.y - 2, s.y - 1)
            } else {
                (s.bottom() - 1, s.bottom() + 1, s.bottom())
            };
            paths.connect(&[(sx, border), (sx, y), (tx, y), (tx, end)], active);
            labels.push((sx.min(tx) + bw / 2, y, gap, link.text.clone(), active));
        }
    }
    let ink = |on| {
        if on {
            highlight()
        } else if selected.is_some() {
            dim()
        } else {
            draw::links()
        }
    };
    // A name never covers a line or the head of an arrow.
    let mut occupied: std::collections::BTreeSet<Point> = paths.cells.keys().copied().collect();
    occupied.extend(paths.heads.iter().map(|head| head.0));
    for ((x, y), (bits, on)) in paths.cells {
        let glyph = if on { HEAVY[bits] } else { JOINTS[bits] };
        put(f, x, y, 1, &glyph.to_string(), ink(on));
    }
    // Prioritize labels on the selected path. Every edge is also described
    // in the details panel, even when its label cannot fit between boxes.
    // Narrow columns hold no name, so no arrow gets one there.
    if named && gap >= 9 {
        labels.sort_by_key(|label| !label.4);
        for (x, y, w, text, on) in labels {
            let w = w.min(area.right().saturating_sub(x));
            // A name that is cut says less than no name.
            let fits = text.width() <= usize::from(w);
            if fits && (x..x + w).all(|p| !occupied.contains(&(p, y))) {
                center(f, Rect::new(x, y, w, 1), &text, ink(on));
                occupied.extend((x..x + w).map(|p| (p, y)));
            }
        }
    }
    for ((x, y), arrow, on) in paths.heads {
        put(f, x, y, 1, &arrow.to_string(), ink(on));
    }
    for (i, n) in nodes.iter().enumerate().filter(|(i, _)| shown(*i)) {
        let rect = position(i);
        let color = if n.selected {
            highlight()
        } else if neighbors.contains(&i) {
            accent()
        } else {
            dim()
        };
        let border = if n.selected {
            BorderType::Double
        } else {
            BorderType::Rounded
        };
        let mut frame = Block::bordered()
            .style(surface())
            .border_type(border)
            .border_style(color);
        let [(upper, first), (lower, second)] = &n.lines;
        // A short box has its two lines in its border.
        if bh == 3 && !upper.is_empty() {
            frame = frame.title_top(Span::styled(format!(" {upper} "), *first));
        }
        if bh == 3 && !lower.is_empty() {
            let text = Span::styled(format!(" {lower} "), *second);
            frame = frame.title_bottom(Line::from(text).right_aligned());
        }
        f.render_widget(frame, rect);
        let row = |y| Rect::new(rect.x + 1, rect.y + y, bw - 2, 1);
        center(
            f,
            row(1),
            &n.title,
            if n.selected { highlight() } else { secondary() },
        );
        if bh == 5 {
            center(f, row(2), upper, *first);
        }
        if bh > 3 {
            center(f, row(bh - 2), lower, *second);
        }
    }
    let count = grid.cells.iter().flatten().count();
    if count < nodes.len() {
        let first = grid.cells.iter().position(Option::is_some).unwrap();
        put(
            f,
            area.x,
            area.y - 1,
            area.width - 30,
            &format!(
                "Showing {}–{} of {} · ↑/↓ for more",
                first + 1,
                first + count,
                nodes.len()
            ),
            dim(),
        );
    }
    detail
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(from: usize, to: usize) -> Link {
        Link {
            from,
            to,
            text: String::new(),
        }
    }

    #[test]
    fn boxes_with_a_relationship_become_neighbours() {
        let costs = [1, 3, 4, 2, 6, 5, 8].map(|cell| reach(0, cell, 3));
        assert_eq!(costs, [0, 0, 3, 4, 4, 5, 7]);
        // A chain of nine has a path through the grid with no corner.
        let chain: Vec<Link> = (0..8).map(|i| link(i, i + 1)).collect();
        let at = arrange(9, 3, 3, &chain, 200_000);
        assert!(chain.iter().all(|l| reach(at[l.from], at[l.to], 3) == 0));
        assert_eq!(at[..3], [0, 1, 2]);
        // With no relationship, and with one that a box has with itself, the
        // order of the plan stays. So it does when the search has no budget.
        let order: Vec<usize> = (0..9).collect();
        assert_eq!(arrange(9, 3, 3, &[link(4, 4)], 200_000), order);
        assert_eq!(arrange(9, 3, 3, &chain, 0), order);
        // A box with four relationships goes to the middle.
        let hub: Vec<Link> = (1..5).map(|i| link(0, i)).collect();
        assert_eq!(arrange(5, 3, 3, &hub, 200_000)[0], 4);
    }

    #[test]
    fn the_grid_follows_the_area() {
        let shapes = [0, 1, 2, 4, 5, 6, 7, 9].map(shape);
        let grids = [
            (1, 1),
            (1, 1),
            (2, 1),
            (2, 2),
            (3, 2),
            (3, 2),
            (3, 3),
            (3, 3),
        ];
        assert_eq!(shapes, grids);
        assert_eq!([least(1), least(4), least(9)], [3, 6, 9]);
        // The text under the map keeps four rows where that is possible.
        let rows = [26, 24, 20, 14, 10].map(|room| height(9, room));
        assert_eq!(rows, [21, 19, 13, 13, 10]);
        assert_eq!([height(2, 14), height(5, 14)], [5, 8]);
        let grid = |n: usize, w: u16, h: u16| {
            let g = whole(n, &[], Rect::new(0, 0, w, h)).unwrap();
            (g.cols, g.gap, g.bw, g.bh, g.space)
        };
        assert_eq!(grid(9, 116, 21), (3, 12, 29, 5, 3));
        assert_eq!(grid(9, 96, 19), (3, 9, 24, 5, 2));
        assert_eq!(grid(9, 78, 13), (3, 5, 21, 3, 2));
        assert_eq!(grid(9, 78, 11), (3, 5, 21, 3, 1));
        assert_eq!(grid(9, 78, 9), (3, 5, 21, 3, 0));
        assert_eq!(grid(4, 78, 12), (2, 15, 29, 5, 2));
        assert_eq!(grid(1, 78, 4), (1, 15, 36, 3, 0));
        assert_eq!(grid(1, 200, 9), (1, 15, 36, 5, 0));
        // No boxes, too many boxes, a narrow area and a low area have no grid.
        let none = |n: usize, w: u16, h: u16| whole(n, &[], Rect::new(0, 0, w, h)).is_none();
        assert!(none(0, 78, 13) && none(10, 78, 13) && none(9, 40, 30) && none(9, 78, 8));
        // The same boxes get the same cells again without a new search.
        let links = [link(0, 3), link(3, 1)];
        let area = Rect::new(0, 0, 78, 13);
        let first = whole(5, &links, area).unwrap().cells;
        assert_eq!(whole(5, &links, area).unwrap().cells, first);
        assert_ne!(whole(5, &[], area).unwrap().cells, first);
    }
}
