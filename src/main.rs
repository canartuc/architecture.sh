mod demo;
mod engine;
mod git;
mod model;
mod process;
mod provider;
mod state;
mod store;
#[cfg(test)]
mod tests;
mod transport;
mod ui;
use anyhow::{Context, Result, bail, ensure};
use crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind},
    execute, terminal,
};
use model::*;
use state::*;
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::Path,
};
use store::*;
const HELP: &str = r#"archsh · architecture.sh
  archsh                           Project home
  archsh demo [--question]         Offline walkthrough
  archsh --theme NAME [command]    Theme this dashboard
  archsh --font NAME [command]     Font for this dashboard
  archsh theme [list|NAME|reset]   Show, list or save a theme
  archsh font [list|NAME|reset]    Show, list or save a bundled font
  archsh font export DIR [NAME]    Copy regular and bold files offline
  archsh font install [NAME]       Install for this user, for other terminals
  archsh gallery [DIR]             Open previews or export an offline copy
  Ctrl+P or :                      Search dashboard commands
  archsh doctor                    Local version and login checks
  archsh models claude|codex       Ask the CLI for supported settings
  archsh new [feature]             Interactive architect and context selection
  archsh preview FEATURE           Preview the snapshot sent for planning
  archsh plan CLI FEATURE          Request a live plan with provider defaults
  archsh import CLI FILE FEATURE   Import proposal JSON for review
  archsh example | schema          Print the sample proposal or schema
  archsh list                      Project history
  archsh resume ID                 Reopen the dashboard
  archsh inspect ID [REV]          Revision and evidence as JSON
  archsh review ID                 Print the plan and mandatory approval summary
  archsh revise ID FILE            New revision from edited Plan JSON
  archsh export ID                 Write editable Plan JSON to stdout
  archsh approve ID                Confirm using a local terminal, then run
  archsh decline|pause|cancel ID   Change state without launching work
  archsh continue ID               Continue a paused or waiting approved run
  archsh recover ID                Mark lost active attempts unknown
  archsh messages ID               List conversations
  archsh reply ID NUMBER ANSWER    Reply to an open blocking question
  archsh hold|release ID NUMBER    Hold or release queued delivery
  archsh diff ID [JOB]             Print the isolated patch (never merged)
  archsh template | --license | --version | --help
