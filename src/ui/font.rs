//! Fonts are assets of the product. Only Apple Terminal supports our tab-scoped
//! integration. Other emulators own their typeface and can use the offline files.
use super::*;
use fs2::FileExt;
use std::env;

struct Family {
    id: &'static str,
    label: &'static str,
    family: &'static str,
    postscript: [&'static str; 2],
    files: [(&'static str, &'static [u8]); 2],
}

macro_rules! family {
    ($id:literal, $label:literal, $family:literal, $regular:literal, $bold:literal, $file:literal) => {
        Family {
            id: $id,
            label: $label,
            family: $family,
            postscript: [$regular, $bold],
            files: [
                (
                    concat!($file, "-Regular.ttf"),
                    include_bytes!(concat!("../../assets/fonts/", $file, "-Regular.ttf")),
                ),
                (
                    concat!($file, "-Bold.ttf"),
                    include_bytes!(concat!("../../assets/fonts/", $file, "-Bold.ttf")),
                ),
            ],
        }
    };
}

// File names and PostScript names are intentionally distinct. Keep the original
// font data intact. The same files are used by the offline HTML gallery.
#[rustfmt::skip]
const FAMILIES: &[Family] = &[
    family!("jetbrains-mono-nerd", "JetBrains Mono Nerd Font", "JetBrainsMono Nerd Font", "JetBrainsMonoNF-Regular", "JetBrainsMonoNF-Bold", "JetBrainsMonoNerdFont"),
    family!("fira-code-nerd", "Fira Code Nerd Font", "FiraCode Nerd Font", "FiraCodeNF-Reg", "FiraCodeNF-Bold", "FiraCodeNerdFont"),
    family!("caskaydia-cove-nerd", "CaskaydiaCove Nerd Font", "CaskaydiaCove Nerd Font", "CaskaydiaCoveNF-Regular", "CaskaydiaCoveNF-Bold", "CaskaydiaCoveNerdFont"),
    family!("jetbrains-mono", "JetBrains Mono", "JetBrains Mono", "JetBrainsMono-Regular", "JetBrainsMono-Bold", "JetBrainsMono"),
    family!("fira-code", "Fira Code", "Fira Code", "FiraCode-Regular", "FiraCode-Bold", "FiraCode"),
    family!("cascadia-code", "Cascadia Code", "Cascadia Code", "CascadiaCode-Regular", "CascadiaCode-Bold", "CascadiaCode"),
    family!("ibm-plex-mono", "IBM Plex Mono", "IBM Plex Mono", "IBMPlexMono", "IBMPlexMono-Bold", "IBMPlexMono"),
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Font(usize);
const TERMINAL: Font = Font(FAMILIES.len());

impl Font {
    pub(super) fn choices() -> impl Iterator<Item = (Self, &'static str)> {
        (0..=FAMILIES.len()).map(|i| (Self(i), Self(i).label()))
    }

    pub(crate) fn parse(name: &str) -> Result<Self> {
        if name == "terminal" {
            return Ok(TERMINAL);
        }
        FAMILIES
            .iter()
            .position(|f| {
                f.id == name
                    || f.label.eq_ignore_ascii_case(name)
                    || f.family.eq_ignore_ascii_case(name)
            })
            .map(Self)
            .context("Unknown font. See archsh font list or run archsh font reset")
    }
    pub(super) fn id(self) -> &'static str {
        FAMILIES.get(self.0).map_or("terminal", |f| f.id)
    }
    fn label(self) -> &'static str {
        FAMILIES
            .get(self.0)
            .map_or("Use terminal font", |f| f.label)
    }
    fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(raw) => Self::parse(raw.trim()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn current() -> Result<Self> {
        if let Ok(value) = env::var("ARCHSH_FONT") {
            return Self::parse(&value);
        }
        Self::load(&home()?.join("font"))
    }
    fn save(self) -> Result<()> {
        save_preference(&home()?, "font", self.id())
    }
    fn bundled(self) -> Result<&'static Family> {
        FAMILIES
            .get(self.0)
            .context("Choose a bundled font with archsh font list")
    }
}

