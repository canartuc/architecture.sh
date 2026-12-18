use super::*;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Node {
    key: String,
    title: String,
    detail: String,
    state: String,
    selected: bool,
}
#[derive(Clone)]
struct Link {
    from: usize,
    to: usize,
    text: String,
}

fn network(r: &Run, who: &str, order: bool) -> (Vec<Node>, Vec<Link>) {
    let p = &r.plan.proposal;
    let mut nodes = vec![];
    let mut links = vec![];
    // The steps in the order of the work. A box shows the number of its step.
    let steps: Vec<&Job> = p.sequence().into_iter().map(|i| &p.jobs[i]).collect();
    let number = |id: &str| steps.iter().position(|j| j.id == id).unwrap();
    // A question for the human counts while the run can take the answer.
    let live = matches!(r.phase, Phase::Running | Phase::Paused);
    let asks = |id: &str| live && r.outstanding().any(|m| r.needs_human(m) && m.from == id);
    if order {
        for (i, j) in steps.iter().enumerate() {
            nodes.push(Node {
                key: j.id.clone(),
                title: format!("Step {}", i + 1),
                detail: format!("{} · {}", j.role, j.cli),
                state: lanes::word(r.tasks[&j.id].status, asks(&j.id)).into(),
                selected: who == j.id,
            });
        }
        for (i, j) in steps.iter().enumerate() {
            for need in &j.needs {
                links.push(Link {
                    from: number(need),
                    to: i,
                    text: "in this order".into(),
                });
            }
        }
    } else {
        for part in &p.parts {
            let assignments: Vec<_> = p.jobs.iter().filter(|j| j.part == part.id).collect();
            let mut places: Vec<usize> = assignments.iter().map(|j| number(&j.id) + 1).collect();
            places.sort_unstable();
            let places: Vec<String> = places.iter().map(usize::to_string).collect();
            let unit = if places.len() == 1 { "step" } else { "steps" };
            // A part shows the state of its steps that needs the most care.
            let words: Vec<&str> = assignments
                .iter()
                .map(|j| lanes::word(r.tasks[&j.id].status, asks(&j.id)))
                .collect();
            let rank = ["Needs you", "Failed", "Unknown", "Asking", "Working"];
            let first = rank.into_iter().find(|w| words.contains(w));
            let state = match first {
                _ if words.iter().all(|w| *w == "Done") => "Done",
                Some(word) => word,
                None => "Waiting",
            };
            nodes.push(Node {
                key: part.id.clone(),
                title: part.name.clone(),
                detail: format!("{unit} {}", places.join(", ")),
                state: state.into(),
                selected: assignments.iter().any(|j| j.id == who),
            });
        }
        for edge in &p.edges {
            let find = |id: &str| nodes.iter().position(|n| n.key == id).unwrap();
            links.push(Link {
                from: find(&edge.from),
                to: find(&edge.to),
                text: edge.relation.clone(),
            });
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
pub(super) fn draw(
    f: &mut Frame,
    r: &Run,
    who: &str,
    order: bool,
    beat: bool,
    area: Rect,
) -> Vec<String> {
    let (nodes, links) = network(r, who, order);
    render(f, nodes, links, order, beat, area)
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
            key: part.id.clone(),
            title: format!("{} {}", i + 1, part.name),
            detail: String::new(),
            state: format!("{:?}", part.state).to_lowercase(),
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
    render(f, nodes, links, false, false, area)
}
fn render(
    f: &mut Frame,
    nodes: Vec<Node>,
    links: Vec<Link>,
    order: bool,
    beat: bool,
    area: Rect,
) -> Vec<String> {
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
    let visible = &nodes[first..last];
    let cols = columns.min(visible.len()) as u16;
    let count = visible.len().div_ceil(columns) as u16;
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
    let start = area.x + (area.width - bw * cols - gap * (cols - 1)) / 2;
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
    let position = |index: usize| {
        let (row, col) = grid(index, flip);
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
        if !(first..last).contains(&a) || !(first..last).contains(&b) {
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
    for ((x, y), (bits, on)) in paths.cells {
        let glyph = if on { HEAVY[bits] } else { JOINTS[bits] };
        put(f, x, y, 1, &glyph.to_string(), ink(on));
    }
    // Prioritize labels on the selected path. Every edge is also described
    // in the details panel, even when its label cannot fit between boxes.
    if !order {
        labels.sort_by_key(|label| !label.4);
        let mut occupied = std::collections::BTreeSet::new();
        for ((x, y), _, _) in &paths.heads {
            occupied.insert((*x, *y));
        }
        for (x, y, w, text, on) in labels {
            let w = w.min(area.right().saturating_sub(x));
            if w > 0 && (x..x + w).all(|p| !occupied.contains(&(p, y))) {
                center(f, Rect::new(x, y, w, 1), &text, ink(on));
                occupied.extend((x..x + w).map(|p| (p, y)));
            }
        }
    }
    for ((x, y), arrow, on) in paths.heads {
        put(f, x, y, 1, &arrow.to_string(), ink(on));
    }
    for (i, n) in visible.iter().enumerate() {
        let rect = position(first + i);
        let color = if n.selected {
            highlight()
        } else if neighbors.contains(&(first + i)) {
            accent()
        } else {
            dim()
        };
        let border = if n.selected {
            BorderType::Double
        } else {
            BorderType::Rounded
        };
        f.render_widget(
            Block::bordered()
                .style(surface())
                .border_type(border)
                .border_style(color),
            rect,
        );
        let row = |y| Rect::new(rect.x + 1, rect.y + y, bw - 2, 1);
        center(
            f,
            row(1),
            &n.title,
            if n.selected { highlight() } else { secondary() },
        );
        if bh == 5 {
            center(f, row(2), &n.detail, dim());
        }
        let state = match n.state.as_str() {
            "Done" | "new" => good(),
            "Working" => accent(),
            "Needs you" | "Asking" | "changed" => highlight(),
            "Failed" | "Unknown" => bad(),
            "Waiting" => dim(),
            _ => draw::links(),
        };
        center(f, row(bh - 2), &draw::marked(&n.state, beat), state);
    }
    if visible.len() < nodes.len() {
        put(
            f,
            area.x,
            area.y - 1,
            area.width - 30,
            &format!(
                "Showing {}–{} of {} · ↑/↓ for more",
                first + 1,
                last,
                nodes.len()
            ),
            dim(),
        );
    }
    detail
}
