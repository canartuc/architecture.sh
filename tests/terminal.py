"""End-to-end terminal snapshots and keyboard tests. No account or network."""

import json
import os
import re
import shlex
import signal
import sqlite3
import subprocess
import sys
import time
import uuid

from e2e import Project, exe, root

p = Project()
# The editor leaves the file alone unless a test asks for a change. "break"
# damages the JSON once and repairs it when the same text is opened again.
editor = p.bin / "edit"
editor_mode = p.base / "editor-mode"
editor.write_text(
    f'''#!/usr/bin/env python3
import json, pathlib, sys
mode = pathlib.Path({str(editor_mode)!r})
mode = mode.read_text() if mode.exists() else "keep"
file = pathlib.Path(sys.argv[1])
text = file.read_text()
if mode == "break" and not text.startswith("BROKEN"):
    file.write_text("BROKEN" + text)
elif mode != "keep" and file.suffix == ".json":
    plan = json.loads(text.removeprefix("BROKEN"))
    plan["max_messages"] += 1
    file.write_text(json.dumps(plan))
elif mode != "keep":
    file.write_text(text + "\\nEdited\\n")
'''
)
editor.chmod(0o755)
p.env["EDITOR"] = p.env["VISUAL"] = str(editor)
# Keep the servers out of the user's tmux configuration and socket directory.
# The directory name is short because a socket path holds about 100 bytes.
(p.base / "t").mkdir()
p.env["TMUX_TMPDIR"] = str(p.base / "t")
p.env["SHELL"] = "/bin/sh"


def tm(*args, check=True):
    return subprocess.run(
        ["tmux", "-f", "/dev/null", "-L", socket, *args],
        env=p.env,
        cwd=p.repo,
        check=check,
        capture_output=True,
        text=True,
    ).stdout


def launch(*args, w=120, h=36, cwd=None, program="tmux", local=False, after=""):
    global socket
    socket = "a" + uuid.uuid4().hex[:8]
    tm(
        "new-session",
        "-d",
        "-x",
        str(w),
        "-y",
        str(h),
        "-s",
        "app",
        "-c",
        str(cwd or p.repo),
        shlex.join(
            [
                "env",
                *(
                    [
                        arg
                        for key in [
                            "TMUX",
                            "STY",
                            "SSH_CLIENT",
                            "SSH_CONNECTION",
                            "SSH_TTY",
                        ]
                        for arg in ("-u", key)
                    ]
                    if local
                    else []
                ),
                f"HOME={p.base / 'terminal-user'}",
                f"PATH={p.env['PATH']}",
                f"TERM_PROGRAM={program}",
                f"COLORTERM={p.env.get('COLORTERM', '')}",
                f"NO_COLOR={p.env.get('NO_COLOR', '')}",
                str(exe),
                *args,
            ]
        )
        + after,
    )


def raw():
    return tm("capture-pane", "-pt", "app", check=False)


def capture():
    """Return the screen at rest. The mark of a running turn alternates, and
    the walking one is skipped so that two screens compare."""
    until = time.monotonic() + 3
    while "🚶" in (screen := raw()) and time.monotonic() < until:
        time.sleep(0.05)
    return screen


def colors():
    ansi = tm("capture-pane", "-ept", "app")
    return set(re.findall(r"(?:38|48);(?:5;\d+|2;\d+;\d+;\d+)", ansi))


def wait(text, timeout=12):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        screen = capture()
        if text in screen:
            return screen
        time.sleep(0.08)
    raise AssertionError((text, screen[-1800:]))


def press(*keys):
    tm("send-keys", "-t", "app", *keys)
    time.sleep(0.09)


def paste(text):
    tm("set-buffer", text)
    tm("paste-buffer", "-p", "-t", "app")


def gone(text, timeout=8):
    """Wait until text has left the screen, such as a closed overlay."""
    until = time.monotonic() + timeout
    while text in (screen := capture()):
        assert time.monotonic() < until, (text, screen[-1800:])
        time.sleep(0.08)
    return screen


def close():
    press("q")
    # Give the app time to restore the terminal and exit by itself.
    until = time.monotonic() + 2
    while capture() and time.monotonic() < until:
        time.sleep(0.05)
    if capture():
        tm("kill-session", "-t", "app", check=False)


def exited():
    until = time.monotonic() + 4
    while capture() and time.monotonic() < until:
        time.sleep(0.1)
    assert not capture(), capture()[-500:]


def app_pid():
    """The dashboard process. The shell may or may not have replaced itself."""
    pane = tm("display-message", "-p", "-t", "app", "#{pane_pid}").strip()
    found = subprocess.run(["pgrep", "-P", pane], capture_output=True, text=True)
    return int((found.stdout.split() or [pane])[0])


def approve():
    press("a")
    screen = wait("APPROVAL")
    code = re.search("Type ([0-9a-f]{8})", screen)[1]
    paste(code)
    wait("Paste rejected")
    press("Down", "Up", code, "Enter")


