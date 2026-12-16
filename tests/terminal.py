"""End-to-end terminal snapshots and keyboard tests. No account or network."""

import re
import shlex
import subprocess
import time
import uuid

from e2e import Project, exe, root

p = Project()
p.env["EDITOR"] = p.env["VISUAL"] = "true"


def tm(*args, check=True):
    return subprocess.run(
        ["tmux", "-L", socket, *args],
        env=p.env,
        cwd=p.repo,
        check=check,
        capture_output=True,
        text=True,
    ).stdout


def launch(*args, w=120, h=36, cwd=None):
    global socket
    socket = "archsh-test-" + uuid.uuid4().hex[:12]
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
        shlex.join([str(exe), *args]),
    )


def capture():
    return tm("capture-pane", "-pt", "app", check=False)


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


def close():
    press("q")
    time.sleep(0.2)
    if capture():
        tm("kill-session", "-t", "app", check=False)


def exited():
    until = time.monotonic() + 4
    while capture() and time.monotonic() < until:
        time.sleep(0.1)
    assert not capture(), capture()[-500:]


def approve():
    press("a")
    screen = wait("APPROVAL")
    code = re.search("Type ([0-9a-f]{8})", screen)[1]
    paste(code)
    wait("Paste rejected")
    press("PageDown", "PageUp", code, "Enter")


try:
    snapshots = root / "target/snapshots"
    snapshots.mkdir(exist_ok=True, parents=True)
    for w, h in [(80, 24), (120, 36), (180, 50)]:
        launch("demo", "--question", w=w, h=h)
        screen = wait("Change summary / Build")
        assert "Needs you" in screen and "Claude Code" in screen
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
        press("Enter", "main", "Enter")
        wait("Answer recorded")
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
    press("c", "m", "e", "0", "p")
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
    wait("Review")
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
    press("n")
    wait("New feature")
    press("Tab", "F2", "F3")
    wait("codex-test")
    paste("Build a report")
    press("Enter")
    wait("Review the exact data")
    press("Down", "Up", "Escape")
    time.sleep(0.4)
    press("Enter", "Y")
    wait("Architecture", 25)
    press("T")
    wait("Revision 2")
    press("D")
    wait("Revision 3")
    press("E")
    wait("Revision 4")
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
    press("R", "extra", "Enter")
    wait("Revision 2")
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
    for key, message in [
        ("a", "Not awaiting approval"),
        ("R", "Pause first"),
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
    press("F6", "sample", "BSpace")
    wait("sampl▏")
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
    press("z")
    wait("Paused")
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
    time.sleep(0.4)
    press("Escape")
    time.sleep(0.4)
    wait("Request design changes")
    press("Enter")
    wait("Review the exact data")
    press("Y")
    wait("Revision 2", 25)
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
    wait("claude-test")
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
    wait("Revision 4")
    close()
    launch(cwd=p.base)
    wait("Offline sample")
    close()
    print("Terminal tests passed")
finally:
    if "socket" in globals():
        tm("kill-server", check=False)
    p.close()
