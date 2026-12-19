use super::*;
use crossterm::style::force_color_output;
use std::env;

// Keep the notices with exported HTML, which can travel independently of
// the release archive and the source checkout.
pub(super) const NOTICES: (&str, &[u8]) = (
    "THEME-LICENSES.txt",
    concat!(
        "architecture.sh maps colors to terminal roles and adjusts them for contrast.\n",
        "\nCatppuccin Mocha\n",
        include_str!("../../docs/theme-licenses/catppuccin.txt"),
        "\nTokyo Night · Folke Lemaitre\n",
        include_str!("../../docs/theme-licenses/tokyo-night.txt"),
        "\nDracula\n",
        include_str!("../../docs/theme-licenses/dracula.txt"),
        "\nNord\n",
        include_str!("../../docs/theme-licenses/nord.txt"),
        "\nGruvbox Dark\n",
        include_str!("../../docs/theme-licenses/gruvbox.txt"),
        "\nOne Dark\n",
        include_str!("../../docs/theme-licenses/one-dark.txt"),
        "\nKanagawa Wave\n",
        include_str!("../../docs/theme-licenses/kanagawa.txt"),
        "\nSolarized Light\n",
        include_str!("../../docs/theme-licenses/solarized.txt"),
        "\nRosé Pine Dawn\n",
        include_str!("../../docs/theme-licenses/rose-pine.txt"),
        "\nGitHub Light\n",
        include_str!("../../docs/theme-licenses/github-light.txt"),
    )
    .as_bytes(),
);

struct Theme {
    id: &'static str,
    label: &'static str,
    colors: [u32; 10],
}

// Adapted from the upstream palettes pinned in docs/themes.md.
// Each row holds canvas, panel, text, muted, accent, secondary, links, success, warning, error.
#[rustfmt::skip]
const THEMES: [Theme; 10] = [
    Theme { id: "catppuccin", label: "Catppuccin Mocha",
        colors: [0x1e1e2e, 0x181825, 0xcdd6f4, 0x9399b2, 0x89b4fa, 0xcba6f7, 0x94e2d5, 0xa6e3a1, 0xf9e2af, 0xf38ba8] },
    Theme { id: "tokyo-night", label: "Tokyo Night",
        colors: [0x1a1b26, 0x16161e, 0xc0caf5, 0xa9b1d6, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0x9ece6a, 0xe0af68, 0xf7768e] },
    Theme { id: "dracula", label: "Dracula",
        colors: [0x282a36, 0x44475a, 0xf8f8f2, 0x6272a4, 0xbd93f9, 0xff79c6, 0x8be9fd, 0x50fa7b, 0xf1fa8c, 0xff5555] },
    Theme { id: "nord", label: "Nord",
        colors: [0x2e3440, 0x3b4252, 0xeceff4, 0x81a1c1, 0x88c0d0, 0xb48ead, 0x8fbcbb, 0xa3be8c, 0xebcb8b, 0xbf616a] },
    Theme { id: "gruvbox", label: "Gruvbox Dark",
        colors: [0x282828, 0x3c3836, 0xebdbb2, 0xa89984, 0x8ec07c, 0xd3869b, 0x83a598, 0xb8bb26, 0xfabd2f, 0xfb4934] },
    Theme { id: "one-dark", label: "One Dark",
        colors: [0x282c34, 0x21252b, 0xabb2bf, 0x848b98, 0x61afef, 0xc678dd, 0x56b6c2, 0x98c379, 0xe5c07b, 0xe86671] },
    Theme { id: "kanagawa", label: "Kanagawa Wave",
        colors: [0x1f1f28, 0x2a2a37, 0xdcd7ba, 0x938aa9, 0x7e9cd8, 0x957fb8, 0x7fb4ca, 0x98bb6c, 0xe6c384, 0xe46876] },
    Theme { id: "solarized", label: "Solarized Light",
        colors: [0xfdf6e3, 0xeee8d5, 0x586e75, 0x657b83, 0x268bd2, 0x6c71c4, 0x2aa198, 0x859900, 0xb58900, 0xdc322f] },
    Theme { id: "rose-pine", label: "Rosé Pine Dawn",
        colors: [0xfaf4ed, 0xf2e9e1, 0x464261, 0x797593, 0x286983, 0x907aa9, 0x56949f, 0x286983, 0xea9d34, 0xb4637a] },
    Theme { id: "github-light", label: "GitHub Light",
        colors: [0xffffff, 0xf6f8fa, 0x1f2328, 0x57606a, 0x0550ae, 0x6639ba, 0x0a3069, 0x116329, 0x9a6700, 0xcf222e] },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Auto,
    Mono,
    Named(usize),
}