def cancel_previews():
    """Appearance commands must leave the underlying workflow and its draft intact."""
    prefs = [p.base / "state" / name for name in ("theme", "font")]
    original = [path.read_bytes() for path in prefs]
    for query, label in [
        ("theme nord", "› 4 Nord"),
        ("font plex", "› 7 IBM Plex Mono"),
    ]:
        press("C-p", query, "Enter")
        wait(label)
        press("Escape")
        time.sleep(0.35)
        assert label not in capture()
        assert [path.read_bytes() for path in prefs] == original


def check_palette(snapshots):
    p.env["COLORTERM"] = "truecolor"
    # A bad font cache must never prevent access to the project. This PTY
    # exercises the Apple Terminal path without sending desktop events.
    cache = p.base / "state/fonts"
    cache.parent.mkdir(exist_ok=True)
    cache.write_text("preserve")
    launch("demo", program="Apple_Terminal", local=True)
    wait("Ctrl+P commands")
    press(":", "font", "Enter")
    wait("Your terminal controls the live font")
    press("Escape")
    time.sleep(0.4)
    close()
    assert cache.read_text() == "preserve"
    cache.unlink()
    # Record the browser request without opening the real browser in CI.
    opener = p.bin / ("open" if sys.platform == "darwin" else "xdg-open")
    opener.write_text('#!/bin/sh\nprintf "%s" "$1" > "$ARCHSH_HOME/opened"\n')
    opener.chmod(0o755)
    launch("demo", "--theme", "tokyo-night", w=120, h=36, local=True)
    screen = wait("Ctrl+P commands")
    assert (
        "C themes" not in screen and "c CLI" not in screen and "C Themes" not in screen
    )
    press("C-p")
    menu = wait("Command palette")
    # The menu opens on its categories. A category shows its pages and
    # commands once it is opened.
    assert "▸ Appearance" in menu and "▸ View" in menu and "1 / 9" in menu
    assert "Change theme" not in menu and "Cycle model" not in menu
    press("Right")
    menu = wait("▸ Font · JetBrains Mono Nerd Font")
    assert "▾ Appearance" in menu and "▸ Theme · Tokyo Night" in menu
    press("Down", "Down", "Down", "Down", "Enter")
    menu = wait("Manage skills")
    assert "▾ Agent" in menu and "▸ Settings" in menu
    press("Down", "Down", "Right")
    menu = wait("Cycle reasoning effort")
    assert "▾ Settings" in menu and "Switch CLI" in menu
    (snapshots / "commands-120.txt").write_text(menu)
    press("Left", "Left")
    gone("Cycle reasoning effort")
    press("Left", "Home", "Left")
    assert "Manage skills" not in wait("1 / 9")
    tm("resize-window", "-x", "95", "-y", "32")
    wait("Command palette")
    tm("resize-window", "-x", "120", "-y", "36")
    wait("Command palette")
    press("gallery")
    wait("› gallery▏")
    press("Enter")
    marker = p.base / "state/opened"
    until = time.monotonic() + 8
    while not marker.is_file() and time.monotonic() < until:
        time.sleep(0.08)
    assert marker.is_file() and marker.read_text().endswith("/index.html"), capture()
    opener.write_text("#!/bin/sh\nexit 1\n")
    press(":", "gallery", "Enter")
    wait("Open /")
    assert "Command palette" in capture()
    press("C-p", ":", "cascadia-code", "Enter")
    wait("› 6 Cascadia Code")
    press("Escape")
    time.sleep(0.4)
    press(":", "rose-pine", "Enter")
    wait("› 9 Rosé Pine Dawn")
    press("Escape")
    time.sleep(0.4)
    assert (
        not (p.base / "state/font").exists() and not (p.base / "state/theme").exists()
    )
    press("M", "C-p", "filter")
    wait("Filter messages")
    press("C-p", "g", "C-p")
    press("End", "Home", "Up", "Down", "zzzzzz", "Enter")
    wait("No matches")
    press("C-u")
    paste("FoNt")
    wait("FoNt▏")
    press("Enter")
    font = wait("Font preference")
    assert "› 1 JetBrains Mono Nerd Font" in font
    assert "i install for this user" in font and "controls the live font" in font
    (snapshots / "fonts-120.txt").write_text(font)
    tm("resize-window", "-x", "35", "-y", "15")
    wait("Resize to 42")
    tm("resize-window", "-x", "120", "-y", "36")
    wait("Font preference")
    press("0", "F6")
    wait("Keep your terminal")
    press("Down", "Up", "j", "k", "1", "i")
    wait("Enter install")
    tm("resize-window", "-x", "40", "-y", "16")
    wait("Resize to 42")
    press("Enter")
    tm("resize-window", "-x", "120", "-y", "36")
    wait("Enter install")
    press("Escape")
    wait("i install for this user")
    fonts = (
        p.base
        / "terminal-user"
        / ("Library/Fonts" if sys.platform == "darwin" else ".local/share/fonts")
    )
    assert not fonts.exists()
    press("i", "Enter")
    wait("Available in your terminal settings")
    assert (fonts / "JetBrainsMonoNerdFont-Regular.ttf").is_file()
    assert (fonts / "JetBrainsMonoNerdFont-Bold.ttf").is_file()
    press("2", "Escape")
    gone("Font preference")
    time.sleep(0.4)
    assert not (p.base / "state/font").exists()
    press(":", "fonts", "Enter")
    wait("Font preference")
    press("7", "Enter")
    gone("Font preference")
    assert (p.base / "state/font").read_text().strip() == "ibm-plex-mono"
    press("C-p", "themes", "Enter")
    wait("Theme preview")
    press("4", "Enter")
    gone("Theme preview")
    press("C-p")
    wait("Command palette")
    press("Enter")
    assert "▸ Font · IBM Plex Mono" in wait("▸ Theme · Nord")
    press("C-p", ":", "manage skills", "Enter")
    wait("Part skills")
    press(":", "add custom", "Enter")
    press("Approve: lint only")
    wait("Approve: lint only▏")
    press("Escape")
    time.sleep(0.4)
    press(":", "reset demo", "Enter")
    wait("Enter again to confirm")
    press("Enter")
    wait("Ctrl+P commands")
    press("C-p", "approval", "Enter")
    wait("APPROVAL")
    press("C-p")
    menu = wait("Command palette")
    # Only appearance applies during approval, so that category is open.
    assert "Switch CLI" not in menu and "▾ Appearance" in menu
    press("C-p", "Escape")
    time.sleep(0.4)
    close()
    launch("demo", "--question", "--font", "fira-code")
    wait("Needs you")
    # A running turn keeps moving while nothing else changes.
    seen = set()
    until = time.monotonic() + 4
    while len(seen) < 2 and time.monotonic() < until:
        seen |= {mark for mark in "🏃🚶" if mark in raw()}
        time.sleep(0.05)
    assert len(seen) == 2, seen
    press("C-p", "answer question", "Enter")
    wait("Type your answer here")
    press("draft: keep", "C-p")
    assert "▸ Font · Fira Code" in wait("Command palette")
    press("theme", "Enter", "Escape")
    wait("draft: keep▏")
    time.sleep(0.4)
    press("Enter")
    wait("Answer recorded")
    close()
    p.run("theme", "reset")
    p.run("font", "reset")