"#;
pub fn cli(s: &str) -> Result<Cli> {
    match s {
        "codex" => Ok(Cli::Codex),
        "claude" => Ok(Cli::Claude),
        _ => bail!("Choose claude or codex"),
    }
}
fn main() {
    if let Err(e) = entry(std::env::args().skip(1).collect()) {
        // The terminal may already be gone, for example after a hangup.
        let _ = writeln!(io::stderr(), "archsh · {}", clean(&format!("{e:#}")));
        std::process::exit(1)
    }
}
/// Write to stdout. A reader such as `head` or a pager may leave early, which
/// ends the command quietly instead of with a panic.
pub fn emit(text: impl std::fmt::Display) -> Result<()> {
    let mut out = io::stdout().lock();
    match write!(out, "{text}").and_then(|()| out.flush()) {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        result => Ok(result?),
    }
}
pub fn say(text: impl std::fmt::Display) -> Result<()> {
    emit(format_args!("{text}\n"))
}
fn pretty<T: serde::Serialize>(v: &T) -> Result<()> {
    say(format_args!("{}", serde_json::to_string_pretty(v)?))?;
    Ok(())
}
pub fn planning(
    root: &Path,
    feature: &str,
    architect: Settings,
    input: serde_json::Value,
) -> Result<Plan> {
    let turn = provider::turn::<Proposal>(&architect, input.clone(), None, None)?;
    architect.check_report(&turn.actual)?;
    let mut p = engine::new_plan(root, feature, architect, turn.value)?;
    ensure!(input["commit"] == p.base, "HEAD changed while planning");
    p.planned_with = Some(PlanningRecord {
        requested: p.architect.clone(),
        reported: turn.actual,
        tokens: turn.tokens,
        session: turn.session,
        base: p.base.clone(),
    });
    engine::refresh(&mut p)?;
    Ok(p)
}
fn entry(args: Vec<String>) -> Result<()> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (args, appearance) = ui::Appearance::parse(&args)?;
    match args {
        ["theme", rest @ ..] => ui::theme::command(rest)?,
        ["font", rest @ ..] => ui::font::command(rest)?,
        ["gallery", rest @ ..] => ui::font::gallery(rest)?,
        ["--help" | "help" | "-h"] => emit(format_args!("{HELP}"))?,
        ["--version" | "-V"] => say(format_args!("archsh {}", env!("CARGO_PKG_VERSION")))?,
        ["--license"] => emit(format_args!("{LICENSE}"))?,
        ["template"] => emit(format_args!("{TEMPLATE}"))?,
        ["schema"] => pretty(&schemars::schema_for!(Proposal))?,
        ["example"] => emit(format_args!("{}", include_str!("../examples/brief.json")))?,
        ["bridge", path] => transport::bridge(path.as_ref())?,
        ["doctor"] => say(format_args!("{}", provider::doctor()))?,
        ["models", who] => pretty(&provider::discover(cli(who)?)?)?,
        ["demo"] | ["demo", "--question"] => ui::demo(args.len() > 1, appearance)?,
        [] | ["new"] | ["new", _] | ["resume", _] => ui::project(args, appearance)?,
        _ => {
            for signal in [libc::SIGINT, libc::SIGTERM] {
                signal_hook::flag::register(signal, process::STOP.clone())?;
            }
            // Closing the terminal must also stop the provider turn in progress.
            process::end_on_hangup()?;
            let root = git::root()?;
            let mut db = Store::open(&root)?;
            match args {
                ["list"] => pretty(&db.list()?)?,
                ["preview", feature] => pretty(&provider::planning_input(
                    feature,
                    &root,
                    &git::head(&root)?,
                )?)?,
                ["plan", who, feature] => {
                    let input = provider::planning_input(feature, &root, &git::head(&root)?)?;
                    let p = planning(&root, feature, Settings::new(cli(who)?), input)?;
                    say(format_args!("{}", engine::create(&mut db, p)?.id))?;
                }
                ["import", who, path, feature] => {
                    let mut p = engine::new_plan(
                        &root,
                        feature,
                        Settings::new(cli(who)?),
                        serde_json::from_slice(&fs::read(path)?)?,
                    )?;
                    p.original = format!("Manual import\n{}", p.original);
                    for c in [Cli::Claude, Cli::Codex] {
                        if let Ok(caps) = provider::probe(c) {
                            p.capabilities.insert(c, caps);
                        }
                    }
                    say(format_args!("{}", engine::create(&mut db, p)?.id))?;
                }
                ["inspect", id, rev] => pretty(&db.load(id, Some(rev.parse()?))?)?,
                [cmd, id, rest @ ..] => {
                    let r = db.load(id, None)?;
                    let rev = r.revision;
                    match (*cmd, rest) {
                        ("inspect", []) => pretty(&r)?,
                        ("messages", []) => pretty(&r.messages)?,
                        ("export", []) => pretty(&r.plan)?,
                        ("review", []) => say(format_args!("{}", clean(&review(&r)?)))?,
                        ("revise", [path]) => {
                            let mut p: Plan = serde_json::from_slice(&fs::read(path)?)?;
                            p.base = git::head(&root)?;
                            p.original = r.plan.original.clone();
                            p.planned_with = r.plan.planned_with.clone();
                            p.change_request = r.plan.change_request.clone();
                            p.sync();
                            engine::refresh(&mut p)?;
                            let next = engine::revise(&mut db, &r, p)?;
                            say(format_args!("Revision {}", next.revision))?;
                        }
                        ("approve", []) => {
                            ensure!(
                                io::stdin().is_terminal() && io::stdout().is_terminal(),
                                "Local terminal confirmation required"
                            );
                            ensure!(r.phase == Phase::Review, "Not awaiting review");
                            say(format_args!("{}", clean(&review(&r)?)))?;
                            let digest = r.digest();
                            confirm(&digest)?;
                            authorize(&mut db, &root, &r, &digest)?;
                            drop(db);
                            engine::drive(&root, id)?;
                        }
                        ("runner", []) => engine::drive(&root, id)?,
                        ("continue", []) => {
                            resume(&mut db, &r)?;
                            engine::drive(&root, id)?;
                        }
                        ("recover", []) => {
                            let _lock = db.lock(id)?;
                            db.change(id, rev, |s| {
                                s.recover();
                                Ok(())
                            })?;
                        }
                        ("decline" | "pause" | "cancel", []) => control(&mut db, &r, cmd)?,
                        ("diff", []) | ("diff", [_]) => {
                            let repo = git::Repo::path(&db.dir, &r);
                            let diff = repo.diff(&r, rest.first().copied())?;
                            if io::stdout().is_terminal() {
                                say(printable(&diff))?;
                            } else {
                                emit(format_args!("{diff}"))?;
                            }
                        }
                        ("reply", [mid, text]) => answer(&mut db, &r, mid.parse()?, text)?,
                        ("hold" | "release", [mid]) => {
                            hold(&mut db, &r, mid.parse()?, *cmd == "hold")?
                        }
                        _ => bail!("Unknown command. See archsh --help"),
                    }
                }
                _ => bail!("See archsh --help"),
            }
        }
    }
    Ok(())
}
pub fn review(r: &Run) -> Result<String> {
    Ok(format!(
        "Mandatory review · r{}\n{}\nDigest {}\n\nOriginal plan\n{}\n\nPlan preview\n{}",
        r.revision,
        r.plan.summary(),
        r.digest(),
        r.plan.original,
        r.plan.render()?
    ))
}
pub fn authorize(db: &mut Store, root: &Path, r: &Run, digest: &str) -> Result<()> {
    let mut candidate = r.clone();
    candidate.approve(digest)?;
    engine::preflight(&candidate, root)?;
    db.change(&r.id, r.revision, |s| s.approve(digest))
}
pub fn control(db: &mut Store, r: &Run, cmd: &str) -> Result<()> {
    db.change(&r.id, r.revision, |s| {
        s.phase = match (cmd, s.phase) {
            ("decline", Phase::Review) => Phase::Declined,
            ("pause", Phase::Running) => Phase::Paused,
            ("cancel", Phase::Running | Phase::Paused | Phase::Blocked) => Phase::Cancelled,
            _ => bail!("Invalid state transition"),
        };
        s.event(&format!("Human: {cmd}"));
        Ok(())
    })
}
pub fn resume(db: &mut Store, r: &Run) -> Result<()> {
    db.change(&r.id, r.revision, |s| {
        ensure!(
            matches!(s.phase, Phase::Running | Phase::Paused) && s.approval == s.digest(),
            "Replan and approve before running"
        );
        s.phase = Phase::Running;
        s.event("Explicit continuation");
        Ok(())
    })
}
pub fn answer(db: &mut Store, r: &Run, mid: u64, body: &str) -> Result<()> {
    db.change(&r.id, r.revision, |s| {
        let who = s.question(mid).context("No open question")?.from.clone();
        s.ack(HUMAN, &[mid]);
        s.human(&who, body.into(), mid)
    })
}
pub fn hold(db: &mut Store, r: &Run, mid: u64, value: bool) -> Result<()> {
    db.change(&r.id, r.revision, |s| {
        let m = s
            .messages
            .iter_mut()
            .find(|m| m.id == mid && !m.delivered)
            .context("Not queued")?;
        m.held = value;
        s.event(&format!("Hold #{mid}: {value}"));
        Ok(())
    })
}
fn confirm(digest: &str) -> Result<()> {
    let code = &digest[..8];
    say(format_args!(
        "Type {code} then Enter to approve and start. Esc cancels."
    ))?;
    terminal::enable_raw_mode()?;
    let result = (|| -> Result<()> {
        execute!(io::stdout(), EnableBracketedPaste)?;
        let mut typed = String::new();
        loop {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => match k.code {
                    KeyCode::Enter => {
                        ensure!(typed == code, "Approval mismatch");
                        return Ok(());
                    }
                    KeyCode::Char(c)
                        if c.is_ascii_hexdigit() && k.modifiers.is_empty() && typed.len() < 8 =>
                    {
                        typed.push(c)
                    }
                    KeyCode::Backspace => {
                        typed.pop();
                    }
                    _ => bail!("Confirmation cancelled"),
                },
                Event::Paste(_) => bail!("Pasted confirmation rejected"),
                _ => {}
            }
        }
    })();
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    terminal::disable_raw_mode()?;
    result
}