fn existing(path: &Path, bytes: &[u8]) -> Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    ensure!(
        meta.is_file() && meta.len() == bytes.len() as u64 && fs::read(path)? == bytes,
        "Refusing to overwrite {}",
        path.display()
    );
    Ok(true)
}

impl Family {
    fn install(&self) -> Result<String> {
        let dir = user_fonts()?;
        let [regular, bold] = self.postscript;
        if self
            .files
            .iter()
            .all(|(name, data)| existing(&dir.join(name), data).unwrap_or(false))
            || (cfg!(target_os = "macos")
                && script(&["installed", &dir.to_string_lossy(), regular, bold])
                    .as_deref()
                    .is_ok_and(|v| v == "true"))
        {
            return Ok(format!("{} is already available", self.family));
        }
        self.write_files(&dir)?;
        Ok(format!("Installed {} in {}", self.family, dir.display()))
    }

    fn write_files(&self, dir: &Path) -> Result<()> {
        write_assets(dir, &self.files)
    }
}

fn write_assets(dir: &Path, files: &[(&str, &[u8])]) -> Result<()> {
    fs::create_dir_all(dir)?;
    // Check the whole set before publishing any file. persist_noclobber
    // also protects a user who installs another version during the write.
    let mut pending = Vec::new();
    for &(name, bytes) in files {
        let path = dir.join(name);
        if !existing(&path, bytes)? {
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            file.write_all(bytes)?;
            pending.push((file, path, bytes));
        }
    }
    for (file, path, bytes) in pending {
        if let Err(e) = file.persist_noclobber(&path) {
            ensure!(
                existing(&path, bytes)?,
                "Failed to write {} · {}",
                path.display(),
                e.error
            );
        }
    }
    Ok(())
}

fn font_dir(home: &Path, mac: bool) -> PathBuf {
    home.join(if mac {
        "Library/Fonts"
    } else {
        ".local/share/fonts"
    })
}

fn user_fonts() -> Result<PathBuf> {
    let dir = PathBuf::from(env::var_os("HOME").context("HOME is unset")?);
    Ok(font_dir(&dir, cfg!(target_os = "macos")))
}

const NOTICES: (&str, &[u8]) = (
    "FONT-LICENSES.txt",
    concat!(
        include_str!("../../docs/font-licenses/JetBrainsMono.txt"),
        "\n",
        include_str!("../../docs/font-licenses/FiraCode.txt"),
        "\n",
        include_str!("../../docs/font-licenses/CascadiaCode.txt"),
        "\n",
        include_str!("../../docs/font-licenses/IBMPlexMono.txt"),
        "\n",
        include_str!("../../docs/font-licenses/NerdFonts.txt"),
        "\n",
        include_str!("../../docs/font-licenses/NerdFontIcons.txt"),
    )
    .as_bytes(),
);

fn browser_opener(mac: bool) -> &'static str {
    if mac { "open" } else { "xdg-open" }
}

pub(crate) fn gallery(args: &[&str]) -> Result<()> {
    let dir = match args {
        [dir] => PathBuf::from(dir),
        [] => {
            ensure!(
                !remote(),
                "Export a local copy with archsh gallery DIR over SSH"
            );
            home()?.join("gallery").join(env!("CARGO_PKG_VERSION"))
        }
        _ => bail!("Use archsh gallery [DIR]"),
    };
    let html = include_str!("../../docs/terminal/themes.html").replace("../../assets/fonts/", "./");
    let mut files = vec![
        ("index.html", html.as_bytes()),
        ("LICENSE", LICENSE.as_bytes()),
        NOTICES,
        theme::NOTICES,
    ];
    for family in FAMILIES {
        files.extend(family.files);
    }
    write_assets(&dir, &files)?;
    let index = dir.join("index.html").canonicalize()?;
    if args.is_empty() {
        let launched = Command::new(browser_opener(cfg!(target_os = "macos")))
            .arg(&index)
            .output();
        ensure!(
            launched.is_ok_and(|v| v.status.success()),
            "Open {} in a browser",
            index.display()
        );
    } else {
        crate::say(format_args!("{}", index.display()))?;
    }
    Ok(())
}

