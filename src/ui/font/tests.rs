use super::*;
use ratatui::backend::TestBackend;
use std::{collections::BTreeSet, os::unix::fs::symlink, sync::Mutex};

#[test]
fn offline_fonts_are_unique_and_match_the_source_manifest() -> Result<()> {
    use sha2::{Digest, Sha256};
    let manifest: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../assets/fonts/manifest.json"))?;
    let mut names = BTreeSet::new();
    assert_eq!(manifest.len(), FAMILIES.len());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("font");
    let default = Font::load(&path)?;
    assert_eq!(default.id(), "jetbrains-mono-nerd");
    assert_eq!(default.label(), "JetBrains Mono Nerd Font");
    for (i, f) in FAMILIES.iter().enumerate() {
        for name in [f.id, f.family, f.label] {
            assert_eq!(Font::parse(name)?, Font(i));
        }
        save_preference(dir.path(), "font", f.id)?;
        assert_eq!(Font::load(&path)?, Font(i));
        assert_ne!(f.postscript[0], f.postscript[1]);
        for (file, data) in f.files {
            assert!(names.insert(file));
            assert_eq!(&data[0..4], b"\x00\x01\x00\x00");
            assert_eq!(
                format!("{:x}", Sha256::digest(data)),
                manifest[i]["fonts"][file]
            );
        }
    }
    assert_eq!(Font::parse("terminal")?, TERMINAL);
    assert!(TERMINAL.bundled().is_err());
    assert!(Font::load(dir.path()).is_err());
    fs::write(&path, "../../invalid")?;
    assert!(Font::load(&path).is_err());
    Ok(())
}

#[test]
fn offline_export_is_repeatable_and_preserves_user_files() -> Result<()> {
    let home = tempfile::tempdir()?;
    assert_eq!(
        font_dir(home.path(), true),
        home.path().join("Library/Fonts")
    );
    assert_eq!(
        font_dir(home.path(), false),
        home.path().join(".local/share/fonts")
    );
    let path = home.path().join("fonts");
    assert_eq!(browser_opener(true), "open");
    assert_eq!(browser_opener(false), "xdg-open");
    assert!(device(Stdio::null()).is_err());
    assert!(write_assets(&path, &[("missing/file", b"data")]).is_err());
    let family = Font::default().bundled()?;
    family.write_files(&path)?;
    family.write_files(&path)?;
    let [(regular, data), (bold, _)] = family.files;
    assert_eq!(fs::read(path.join(regular))?, data);
    fs::remove_file(path.join(regular))?;
    fs::write(path.join(bold), "leave this alone")?;
    assert!(family.write_files(&path).is_err());
    assert!(!path.join(regular).exists());
    assert_eq!(fs::read(path.join(bold))?, b"leave this alone");
    fs::remove_file(path.join(bold))?;
    symlink(home.path().join("missing"), path.join(bold))?;
    assert!(family.write_files(&path).is_err());
    assert!(!home.path().join("missing").exists());
    assert!(path.join(bold).is_symlink());
    // Two publishers writing the same bytes must converge without
    // replacing the first file. A later differing write must fail.
    write_assets(&path, &[("same", b"value"), ("same", b"value")])?;
    assert!(write_assets(&path, &[("race", b"old"), ("race", b"different")]).is_err());
    assert_eq!(fs::read(path.join("race"))?, b"old");
    Ok(())
}

#[test]
fn palette_font_overrides_do_not_consume_positional_arguments() -> Result<()> {
    let (args, opts) = Appearance::parse(&[
        "--font",
        "fira-code",
        "demo",
        "--question",
        "--theme",
        "nord",
    ])?;
    assert_eq!(args, ["demo", "--question"]);
    assert_eq!(opts.font, Some(Font(4)));
    assert_eq!(opts.theme, Some(Choice::parse("nord")?));
    let input = ["reply", "id", "5", "--font"];
    assert_eq!(Appearance::parse(&input)?.0, input);
    assert!(Appearance::parse(&["--font", "terminal", "new", "--font", "fira-code"]).is_err());
    assert!(Appearance::parse(&["--theme", "nord", "--theme", "nord"]).is_err());
    assert!(Appearance::parse(&["demo", "--font", "bogus"]).is_err());
    Ok(())
}