def check_options(snapshots):
    """Three architectures before a plan: the offline sample, then a request."""
    launch("demo", "--options", cwd=p.base)
    screen = wait("Claude Code recommends A")
    assert "║ A  Template and checks" in screen and "│ C  Generated report" in screen
    (snapshots / "options-120.txt").write_text(screen)
    press("c")
    (snapshots / "compare-120.txt").write_text(wait("# Compare the options"))
    press("g")
    wait("1 Git snapshot")
    press("Escape")
    wait("║ A  Template and checks")
    press("/", "Use one file", "Enter")
    wait("Send this change for option A to Claude Code?")
    press("Y")
    screen = wait("The offline sample does not call an architect")
    assert "› Use one file▏" in screen
    # A key right after Esc would arrive as one Alt chord.
    press("Escape")
    time.sleep(0.4)
    press("3", "Enter")
    wait("Plan option C with Claude Code?")
    press("Y")
    wait("the plan below is fixed for every option")
    close()
    launch("demo", "--options", cwd=p.base)
    wait("recommends A")
    press("q")
    exited()
    # A live request. The letters set the architect on the preview.
    p.env["FIXTURE"] = ""
    launch("new", "Compare designs")
    wait("New feature")
    press("m")
    wait("Compare designsm▏")
    press("BSpace", "Enter")
    wait("o three options first: on")
    press("m", "e")
    wait("Architect   Claude Code / claude-test / high")
    calls = len(p.log.read_text().splitlines())
    press("Y")
    screen = wait("Claude Code recommends A", 25)
    assert "claude-test / high  ·  option A selected  ·  not approved" in screen
    assert "3 tokens" in screen
    # A narrow window shows the selected option alone, and a wide one all three.
    tm("resize-window", "-x", "80", "-y", "30")
    screen = gone("C  Generated report")
    assert "║ A  Template and checks" in screen and "1–3 or ←/→ option" in screen
    tm("resize-window", "-x", "120", "-y", "36")
    wait("C  Generated report")
    key, revision, _ = json.loads(p.run("list"))[0]
    assert revision == 0
    # A prompt goes to the architect after Y and changes option B only.
    press("2", "/")
    paste("Keep one\nfile")
    wait("› Keep one file▏")
    press("Enter")
    wait("Send this change for option B to Claude Code?")
    press("Y")
    screen = wait("Option B changed · not approved", 25)
    assert "~ changed by your prompt" in screen and "The human asked for this:" in screen
    assert "│ A  Template and checks" in screen and "Rewritten" not in screen
    press("q")
    exited()
    saved = json.loads(p.run("options", key))
    assert saved["selected"] == "B" and saved["prompts"] == [["B", "Keep one file"]]
    modes = [json.loads(line)[1] for line in p.log.read_text().splitlines()[calls:]]
    assert modes == ["options", "options"], modes
    # A text over its limit is cut, and the card says so.
    p.env["FIXTURE"] = "wordy"
    launch("resume", key)
    wait("option B selected")
    press("/", "Shorter", "Enter", "Y")
    screen = wait("Option B changed · not approved · B summary cut to 2 sentences", 25)
    assert "~ shortened to the limit" in screen
    assert "One. Two." in screen and "Three." not in screen
    press("q")
    exited()
    # The note comes back with the stored options.
    launch("resume", key)
    wait("B summary cut to 2 sentences")
    press("q")
    exited()
    # A refused reply keeps the text. A refused plan keeps the options.
    p.env["FIXTURE"] = "two"
    launch("resume", key)
    wait("option B selected")
    press("/", "Again", "Enter", "Y")
    screen = wait("exactly three options with the IDs A, B and C", 25)
    assert "› Again▏" in screen
    press("Escape")
    time.sleep(0.4)
    press("q")
    exited()
    p.env["FIXTURE"] = "cycle"
    launch("resume", key)
    wait("option B selected")
    press("Enter", "Y")
    wait("Execution cycle", 25)
    assert "option B selected" in capture()
    press("C-c")
    exited()
    # Esc stops a turn in progress.
    p.env["FIXTURE"] = "slowplan"
    launch("resume", key)
    wait("option B selected")
    press("1", "Enter", "Y")
    wait("Planning the chosen option…   Esc cancels")
    press("Escape")
    wait("cancelled")
    press("/", "x", "Enter", "Y")
    wait("Asking the architect…   Esc cancels")
    press("Escape")
    screen = wait("cancelled")
    assert "› x▏" in screen
    press("Escape")
    time.sleep(0.4)
    press("q")
    exited()
    assert "Unknown feature" in p.run("review", "nosuch", ok=False)
    # The project list names the request until a plan replaces its options.
    p.env["FIXTURE"] = ""
    launch()
    screen = wait("Project history")
    assert f"{key}  options   Compare designs" in screen
    assert json.loads(p.run("list"))[0][0] == key
    press("Enter")
    wait("option A selected")
    press("Escape")
    wait("Project history")
    press("Enter")
    wait("option A selected")
    press("Enter", "Y")
    wait("Architecture", 25)
    press("p")
    wait("# Chosen architecture")
    press("a")
    wait("Architecture A · Template and checks · effort small")
    press("Escape")
    time.sleep(0.4)
    close()
    assert p.state(key)["plan"]["option"]["id"] == "A"
    launch("resume", key)
    wait("Architecture")
    close()
    launch("resume", "nosuch")
    exited()