fn selected(args: &[&str]) -> Result<&'static Family> {
    match args {
        [] => Font::current()?,
        [name] => Font::parse(name)?,
        _ => bail!("Choose one font. See archsh font list"),
    }
    .bundled()
}

pub(crate) fn command(args: &[&str]) -> Result<()> {
    match args {
        [] => {
            let font = Font::current()?;
            crate::say(format_args!(
                "Font preference {} · {}",
                font.id(),
                font.label()
            ))?;
            if let Ok(family) = font.bundled() {
                crate::say(format_args!(
                    "Apple Terminal loads the bundled font for this tab."
                ))?;
                crate::say(format_args!(
                    "Other terminals · archsh font install {} · select \"{}\" in your profile.",
                    family.id, family.family
                ))?;
            }
        }
        ["list"] => {
            for family in FAMILIES {
                let default = family.id == Font::default().id();
                let mark = if default { " · default" } else { "" };
                crate::say(format_args!("{:22}{}{mark}", family.id, family.label))?;
            }
            crate::say(format_args!("{:22}{}", TERMINAL.id(), TERMINAL.label()))?;
        }
        ["export", dir, rest @ ..] => {
            let family = selected(rest)?;
            let [regular, bold] = family.files;
            write_assets(Path::new(dir), &[regular, bold, NOTICES])?;
            crate::say(format_args!(
                "Exported {} · regular and bold to {dir}",
                family.family
            ))?;
        }
        ["install", rest @ ..] => {
            let family = selected(rest)?;
            crate::say(format_args!("{}", family.install()?))?;
            crate::say(format_args!(
                "Select \"{}\" in your terminal profile.",
                family.family
            ))?;
        }
        ["export"] => bail!("Use archsh font export DIR [NAME]"),
        [name] | ["set", name] => {
            let font = if *name == "reset" {
                Font::default()
            } else {
                Font::parse(name)?
            };
            font.save()?;
            crate::say(format_args!("Saved font {} · {}", font.id(), font.label()))?;
        }
        _ => bail!("Use archsh font [list|NAME|reset|install [NAME]|export DIR [NAME]]"),
    }
    Ok(())
}