#[test]
fn tab_previews_restore_original_and_unload_after_last_instance() -> Result<()> {
    static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    fn fake(args: &[&str]) -> Result<String> {
        CALLS
            .lock()
            .unwrap()
            .push(args[..args.len().min(4)].join("|"));
        match args {
            ["apply", "/dev/ttys004", expected, _, regular, _, bold] => {
                ensure!(Path::new(regular).exists() && Path::new(bold).exists());
                Ok(if expected.is_empty() {
                    "Original"
                } else {
                    expected
                }
                .to_string())
            }
            ["restore", "/dev/ttys004", _, "Original"] | ["unload", ..] => Ok(String::new()),
            _ => bail!("Rejected tab"),
        }
    }
    let root = tempfile::tempdir()?;
    let path = root.path().join("cache");
    let mut tab = Tab::open("/dev/ttys004".into(), path.clone(), fake)?;
    {
        let mut denied = Tab::open("other".into(), path.clone(), fake)?;
        assert!(denied.apply(Font::default()).is_err());
        assert!(denied.original.is_none());
    }
    let mut fonts = Fonts {
        selected: Font::default(),
        tab: None,
        supported: true,
        active: false,
        startup: None,
    };
    assert_eq!(fonts.label(), "JetBrains Mono Nerd Font");
    tab.apply(Font(0))?;
    tab.apply(Font(0))?;
    tab.apply(Font(1))?;
    assert_eq!(tab.original.as_deref(), Some("Original"));
    tab.apply(TERMINAL)?;
    assert!(tab.original.is_none());
    fonts.startup = Some(std::thread::spawn(move || (Some(tab), false)));
    fonts.preview(Font(4));
    assert!(fonts.active);
    drop(fonts);
    let calls = CALLS.lock().unwrap();
    assert_eq!(calls.len(), 7);
    assert_eq!(
        calls[2],
        "apply|/dev/ttys004|JetBrainsMonoNF-Regular|FiraCodeNF-Reg"
    );
    assert_eq!(calls[3], "restore|/dev/ttys004|FiraCodeNF-Reg|Original");
    assert_eq!(calls[5], "restore|/dev/ttys004|FiraCode-Regular|Original");
    assert!(calls[6].starts_with("unload|"));
    assert!(!local_apple("Apple_Terminal", true));
    assert!(!local_apple("iTerm.app", false));
    assert_eq!(
        local_apple("Apple_Terminal", false),
        cfg!(target_os = "macos")
    );
    Ok(())
}

#[test]
fn quitting_during_activation_still_restores_the_original_font() -> Result<()> {
    static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    fn observe(args: &[&str]) -> Result<String> {
        EVENTS.lock().unwrap().push(args[0].to_owned());
        Ok("Original".into())
    }
    let tmp = tempfile::tempdir()?;
    let mut tab = Tab::open("test".into(), tmp.path().into(), observe)?;
    let startup = std::thread::spawn(move || {
        tab.apply(Font(0)).unwrap();
        (Some(tab), true)
    });
    let fonts = Fonts {
        selected: Font::default(),
        tab: None,
        supported: true,
        active: false,
        startup: Some(startup),
    };
    drop(fonts);
    assert_eq!(*EVENTS.lock().unwrap(), ["apply", "restore", "unload"]);
    Ok(())
}

#[test]
fn font_picker_describes_the_actual_terminal_capabilities() -> Result<()> {
    for (w, h) in [(12, 5), (42, 18), (120, 36)] {
        let mut term = Terminal::new(TestBackend::new(w, h))?;
        for (choice, active, mode, text) in [
            (Font(0), true, Mode::Choose, "Live in this tab"),
            (Font(2), false, Mode::Choose, "Profile font"),
            (Font(4), false, Mode::Confirm, "Enter install"),
            (Font(5), false, Mode::Installed, "Select Cascadia Code"),
            (TERMINAL, false, Mode::Choose, "Keep your terminal"),
        ] {
            term.draw(|f| picker(f, choice, active, mode))?;
            let screen = term
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|c| c.symbol())
                .collect::<String>();
            assert!(
                screen.contains(if w < 42 { "Resize" } else { text }),
                "{screen}"
            );
        }
    }
    Ok(())
}