impl Choice {
    pub(super) fn choices() -> impl Iterator<Item = (Self, &'static str)> {
        THEMES
            .iter()
            .enumerate()
            .map(|(i, theme)| (Self::Named(i), theme.label))
            .chain([(Self::Auto, "Automatic"), (Self::Mono, "Monochrome")])
    }
    pub(crate) fn parse(name: &str) -> Result<Self> {
        match name {
            "auto" => Ok(Self::Auto),
            "mono" => Ok(Self::Mono),
            _ => THEMES
                .iter()
                .position(|t| t.id == name)
                .map(Self::Named)
                .context("Unknown theme. See archsh theme list or run archsh theme reset"),
        }
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mono => "mono",
            Self::Named(i) => THEMES[i].id,
        }
    }

    fn effective(self, no_color: bool) -> Self {
        match self {
            Self::Auto if no_color => Self::Mono,
            Self::Auto => Self::Named(0),
            other => other,
        }
    }

    fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(raw) => Self::parse(raw.trim()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::Auto),
            Err(e) => Err(e.into()),
        }
    }

    fn current() -> Result<Self> {
        if let Ok(value) = env::var("ARCHSH_THEME") {
            return Self::parse(&value);
        }
        Self::load(&home()?.join("theme"))
    }

    fn save(self, dir: &Path) -> Result<()> {
        save_preference(dir, "theme", self.id())
    }
}

fn no_color() -> bool {
    env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}

pub(crate) fn command(args: &[&str]) -> Result<()> {
    match args {
        [] => {
            let pref = Choice::current()?;
            crate::say(format_args!(
                "Theme {} · active {}",
                pref.id(),
                pref.effective(no_color()).id()
            ))?;
        }
        ["list"] => {
            for theme in &THEMES {
                crate::say(format_args!("{:16}{}", theme.id, theme.label))?;
            }
            crate::say(format_args!(
                "Use archsh theme NAME, mono or auto. Press Ctrl+P and search for theme."
            ))?;
        }
        [name] | ["set", name] => {
            let pref = if *name == "reset" {
                Choice::Auto
            } else {
                Choice::parse(name)?
            };
            pref.save(&home()?)?;
            crate::say(format_args!("Saved theme {}", pref.id()))?;
        }
        _ => bail!("Use archsh theme [list|NAME|reset]"),
    }
    Ok(())
}

fn rgb_terminal(program: &str, color_term: &str, term: &str) -> bool {
    program != "Apple_Terminal"
        && (matches!(color_term, "truecolor" | "24bit") || term.ends_with("-direct"))
}

// Use the fixed xterm cube and grayscale, avoiding user-programmable ANSI slots.
fn xterm(index: u8) -> u32 {
    if index >= 232 {
        return u32::from(8 + (index - 232) * 10) * 0x010101;
    }
    let level = |v: u8| [0, 95, 135, 175, 215, 255][usize::from(v % 6)];
    let n = index - 16;
    u32::from_be_bytes([0, level(n / 36), level(n / 6), level(n)])
}