def check_large_flow():
    """Keep the last assignment reachable at the model's graph limits."""
    data = json.loads(p.sample.read_text())
    reviewer = data["jobs"][-1]
    data.update(parts=[], jobs=[], edges=[])
    for i in range(24):
        part = f"p{i:02}"
        data["parts"].append(
            {"id": part, "name": f"Node {i:02}", "purpose": "Verify", "slice": "Checks"}
        )
        for step in (1, 3, 7, 11):
            data["edges"].append(
                {"from": part, "to": f"p{(i + step) % 24:02}", "relation": "delivers"}
            )
        for n in (1, 2):
            data["jobs"].append(
                dict(
                    reviewer,
                    id=f"j{i:02}{n}",
                    part=part,
                    role=f"Agent {n}",
                    cli="claude" if n == 1 else "codex",
                    paths=["README.md"],
                    needs=[f"j{i:02}1"] if n == 2 else [],
                )
            )
    path = p.base / "large.json"
    path.write_text(json.dumps(data))
    key = p.run("import", "claude", str(path), "Large flow").strip()
    before = p.log.read_text()
    for w, h in [(80, 24), (114, 24), (120, 36), (180, 50)]:
        launch("--theme", "nord", "resume", key, w=w, h=h)
        wait("Architecture")
        press("9")
        assert "╔" in wait("Node 08 / Agent 1")
        press("0", "Up")
        assert "Showing" in wait("Node 23 / Agent 2")
        press("o")
        wait("j232")
        press("C", "8")
        wait("Solarized Light")
        press("Enter")
        wait("Node 23 / Agent 2")
        press("g", "R")
        wait("p23 / j232")
        press("change the order")
        wait("change the order▏")
        press("Escape")
        wait("R resume revision")
        close()
    assert p.state(key)["revision"] == 1 and p.log.read_text() == before