fn script(args: &[&str]) -> Result<String> {
    let out = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", include_str!("terminal.js")])
        .args(args)
        .output()?;
    ensure!(out.status.success(), "Terminal font controls unavailable");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn local_apple(program: &str, remote: bool) -> bool {
    cfg!(target_os = "macos") && program == "Apple_Terminal" && !remote
}

fn remote() -> bool {
    ["SSH_TTY", "SSH_CONNECTION", "SSH_CLIENT"]
        .iter()
        .any(|v| env::var_os(v).is_some())
}

fn device(input: Stdio) -> Result<String> {
    let out = Command::new("/usr/bin/tty").stdin(input).output()?;
    let value = String::from_utf8(out.stdout)?;
    let value = value.trim();
    ensure!(
        out.status.success() && value.starts_with("/dev/tty"),
        "No local terminal device"
    );
    Ok(value.into())
}

type Script = fn(&[&str]) -> Result<String>;

struct Tab {
    device: String,
    original: Option<String>,
    last: String,
    cache: PathBuf,
    lock: fs::File,
    run: Script,
}

impl Tab {
    fn open(device: String, cache: PathBuf, run: Script) -> Result<Self> {
        fs::create_dir_all(&cache)?;
        let lock = fs::File::open(&cache)?;
        FileExt::lock_shared(&lock)?;
        Ok(Self {
            device,
            original: None,
            last: String::new(),
            cache,
            lock,
            run,
        })
    }
    fn apply(&mut self, font: Font) -> Result<()> {
        if font == TERMINAL {
            return self.restore();
        }
        let family = font.bundled()?;
        let [regular, bold] = family.postscript;
        if self.last == regular {
            return Ok(());
        }
        family.write_files(&self.cache)?;
        let [r, b] = family.files.map(|(name, _)| self.cache.join(name));
        let before = (self.run)(&[
            "apply",
            &self.device,
            &self.last,
            regular,
            &r.to_string_lossy(),
            bold,
            &b.to_string_lossy(),
        ])?;
        self.original.get_or_insert(before);
        self.last = regular.to_owned();
        Ok(())
    }
    fn restore(&mut self) -> Result<()> {
        if let Some(original) = &self.original {
            (self.run)(&["restore", &self.device, &self.last, original])?;
            self.original = None;
            self.last.clear();
        }
        Ok(())
    }
}

impl Drop for Tab {
    fn drop(&mut self) {
        let _ = self.restore();
        // Keep shared fonts active until every architecture.sh tab has finished.
        if FileExt::try_lock_exclusive(&self.lock).is_ok() {
            let paths = FAMILIES
                .iter()
                .flat_map(|f| f.files)
                .map(|(name, _)| self.cache.join(name))
                .filter(|p| p.is_file())
                .collect::<Vec<_>>();
            let mut args = vec!["unload"];
            args.extend(paths.iter().filter_map(|p| p.to_str()));
            let _ = (self.run)(&args);
        }
    }
}

pub(super) struct Fonts {
    selected: Font,
    tab: Option<Tab>,
    supported: bool,
    active: bool,
    startup: Option<std::thread::JoinHandle<(Option<Tab>, bool)>>,
}

impl Fonts {
    pub(super) fn new(pref: Option<Font>) -> Result<Self> {
        let selected = match pref {
            Some(font) => font,
            None => Font::current()?,
        };
        let remote = remote() || ["TMUX", "STY"].iter().any(|v| env::var_os(v).is_some());
        let supported = local_apple(&env::var("TERM_PROGRAM").unwrap_or_default(), remote);
        // Drawing and input need not wait for the OS font service or the
        // Automation permission prompt. Only a second change or exit joins it.
        let startup = if supported && selected != TERMINAL {
            std::thread::Builder::new()
                .name("terminal-font".into())
                .spawn(move || {
                    let mut tab = None;
                    let active = Self::apply(&mut tab, selected);
                    (tab, active)
                })
                .ok()
        } else {
            None
        };
        Ok(Self {
            selected,
            tab: None,
            supported,
            active: false,
            startup,
        })
    }
    pub(super) fn label(&self) -> &'static str {
        self.selected.label()
    }
    fn finish_startup(&mut self) {
        if let Some(task) = self.startup.take() {
            (self.tab, self.active) = task.join().unwrap_or_default();
        }
    }
    fn apply(tab: &mut Option<Tab>, candidate: Font) -> bool {
        if tab.is_none() && candidate != TERMINAL {
            *tab = Tab::connect().ok();
        }
        tab.as_mut().is_some_and(|tab| tab.apply(candidate).is_ok())
    }
    fn preview(&mut self, candidate: Font) {
        self.finish_startup();
        self.active = self.supported && Self::apply(&mut self.tab, candidate);
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        self.finish_startup();
    }
}

impl Tab {
    fn connect() -> Result<Self> {
        let cache = home()?.join("fonts").join(env!("CARGO_PKG_VERSION"));
        let device = device(Stdio::inherit())?;
        Self::open(device, cache, script)
    }
}