fn luminance(rgb: u32) -> f64 {
    let [_, r, g, b] = rgb.to_be_bytes();
    let linear = |v: u8| {
        let c = f64::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    a.max(b) / a.min(b)
}

fn distance(a: u32, b: u32) -> u32 {
    a.to_be_bytes()
        .into_iter()
        .zip(b.to_be_bytes())
        .map(|(x, y)| u32::from(x.abs_diff(y)).pow(2))
        .sum()
}

struct Palette([Color; 10]);

impl Palette {
    fn new(theme: &Theme, rgb: bool) -> Self {
        let mut pixels = theme.colors;
        let mut colors = [Color::Reset; 10];
        for i in 0..pixels.len() {
            let original = pixels[i];
            let readable =
                |color| i < 2 || pixels[..2].iter().all(|bg| contrast(*bg, color) >= 4.5);
            // Preserve the upstream color when possible. Keep text readable on
            // both surfaces, including after quantization on Terminal.app.
            if rgb {
                let target = if luminance(pixels[0]) > 0.5 { 0 } else { 255 };
                let mut color = original;
                for step in 1..=100 {
                    if readable(color) {
                        break;
                    }
                    color = u32::from_be_bytes(
                        original
                            .to_be_bytes()
                            .map(|v| ((u32::from(v) * (100 - step) + target * step) / 100) as u8),
                    ) & 0xFFFFFF;
                }
                let [_, r, g, b] = color.to_be_bytes();
                colors[i] = Color::Rgb(r, g, b);
            } else {
                let index = (16..=255)
                    .filter(|idx| readable(xterm(*idx)))
                    .min_by_key(|idx| distance(original, xterm(*idx)))
                    .unwrap();
                colors[i] = Color::Indexed(index);
                pixels[i] = xterm(index);
            }
        }
        Self(colors)
    }

    // Widgets use a small set of role markers. Resolve them at the frame
    // boundary so even blank cells and wrapped text use the active palette.
    fn apply(&self, f: &mut Frame) {
        let [
            base,
            panel,
            text,
            muted,
            accent,
            secondary,
            links,
            success,
            warning,
            error,
        ] = self.0;
        for cell in &mut f.buffer_mut().content {
            cell.bg = match cell.bg {
                Color::DarkGray => panel,
                _ => base,
            };
            cell.fg = match cell.fg {
                Color::DarkGray => muted,
                Color::Cyan => accent,
                Color::Magenta => secondary,
                Color::Blue => links,
                Color::Green => success,
                Color::Yellow => warning,
                Color::Red => error,
                Color::Rgb(..) | Color::Indexed(_) => cell.fg,
                _ => text,
            };
        }
    }
}

pub(super) struct Screen {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    pub(super) fonts: font::Fonts,
    palettes: [Palette; THEMES.len()],
    selected: Choice,
}

impl Screen {
    pub(super) fn theme_label(&self) -> &'static str {
        match self.selected {
            Choice::Named(i) => THEMES[i].label,
            other => other.id(),
        }
    }

    pub(super) fn new(pref: Appearance) -> Result<Self> {
        let selected = match pref.theme {
            Some(choice) => choice,
            None => Choice::current()?,
        };
        let rgb = rgb_terminal(
            &env::var("TERM_PROGRAM").unwrap_or_default(),
            &env::var("COLORTERM").unwrap_or_default(),
            &env::var("TERM").unwrap_or_default(),
        );
        let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        terminal.clear()?;
        // Explicit choices override NO_COLOR for this process only. In mono
        // mode the renderer strips color markers and retains text emphasis.
        force_color_output(true);
        Ok(Self {
            terminal,
            fonts: font::Fonts::new(pref.font)?,
            palettes: std::array::from_fn(|i| Palette::new(&THEMES[i], rgb)),
            selected,
        })
    }

    fn render(&mut self, choice: Choice, paint: impl FnOnce(&mut Frame)) -> io::Result<()> {
        let palette = match choice.effective(no_color()) {
            Choice::Named(i) => &self.palettes[i],
            _ => &Palette([Color::Reset; 10]),
        };
        self.terminal.draw(|f| {
            paint(f);
            palette.apply(f);
        })?;
        Ok(())
    }

    pub(super) fn clear(&mut self) -> io::Result<()> {
        self.terminal.clear()
    }

    pub(super) fn size(&self) -> io::Result<ratatui::layout::Size> {
        self.terminal.size()
    }

    pub(super) fn draw(&mut self, paint: impl FnOnce(&mut Frame)) -> io::Result<()> {
        self.render(self.selected, paint)
    }

    pub(super) fn pick(
        &mut self,
        start: Option<Choice>,
        backdrop: impl Fn(&mut Frame),
    ) -> Result<()> {
        let mut selected = match start.unwrap_or(self.selected).effective(no_color()) {
            Choice::Named(i) => i,
            _ => 0,
        };
        let chips = self
            .palettes
            .each_ref()
            .map(|p| [p.0[4], p.0[5], p.0[7], p.0[8], p.0[9]]);
        // Start on the saved choice, so Enter without a move keeps auto or mono.
        let mut candidate = start.unwrap_or(self.selected);
        loop {
            self.render(candidate, |f| {
                backdrop(f);
                picker(f, candidate, &chips);
            })?;
            let Event::Key(k) = next_event()? else {
                continue;
            };
            if exit(k) || k.code == KeyCode::Esc {
                return Ok(());
            }
            match k.code {
                KeyCode::Enter => {
                    candidate.save(&home()?)?;
                    self.selected = candidate;
                    return Ok(());
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = (selected + THEMES.len() - 1) % THEMES.len()
                }
                KeyCode::Down | KeyCode::Char('j') => selected = (selected + 1) % THEMES.len(),
                KeyCode::Char(c @ '0'..='9') => selected = (c as usize - '0' as usize + 9) % 10,
                KeyCode::Char('a') => {
                    candidate = Choice::Auto;
                    continue;
                }
                KeyCode::Char('m') => {
                    candidate = Choice::Mono;
                    continue;
                }
                _ => continue,
            }
            candidate = Choice::Named(selected);
        }
    }
}