def check_guards():
    """Confirmation needs the review on screen. A signal restores the terminal."""
    launch("demo")
    wait("Architecture")
    press("/")
    paste("too long " * 500)
    wait("Paste too long")
    press("Escape")
    time.sleep(0.4)
    press("a")
    code = re.search("Type ([0-9a-f]{8})", wait("APPROVAL"))[1]
    press(code)
    tm("resize-window", "-x", "65", "-y", "18")
    wait("Resize")
    press("Enter")
    tm("resize-window", "-x", "120", "-y", "36")
    assert "Running" not in wait("Resize to 80 × 24 before approving")
    press("Enter")
    wait("Running")
    close()
    # A kill or a closed terminal ends the dashboard through its own cleanup,
    # both in the offline sample and while it follows a project's history.
    key = p.run("import", "claude", str(p.sample), "Interrupted").strip()
    for sig, args in ((signal.SIGTERM, ["demo"]), (signal.SIGHUP, ["resume", key])):
        launch(*args, after="; echo status=$?; sleep 30")
        wait("Architecture")
        os.kill(app_pid(), sig)
        assert "Interrupted" in wait("status=1")
        tm("kill-session", "-t", "app")
    # A terminal that is really gone cannot be read or restored. The process
    # must still end, and never keep running without its window.
    for args in (["demo"], ["resume", key]):
        launch(*args)
        wait("Architecture")
        app = app_pid()
        tm("kill-server")
        until = time.monotonic() + 8
        while subprocess.run(["ps", "-p", str(app)], capture_output=True).returncode == 0:
            assert time.monotonic() < until, "The dashboard outlived its terminal"
            time.sleep(0.1)
    # History that fails to load is reported. The dashboard stays open.
    key = p.run("import", "claude", str(p.sample), "Unreadable history").strip()
    launch("resume", key)
    wait("Architecture")
    (file,) = (p.base / "state/projects").glob("*/history.sqlite")
    history = sqlite3.connect(file)
    (digest,) = history.execute(
        "SELECT digest FROM revisions WHERE id=?", (key,)
    ).fetchone()
    with history:
        history.execute("UPDATE revisions SET digest='stale' WHERE id=?", (key,))
    assert "Architecture" in wait("Revision integrity check failed")
    with history:
        history.execute("UPDATE revisions SET digest=? WHERE id=?", (digest, key))
    history.close()
    press("o")
    wait("Prerequisite")
    close()