impl Screen {
    pub(super) fn pick_font(
        &mut self,
        start: Option<Font>,
        backdrop: impl Fn(&mut Frame),
    ) -> Result<()> {
        self.fonts.finish_startup();
        let mut candidate = start.unwrap_or(self.fonts.selected);
        if start.is_some() {
            self.fonts.preview(candidate);
        }
        let mut mode = Mode::Choose;
        let result = (|| -> Result<()> {
            loop {
                let active = self.fonts.active;
                self.draw(|f| {
                    backdrop(f);
                    picker(f, candidate, active, mode);
                })?;
                let Event::Key(k) = next_event()? else {
                    continue;
                };
                if mode == Mode::Confirm {
                    if k.code == KeyCode::Enter {
                        let size = self.size()?;
                        if size.width < 42 || size.height < 18 {
                            continue;
                        }
                        candidate.bundled()?.install()?;
                        mode = Mode::Installed;
                    } else {
                        mode = Mode::Choose;
                    }
                    continue;
                }
                if exit(k) || k.code == KeyCode::Esc {
                    return Ok(());
                }
                let len = FAMILIES.len() + 1;
                mode = Mode::Choose;
                candidate = match k.code {
                    KeyCode::Char('i') if candidate != TERMINAL => {
                        mode = Mode::Confirm;
                        continue;
                    }
                    KeyCode::Enter => {
                        candidate.save()?;
                        self.fonts.selected = candidate;
                        return Ok(());
                    }
                    KeyCode::Up | KeyCode::Char('k') => Font((candidate.0 + len - 1) % len),
                    KeyCode::Down | KeyCode::Char('j') => Font((candidate.0 + 1) % len),
                    KeyCode::Char('0') => TERMINAL,
                    KeyCode::Char(c @ '1'..='7') => Font(c as usize - '1' as usize),
                    _ => continue,
                };
                self.fonts.preview(candidate);
            }
        })();
        if self.fonts.selected != candidate {
            self.fonts.preview(self.fonts.selected);
        }
        self.clear()?;
        result
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Choose,
    Confirm,
    Installed,
}

fn picker(f: &mut Frame, candidate: Font, active: bool, mode: Mode) {
    let a = f.area();
    if a.width < 42 || a.height < 18 {
        put(
            f,
            0,
            0,
            a.width,
            "Resize to 42 × 18 · Esc back",
            highlight(),
        );
        return;
    }
    let w = a.width.min(60);
    let rect = Rect::new((a.width - w) / 2, (a.height - 18) / 2, w, 18);
    clear(f, rect);
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .style(surface())
            .border_style(accent()),
        rect,
    );
    let (x, y) = (rect.x + 2, rect.y + 1);
    put(f, x, y, w - 4, "Font preference", accent());
    for i in 0..=FAMILIES.len() {
        let font = Font(i);
        let n = if font == TERMINAL { 0 } else { i + 1 };
        let selected = font == candidate;
        let label = format!(
            "{} {n} {:24} {}",
            if selected { "›" } else { " " },
            font.label(),
            if i == 0 { "default" } else { "" }
        );
        put(
            f,
            x,
            y + 2 + i as u16,
            w - 4,
            &label,
            if selected { selected_row() } else { normal() },
        );
    }
    if mode == Mode::Confirm {
        put(
            f,
            x,
            y + 11,
            w - 4,
            "Install regular and bold for this user?",
            highlight(),
        );
        put(
            f,
            x,
            y + 12,
            w - 4,
            "The files will remain after exit.",
            normal(),
        );
        put(f, x, y + 15, w - 4, "Enter install    Esc back", bold());
        return;
    } else if mode == Mode::Installed {
        put(
            f,
            x,
            y + 11,
            w - 4,
            "Available in your terminal settings",
            good(),
        );
        put(
            f,
            x,
            y + 12,
            w - 4,
            &format!("Select {}", candidate.bundled().unwrap().family),
            normal(),
        );
        put(
            f,
            x,
            y + 13,
            w - 4,
            "Restart the terminal if needed.",
            dim(),
        );
    } else if candidate == TERMINAL {
        put(
            f,
            x,
            y + 11,
            w - 4,
            "Keep your terminal's current typeface.",
            normal(),
        );
    } else if active {
        put(
            f,
            x,
            y + 11,
            w - 4,
            "Live in this tab · Aa  0O  1lI  ┌───┐",
            good(),
        );
        put(
            f,
            x,
            y + 12,
            w - 4,
            "The original font returns on exit.",
            dim(),
        );
        put(f, x, y + 13, w - 4, "i install for this user", dim());
    } else {
        put(f, x, y + 11, w - 4, "i install for this user", highlight());
        put(
            f,
            x,
            y + 12,
            w - 4,
            &format!("Profile font · {}", candidate.bundled().unwrap().family),
            normal(),
        );
        put(
            f,
            x,
            y + 13,
            w - 4,
            "Your terminal controls the live font.",
            dim(),
        );
    }
    put(
        f,
        x,
        y + 15,
        w - 4,
        "↑/↓ choose    Enter save    Esc cancel",
        bold(),
    );
}

#[cfg(test)]
mod tests;