fn picker(f: &mut Frame, candidate: Choice, chips: &[[Color; 5]; 10]) {
    let a = f.area();
    if a.width < 32 || a.height < 18 {
        put(
            f,
            0,
            0,
            a.width,
            "Resize to 32 × 18 · Esc back",
            highlight(),
        );
        return;
    }
    let area = Rect::new(0, (a.height - 18) / 2, 32, 18);
    let y = area.y;
    clear(f, area);
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .style(surface())
            .border_style(accent()),
        area,
    );
    put(f, 2, y + 1, 28, "Theme preview", accent());
    for (i, theme) in THEMES.iter().enumerate() {
        let row = y + 3 + i as u16;
        let active = candidate == Choice::Named(i);
        let label = format!(
            "{} {} {:17}",
            if active { "›" } else { " " },
            (i + 1) % 10,
            theme.label
        );
        put(
            f,
            1,
            row,
            23,
            &label,
            if active { selected_row() } else { normal() },
        );
        if candidate.effective(no_color()) != Choice::Mono {
            for (j, color) in chips[i].iter().enumerate() {
                put(f, 24 + j as u16, row, 1, "■", normal().fg(*color));
            }
        }
    }
    put(
        f,
        2,
        y + 14,
        28,
        &format!(
            "a auto  m mono   {}",
            match candidate {
                Choice::Auto => "› auto",
                Choice::Mono => "› mono",
                _ => "↑/↓ move",
            }
        ),
        dim(),
    );
    put(f, 2, y + 16, 28, "Enter save    Esc cancel", bold());
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use std::collections::BTreeSet;

    #[test]
    fn ten_distinct_readable_palettes_for_rgb_and_xterm() {
        let value = |color| match color {
            Color::Rgb(r, g, b) => Some(u32::from_be_bytes([0, r, g, b])),
            Color::Indexed(idx) => Some(xterm(idx)),
            _ => None,
        };
        assert!(value(Color::Reset).is_none());
        for rgb in [true, false] {
            let mut signatures = BTreeSet::new();
            for (i, theme) in THEMES.iter().enumerate() {
                let pref = Choice::parse(theme.id).unwrap();
                assert_eq!(pref.effective(true), Choice::Named(i));
                let palette = Palette::new(theme, rgb);
                let colors = palette.0.map(|color| value(color).unwrap());
                assert!(signatures.insert(colors));
                for bg in &colors[..2] {
                    for fg in &colors[2..] {
                        assert!(contrast(*bg, *fg) >= 4.5, "{} {bg:x} {fg:x}", theme.id);
                    }
                }
                let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
                let mut app = App::new(crate::demo::sample().unwrap(), None, None);
                app.view = View::Board;
                app.sel = 2;
                // The board: the card of the selected step has a heavy border.
                terminal
                    .draw(|f| {
                        dashboard(f, &app);
                        palette.apply(f);
                    })
                    .unwrap();
                let board = &terminal.backend().buffer().content;
                let heavy = |cell: &&ratatui::buffer::Cell| cell.symbol() == "┏";
                assert!(board.iter().filter(heavy).all(|c| c.fg == palette.0[4]));
                assert_eq!(board.iter().filter(heavy).count(), 1);
                assert!(board.iter().all(|cell| palette.0[2..].contains(&cell.fg)));
                // The architecture and the order: the selected box has a
                // double border, and the order has the marks of the states.
                for view in [View::Map, View::Order] {
                    app.view = view;
                    terminal
                        .draw(|f| {
                            dashboard(f, &app);
                            palette.apply(f);
                        })
                        .unwrap();
                    let all = &terminal.backend().buffer().content;
                    // A wide mark covers the next cell, which is never sent.
                    let cells: Vec<_> = (0..all.len())
                        .filter(|&i| i == 0 || all[i - 1].symbol().width() < 2)
                        .map(|i| &all[i])
                        .collect();
                    assert_eq!(cells.len() < all.len(), view == View::Order);
                    assert!(
                        cells
                            .iter()
                            .any(|cell| cell.symbol() == "╔" && cell.fg == palette.0[8])
                    );
                    assert!(
                        cells
                            .iter()
                            .all(|cell| cell.bg == palette.0[0] || cell.bg == palette.0[1])
                    );
                    assert!(cells.iter().all(|cell| palette.0[2..].contains(&cell.fg)));
                }
            }
            assert_eq!(signatures.len(), 10);
        }
    }

    #[test]
    fn automatic_selection_and_saved_preference() -> Result<()> {
        assert!(rgb_terminal("iTerm.app", "24bit", "xterm"));
        assert!(rgb_terminal("", "", "xterm-direct"));
        assert!(!rgb_terminal(
            "Apple_Terminal",
            "truecolor",
            "xterm-256color"
        ));
        assert_eq!(Choice::Auto.effective(true), Choice::Mono);
        assert_eq!(Choice::Auto.effective(false), Choice::Named(0));
        assert_eq!(Choice::Mono.effective(false), Choice::Mono);
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("theme");
        assert_eq!(Choice::load(&path)?, Choice::Auto);
        for pref in [Choice::Mono, Choice::Named(9), Choice::Auto] {
            pref.save(tmp.path())?;
            assert_eq!(Choice::load(&path)?, pref);
        }
        fs::write(&path, "broken")?;
        assert!(Choice::load(&path).is_err());
        assert!(Choice::load(tmp.path()).is_err());
        assert!(Choice::Named(0).save(&path).is_err());
        Ok(())
    }

    #[test]
    fn picker_survives_small_resizes() -> Result<()> {
        let mut term = Terminal::new(TestBackend::new(20, 10))?;
        term.draw(|f| picker(f, Choice::Mono, &[[Color::Reset; 5]; 10]))?;
        assert_eq!(term.backend().buffer()[(0, 0)].symbol(), "R");
        Ok(())
    }
}