try:
    snapshots = root / "target/snapshots"
    snapshots.mkdir(exist_ok=True, parents=True)
    check_palette(snapshots)
    (p.base / "state/theme").unlink()
    p.env["NO_COLOR"] = "1"
    p.env["COLORTERM"] = "truecolor"
    launch("demo")
    wait("Ctrl+P commands")
    assert not colors()
    press("2", "C")
    # The picker opens on the saved choice. Automatic selection has no colors here.
    assert "› auto" in wait("Theme preview") and not colors()
    press("1")
    wait("› 1 Catppuccin Mocha")
    assert colors()
    tm("resize-window", "-x", "110", "-y", "34")
    wait("Theme preview")
    tm("resize-window", "-x", "120", "-y", "36")
    press("Up")
    wait("› 0 GitHub Light")
    press("Down", "j", "k", "F5", "m")
    wait("› mono")
    assert not colors()
    press("a")
    wait("› auto")
    press("Escape")
    gone("Theme preview")
    time.sleep(0.35)
    assert "Change summary / Build" in capture() and not colors()
    assert not (p.base / "state/theme").exists()
    press("C", "2")
    wait("› 2 Tokyo Night")
    press("Enter")
    gone("Theme preview")
    assert (p.base / "state/theme").read_text().strip() == "tokyo-night"
    tokyo = colors()
    assert "48;2;26;27;38" in tokyo
    close()
    launch("demo")
    wait("Ctrl+P commands")
    assert "48;2;26;27;38" in colors()
    close()
    p.env["ARCHSH_THEME"] = "mono"
    launch("demo", "--theme", "nord", program="Apple_Terminal")
    wait("Ctrl+P commands")
    assert any("48;5;" in code for code in colors())
    press("C", "3", "Enter")
    gone("Theme preview")
    assert "dracula" in (p.base / "state/theme").read_text()
    close()
    del p.env["ARCHSH_THEME"]
    launch()
    wait("Project history")
    cancel_previews()
    press("C")
    wait("Theme preview")
    press("Escape")
    time.sleep(0.4)
    press("C-p", "theme", "Enter", "a", "Enter")
    gone("Theme preview")
    assert "Project history" in capture() and not colors()
    # Enter without a move keeps the saved choice. It never picks a theme.
    press("C")
    assert "› auto" in wait("Theme preview")
    press("Enter")
    gone("Theme preview")
    assert (p.base / "state/theme").read_text().strip() == "auto" and not colors()
    close()
    p.env["NO_COLOR"] = ""
    for w, h in [(80, 24), (120, 36), (180, 50)]:
        launch("demo", "--question", w=w, h=h)
        screen = wait("Change summary / Build")
        assert "Needs you" in screen and "Claude Code" in screen
        assert "Enter to answer" in screen and "Enter to send" in screen
        assert "write asks" in screen and "Press / to prompt" not in screen
        assert "╔" in screen and "▶" in screen and "◀" in screen
        (snapshots / f"map-{w}.txt").write_text(screen)
        press("Down")
        wait("Codex  ·  Change summary / Review")
        press("/", "question", "Down")
        wait("Brief assembly / Build")
        press("Up")
        wait("question▏")
        press("Enter", "Escape")
        time.sleep(0.4)
        press("!")
        wait("Questions for you")
        press("Enter")
        reply = wait("Type your answer here")
        assert "Reply to write" in reply and "Enter send answer" in reply
        assert "main or the last release?" in reply
        assert "Comparison base" in reply and "/ prompt" not in reply
        (snapshots / f"reply-{w}.txt").write_text(reply)
        press("main", "Enter")
        wait("Answer recorded for write")
        press("o", "4")
        order = wait("signoff")
        assert "Prerequisite → dependent" in order
        assert "design" in order and "assemble" in order and "audit" in order
        (snapshots / f"order-{w}.txt").write_text(order)
        press("M")
        wait("Messages ·")
        press("g", "q")
    launch("demo")
    wait("Architecture")
    press("2", "s")
    wait("Part skills")
    press("Space", "Down", "Up", "+", "Local = review tests", "Enter")
    wait("Local")
    press("d", "Escape")
    time.sleep(0.35)
    # Each of c, m and e says what it chose. A long task can push the
    # requested settings out of the detail pane. The sample has no model list.
    press("c")
    assert re.search(r"(Claude Code|Codex) / default / default · Revision \d+", wait(" · Revision "))
    press("m", "e")
    wait("/ default / default · No changes · revision kept")
    press("0", "p")
    wait("## Architecture")
    press("g", "?")
    wait("keys")
    press("g", "v")
    wait("Review brief")
    press("g", "1", "J", "K", "Tab", "Tab", "Tab", "d")
    wait("Review brief")
    press("g", "r")
    approve()
    wait("Running")
    press("Space", "Space", "Space", "Space")
    wait("Needs you")
    press("Enter", "main", "Enter", "Space", "Space", "Space")
    wait("Blocked")
    press("R")
    wait("Verify the corrected evidence link")
    press("Enter")
    wait("Enter save revision")
    press("Enter")
    wait("Revision 2")
    approve()
    press("Space", "Space")
    wait("Ready for human review")
    press("Left", "Right", "l")
    wait("verified")
    close()
    launch()
    wait("Project history")
    press("d")
    wait("Architecture")
    press("q")
    wait("Project history")
    # Esc in the new-feature screen goes back to the list it was opened from.
    press("n")
    wait("New feature")
    press("Escape")
    wait("Project history")
    time.sleep(0.4)
    press("n")
    wait("New feature")
    press("Tab", "F2", "F3")
    wait("codex-test")
    paste("Build a report")
    press("Enter")
    # A new request asks for three architectures unless the human skips them.
    wait("Review the exact data for the request for three architectures")
    press("Down", "Up", "Escape")
    time.sleep(0.4)
    press("Enter", "o")
    screen = wait("o three options first: off")
    assert "Review the exact data for the planning request" in screen
    press("Y")
    wait("Architecture", 25)
    # Leaving the editor without a change keeps the revision under review.
    press("T")
    wait("No changes · revision kept")
    assert "Revision 2" not in capture()
    editor_mode.write_text("change")
    press("T")
    wait("Revision 2")
    press("D")
    wait("Revision 3")
    # A plan that no longer parses is refused. The next edit reopens that text.
    editor_mode.write_text("break")
    press("E")
    wait("expected value")
    press("E")
    wait("Revision 4")
    editor_mode.unlink()
    press("g", "s", "Space")
    wait("Revision 5")
    press("Escape")
    time.sleep(0.4)
    press("n")
    wait("Declined")
    close()
    launch()
    wait("Project history")
    press("Down", "Up", "Enter")
    wait("Declined")
    close()
    launch("new", "Add tests")
    wait("New feature")
    press("Escape")
    p.env["FIXTURE"] = "ask"
    key = p.run("plan", "claude", "Ask").strip()
    launch("resume", key)
    wait("Architecture")
    approve()
    wait("Needs you", 25)
    press("M", "u", "F", "design", "Enter")
    wait("filter design")
    press("h")
    wait("held")
    press("h", "Enter", "draft", "Escape")
    time.sleep(0.4)
    press("g", "1", "/", "one more", "Enter")
    wait("Queued")
    press("!", "Enter")
    wait("draft▏")
    press("C-u", "main", "Enter")
    wait("Ready for human review", 40)
    press("M", "u", "h")
    wait("Not queued")
    press("g")
    press("v")
    wait("## design")
    press("d")
    wait("diff --git")
    press("g", "2", "t")
    wait("Architecture")
    press("3", "t")
    wait("Architecture")
    press("0", "t")
    wait("Architecture")
    close()
    p.env["FIXTURE"] = "resume-fail"
    launch("resume", key)
    wait("Architecture")
    press("t")
    wait("Provider declined resume")
    close()
    launch("demo")
    wait("Architecture")
    paste("n")
    wait("Architecture")
    tm("resize-window", "-x", "65", "-y", "18")
    wait("Resize")
    tm("resize-window", "-x", "120", "-y", "36")
    wait("Architecture")
    press("F7", "t")
    wait("Structured turn unavailable")
    press("E")
    wait("live plan")
    press("z")
    wait("Demo")
    press("n")
    wait("Declined")
    press("R", "Enter")
    wait("Proposed revision 2")
    assert "+ Part handoff" in capture()
    tm("resize-window", "-x", "65", "-y", "18")
    wait("Resize")
    press("Enter")
    tm("resize-window", "-x", "120", "-y", "36")
    wait("Proposed revision 2")
    (snapshots / "change-120.txt").write_text(capture())
    cancel_previews()
    wait("Proposed revision 2")
    press("C-p", "C-p", "C-p", "execution order", "Enter")
    wait("Prerequisite")
    press("Escape")
    wait("▏Give sign-off its own handoff component")
    press("Check accessibility")
    draft = wait("Check accessibility▏")
    assert "Give sign-off its own handoff component" not in draft
    assert "custom text adds a literal note" in draft
    press("C-u")
    wait("▏Give sign-off its own handoff component")
    press("Enter", "Enter")
    wait("Revision 2")
    press("5")
    wait("Handoff / Sign-off")
    press("r", "2", "s", "/")
    paste("my draft")
    wait("my draft")
    press("Up", "Escape")
    time.sleep(0.4)
    press("Down")
    wait("Draft · my draft")
    press("C-c")
    exited()
    launch("demo", "--question")
    wait("Needs you")
    # Ctrl and Alt chords are not the plain keys. A reset by Ctrl+R would put
    # the demo back in review, where the next key opens the approval.
    press("C-r", "C-z", "C-x", "M-r")
    for key, message in [
        ("a", "Not awaiting approval"),
        ("R", "r resets to review"),
        ("T", "Pause before editing"),
        ("m", "Replan before editing"),
    ]:
        press(key)
        wait(message)
    press("s", "Space")
    wait("Replan before editing skills")
    press("g", "!", "Down", "Up", "Enter", "draft", "Escape")
    time.sleep(0.4)
    press("Enter")
    wait("draft▏")
    press("C-u", "main", "Enter")
    wait("Answer recorded")
    press("M", "Down", "Up")
    wait("Messages")
    close()
    launch("demo", "--question")
    wait("Needs you")
    press("Left", "M", "Enter")
    wait("simulated peer reply")
    close()
    for k in ["q", "C-c"]:
        launch()
        wait("Project history")
        tm("resize-window", "-x", "90", "-y", "28")
        wait("Project history")
        press("F8", k)
        exited()
    launch("new", w=30, h=10)
    time.sleep(0.5)
    tm("resize-window", "-x", "110", "-y", "32")
    wait("New feature")
    press("Enter")
    wait("nonempty feature")
    press("F6", "sample", "BSpace", "C-w", "M-b")
    wait("sampl▏")
    paste("too long " * 500)
    assert "sampl▏" in wait("Paste too long")
    cancel_previews()
    wait("sampl▏")
    press(":", "C-p", "C-p", "C-p", "switch cli", "Enter")
    wait("sampl:▏")
    press("C-c")
    exited()
    p.env["FIXTURE"] = "slowplan"
    launch("new", "Wait")
    wait("New feature")
    press("Enter")
    wait("Review the exact data")
    press("X", "Y")
    wait("Esc cancels")
    press("Escape")
    exited()
    p.env["FIXTURE"] = "nohelp"
    launch("new")
    wait("Architect   Codex")
    press("Escape")
    exited()
    p.env["FIXTURE"] = "ask"
    waiting = p.run("plan", "claude", "Waiting").strip()
    p.approve(waiting)
    launch("resume", waiting)
    wait("Needs you")
    press("1", "d")
    wait("No verified diff")
    press("R")
    wait("Pause first")
    press("z")
    wait("Paused")
    press("!", "Enter")
    wait("continue before answering")
    press("g")
    press("w")
    wait("Running")
    time.sleep(1.5)
    press("x")
    wait("Cancelled")
    calls = p.log.read_text()
    press("R", "Enter")
    wait("Describe your requested changes")
    press("change scope", "Enter")
    wait("Review the exact data")
    assert calls == p.log.read_text()
    press("Escape")
    wait("change scope▏")
    assert "Revise with AI" in capture()
    time.sleep(0.4)
    press("Escape")
    wait("R resume revision")
    press("R")
    wait("change scope▏")
    press("Enter")
    wait("Review the exact data")
    press("Y")
    wait("Proposed revision 2", 25)
    assert json.loads(p.run("inspect", waiting))["revision"] == 1
    press("o")
    wait("Prerequisite")
    press("p")
    wait("Mandatory review")
    press("d")
    wait("~ write · needs")
    press("F7", "J", "K", "Down", "Up", "g", "Tab", "Tab", "Tab", "Tab")
    wait("Proposed revision 2")
    press("Enter")
    wait("Revision 2", 25)
    revised = json.loads(p.run("inspect", waiting))
    assert revised["phase"] == "Review" and not revised["approval"]
    assert revised["plan"]["change_request"]["part"] == "template"
    press("Left")
    wait("Read-only history")
    press("1", "s", "d")
    wait("next revision")
    press("g")
    press("a")
    wait("next revision")
    press("Right")
    wait("r2 · Review")
    close()
    launch()
    wait("Project history")
    press("Down", "Enter")
    wait("Read-only history")
    press("Right")
    wait("r2 · Review")
    close()
    p.env["FIXTURE"] = ""
    manual = p.run("import", "claude", str(p.sample), "Manual import").strip()
    p.env["VISUAL"] = "archsh-no-such-editor"
    launch("resume", manual)
    wait("Architecture")
    press("P")
    wait("No such file")
    press("T")
    wait("No such file")
    close()
    folder = p.repo / ".architecture"
    folder.mkdir()
    (folder / "plan.md").write_text("# Project plan\n{feature}")
    p.env.pop("VISUAL")
    p.env["EDITOR"] = "false"
    launch("resume", manual)
    wait("Architecture")
    press("1", "m")
    assert re.search(r"Claude Code / claude-test\S* / default · Revision \d+", wait("claude-test"))
    press("P")
    wait("Project plan")
    press("T")
    wait("Editor cancelled")
    close()
    editor = p.bin / "large-editor"
    editor.write_text(
        '#!/bin/sh\n/bin/dd if=/dev/zero of="$1" bs=2100000 count=1 2>/dev/null\n'
    )
    editor.chmod(0o755)
    p.env["EDITOR"] = str(editor)
    launch("resume", manual)
    wait("Architecture")
    press("T")
    wait("Edited file too large")
    close()
    del p.env["EDITOR"]
    (p.bin / "vi").symlink_to("/usr/bin/true")
    launch("resume", manual)
    wait("Architecture")
    press("T")
    wait("No changes · revision kept")
    close()
    launch(cwd=p.base)
    wait("Offline sample")
    close()
    p.env["FIXTURE"] = "questions"
    key = p.run("plan", "codex", "Question during planning").strip()
    launch("resume", key, w=80, h=24)
    wait("Architect asks  Which base?")
    press("M")
    wait("Enter answer planner")
    press("Enter")
    answer_view = wait("Answer planner")
    assert (
        "Type your answer below" in answer_view and "↑/↓ to select" not in answer_view
    )
    press("Escape")
    time.sleep(0.35)
    press("g")
    press("a")
    wait("Answer the planning questions first")
    press("Down", "Up", "Enter")
    wait("Answer planner")
    press("Enter")
    wait("Type your answer first")
    press("main", "Enter")
    wait("Review the exact data")
    press("Y")
    wait("Proposed revision 2", 25)
    assert "Questions" in capture()
    press("Escape")
    wait("main▏")
    assert json.loads(p.run("inspect", key))["revision"] == 1
    press("Enter")
    wait("Review the exact data")
    press("Y")
    wait("Proposed revision 2", 25)
    p.git("commit", "--allow-empty", "-qm", "Base moved during review")
    press("Enter")
    wait("HEAD changed. Preview a fresh proposal.")
    assert p.state(key)["revision"] == 1
    press("Enter")
    wait("Review the exact data")
    press("Y")
    wait("Proposed revision 2", 25)
    press("Enter")
    wait("Revision 2")
    revised = json.loads(p.run("inspect", key))
    assert revised["plan"]["proposal"]["questions"] == []
    assert revised["phase"] == "Review" and not revised["approval"]
    assert revised["plan"]["architect"]["cli"] == "codex"
    press("!")
    wait("No replies needed")
    press("g", "2", "/")
    wait("Revise with AI")
    assert "summary / write" in capture()
    press("Escape")
    time.sleep(0.4)
    close()
    check_guards()
    check_large_flow()
    check_options(snapshots)
    print("Terminal tests passed")
finally:
    if "socket" in globals():
        tm("kill-server", check=False)
    p.close()
