"""Public CLI and adversarial input coverage in a disposable project."""

import json
import os
import subprocess
import sys

from e2e import Project, exe, root

p = Project()
try:
    assert p.run("--license") == (root / "LICENSE").read_text()
    assert p.run("template") == (root / "templates/plan.md").read_text()
    assert "archsh" in p.run("--version") and "plan" in p.run("help")
    assert json.loads(p.run("schema"))["additionalProperties"] == False
    assert json.loads(p.run("example"))["jobs"]
    themes = p.run("theme", "list").splitlines()
    assert (
        len(themes) == 11
        and "Catppuccin Mocha" in themes[0]
        and "GitHub Light" in themes[9]
    )
    assert "Unknown theme" in p.run("theme", "nosuch", ok=False)
    assert "Unknown theme" in p.run("--theme", "no", "demo", ok=False)
    assert "theme" in p.run("theme", "a", "b", ok=False)
    p.env["NO_COLOR"] = "1"
    assert "active mono" in p.run("theme")
    p.run("theme", "set", "nord")
    assert "active nord" in p.run("theme")
    p.env["ARCHSH_THEME"] = "dracula"
    assert "active dracula" in p.run("theme")
    del p.env["ARCHSH_THEME"]
    p.run("theme", "mono")
    assert "active mono" in p.run("theme")
    p.run("theme", "reset")
    p.env["NO_COLOR"] = ""
    assert "auto · active catppuccin" in p.run("theme")
    assert "jetbrains-mono-nerd · JetBrains Mono Nerd Font" in p.run("font")
    fonts = p.run("font", "list").splitlines()
    assert len(fonts) == 8 and "default" in fonts[0] and "terminal" in fonts[-1]
    assert "Unknown font" in p.run("font", "nosuch", ok=False)
    assert "Unknown font" in p.run("demo", "--font", "invalid", ok=False)
    assert "Unknown font" in p.run("--font", "invalid", "demo", ok=False)
    assert "once" in p.run("--font", "terminal", "demo", "--font", "terminal", ok=False)
    assert "archsh font" in p.run("font", "bad", "bad", ok=False)
    assert "Choose one font" in p.run("font", "install", "a", "b", ok=False)
    assert "export DIR" in p.run("font", "export", ok=False)
    assert "Saved font fira-code" in p.run("font", "set", "Fira Code")
    assert "Fira Code" in p.run("font")
    p.env["ARCHSH_FONT"] = "ibm-plex-mono"
    assert "IBM Plex Mono" in p.run("font")
    del p.env["ARCHSH_FONT"]
    p.run("font", "terminal")
    assert "Use terminal font" in p.run("font")
    assert "Choose a bundled font" in p.run("font", "install", ok=False)
    p.run("font", "reset")
    # Test the installed executable with no local fonts or font manager.
    isolated = p.base / "new home"
    before = p.env["HOME"]
    p.env["HOME"] = str(isolated)
    target = isolated / (
        "Library/Fonts" if sys.platform == "darwin" else ".local/share/fonts"
    )
    assert not target.exists()
    assert "Installed JetBrainsMono Nerd Font" in p.run("font", "install")
    assert "already available" in p.run("font", "install")
    exported = p.base / "offline pack"
    for row in fonts[:-1]:
        p.run("font", "export", str(exported), row.split()[0])
    assert len(list(exported.glob("*.ttf"))) == 14
    notices = (exported / "FONT-LICENSES.txt").read_text()
    for path in (root / "docs/font-licenses").glob("*.txt"):
        assert path.read_text().strip() in notices
    gallery = p.base / "offline gallery"
    assert p.run("gallery", str(gallery)).strip() == str(gallery / "index.html")
    assert len(list(gallery.glob("*.ttf"))) == 14
    assert (gallery / "LICENSE").read_bytes() == (root / "LICENSE").read_bytes()
    themes_notice = (gallery / "THEME-LICENSES.txt").read_text()
    for path in (root / "docs/theme-licenses").glob("*.txt"):
        assert path.read_text().strip() in themes_notice
    page = (gallery / "index.html").read_text()
    assert page.count("@font-face") == 14 and "../../assets/" not in page
    assert "Use archsh gallery" in p.run("gallery", "bad", "bad", ok=False)
    p.env["SSH_TTY"] = "/dev/ttys012"
    assert "over SSH" in p.run("gallery", ok=False)
    assert p.run("gallery", str(gallery)).strip() == str(gallery / "index.html")
    del p.env["SSH_TTY"]
    (gallery / "index.html").write_text("mine")
    assert "Refusing" in p.run("gallery", str(gallery), ok=False)
    assert (gallery / "index.html").read_text() == "mine"
    for file in (root / "assets/fonts").glob("*.ttf"):
        assert (exported / file.name).read_bytes() == file.read_bytes()
        if file.name.startswith("JetBrainsMonoNerdFont"):
            assert (target / file.name).read_bytes() == file.read_bytes()
    conflict = target / "JetBrainsMonoNerdFont-Bold.ttf"
    conflict.write_bytes(b"existing")
    assert "Refusing to overwrite" in p.run("font", "install", ok=False)
    assert conflict.read_bytes() == b"existing"
    p.env["HOME"] = before
    assert "\x1b" not in p.run("example")
    assert "subscription login" in p.run("doctor")
    models = json.loads(p.run("models", "claude"))["models"]
    # An alias is offered as the model it stands for, which a turn can pin.
    assert models == {
        "claude-test": ["high", "max"],
        "claude-test-next": ["low"],
        "default": ["high"],
    }, models
    assert "xhigh" in p.run("models", "codex")
    p.run("models", "invalid", ok=False)
    p.run("unknown", ok=False)
    p.run("unknown", "bad", ok=False)
    p.run("demo", ok=False)
    p.env["OPENAI_API_KEY"] = "secret-never-print"
    err = p.run("plan", "codex", "Do work", ok=False)
    assert "OPENAI_API_KEY" in err and "secret-never-print" not in err
    del p.env["OPENAI_API_KEY"]
    for case in ("bad", "quota", "partial", "cycle", "flood"):
        p.env["FIXTURE"] = case
        err = p.run("plan", "claude", "Task", ok=False)
        assert "never_leak" not in err
    for case in ("nohelp", "old", "nofeature", "api", "paginate"):
        p.env["FIXTURE"] = case
        p.run("models", "codex", ok=False)
        if case == "api":
            assert "unverified" in p.run("doctor")
        if case == "nofeature":
            # Codex rejects a feature name it does not know, so a CLI without
            # one of them cannot be restricted.
            report = p.run("doctor")
            assert "claude fixture 1 · structured true" in report
            assert "codex fixture 1 · structured false" in report
    for case in ("old", "authfail", "otherfail"):
        p.env["FIXTURE"] = case
        p.run("plan", "claude", "reject", ok=False)
    p.env["FIXTURE"] = ""
    p.env["GIT_EDITOR"] = "true"
    p.run("preview", "", ok=False)
    p.run("import", "claude", str(root / "README.md"), "Bad JSON", ok=False)
    (p.base / "state/plan.md").write_text("# {feature}\n{steps}")
    p.run("plan", "claude", "Test template")
    (p.base / "state/plan.md").unlink()
    (p.base / "state/plan.md").mkdir()
    p.run("import", "claude", str(p.sample), "Broken template", ok=False)
    (p.base / "state/plan.md").rmdir()
    (p.repo / "big.md").write_text("b" * 40000)
    (p.repo / "binary").write_bytes(b"\0")
    p.git("add", "big.md", "binary")
    (p.repo / "private.pem").write_text("private-key")
    (p.repo / "public.md").write_text("password=do_not_log")
    p.git("add", "private.pem", "public.md")
    p.git("commit", "-qm", "sensitive")
    preview = p.run("preview", "Test")
    assert (
        "private-key" not in preview
        and "uncommitted" not in preview
        and "do_not_log" not in preview
    )
    key = p.run("import", "claude", str(p.sample), "Manual").strip()
    assert "Manual import" in p.run("review", key)
    for keys in (
        lambda c: b"\x1b[200~" + c + b"\x1b[201~",
        lambda _: b"\x03",
        lambda _: b"bad\r",
    ):
        p.approve(key, ok=False, keys=keys)
        assert p.state(key)["phase"] == "Review"
    assert not p.run("bridge", "/tmp/no-such-socket")
    # A request that fails gets an error reply and the tool server keeps
    # reading. Blank lines and notifications get no reply at all.
    frames = [
        b"",
        b"{not json",
        b"x" * 70000,
        b'{"jsonrpc":"2.0","method":"notifications/initialized"}',
        b" " * 70000,
        # One byte over the limit. The request after it must not be lost.
        b"y" * 65536,
        b'{"jsonrpc":"2.0","id":7,"method":"tools/list"}',
    ]
    replies = subprocess.run(
        [exe, "bridge", "/tmp/no-such-socket"],
        input=b"".join(frame + b"\n" for frame in frames),
        env=p.env,
        cwd=p.repo,
        capture_output=True,
        timeout=20,
        check=True,
    ).stdout.splitlines()
    replies = [json.loads(reply) for reply in replies]
    assert [reply["id"] for reply in replies] == [None, None, None, 7], replies
    assert all(reply["error"]["code"] == -32600 for reply in replies)
    # A reader that goes away is not a failure: archsh --license | head -1
    reader, writer = os.pipe()
    os.close(reader)
    piped = subprocess.run(
        [exe, "--license"], stdout=writer, stderr=subprocess.PIPE, env=p.env, timeout=20
    )
    os.close(writer)
    assert piped.returncode == 0 and not piped.stderr, piped
    # State is addressed by absolute path, never relative to the directory in use.
    state = p.env["ARCHSH_HOME"]
    p.env["ARCHSH_HOME"] = "relative/state"
    assert "absolute" in p.run("list", ok=False)
    p.env["ARCHSH_HOME"] = state
    assert not (p.repo / "relative").exists()
    # Git reports the checkout path with one line break and nothing else to trim.
    odd = p.base / "ends with a space "
    odd.mkdir()
    for args in (["init", "-q"], ["commit", "-qm", "Initial", "--allow-empty"]):
        subprocess.run(
            ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@local.invalid", *args],
            cwd=odd,
            env=p.env,
            check=True,
        )
    listed = subprocess.run(
        [exe, "preview", "Trailing space"],
        cwd=odd,
        env=p.env,
        capture_output=True,
        text=True,
        timeout=20,
    )
    assert listed.returncode == 0 and "Trailing space" in listed.stdout, listed.stderr
    p.env["FIXTURE"] = "upgrade"
    assert b"Provider changed" in p.approve(key, ok=False)
    assert p.state(key)["phase"] == "Review"
    p.env["FIXTURE"] = ""
    assert json.loads(p.run("list"))[0][0] == key
    assert json.loads(p.run("inspect", key, "1"))["phase"] == "Review"
    assert not json.loads(p.run("messages", key))
    p.run("recover", key)
    p.run("diff", key, ok=False)
    p.run("reply", key, "1", "test", ok=False)
    p.run("pause", key, ok=False)
    p.run("hold", key, "1", ok=False)
    p.run("release", key, "1", ok=False)
    p.run("garbage", key, ok=False)
    p.run("decline", key)
    assert b"Not awaiting review" in p.approve(key, ok=False, expect_prompt=False)
    p.run("cancel", key, ok=False)
    p.env["FIXTURE"] = "ask"
    key = p.run("plan", "codex", "Ask human").strip()
    p.approve(key)
    p.run("hold", key, "1")
    assert json.loads(p.run("messages", key))[0]["held"]
    p.run("release", key, "1")
    p.run("pause", key)
    p.run("continue", key)
    p.run("cancel", key)
    assert p.state(key)["phase"] == "Cancelled"
    p.run("continue", key, ok=False)
    p.env["ARCHSH_HOME"] = str(p.base / "empty")
    (p.bin / "claude").rename(p.bin / "unavailable")
    p.env["PATH"] = str(p.bin) + ":/usr/bin:/bin"
    assert "unavailable" in p.run("doctor")
    p.run("import", "codex", str(p.sample), "only codex")
    key = p.run("plan", "codex", "Reassign a missing provider").strip()
    assert "unavailable" in p.run("review", key)
    p.approve(key, ok=False)
    assert p.state(key)["phase"] == "Review"
    del p.env["ARCHSH_HOME"]
    p.env["HOME"] = str(p.base)
    assert json.loads(p.run("list")) == []
    (p.bin / "git").symlink_to("/usr/bin/false")
    assert "Git · missing" in p.run("doctor")
    print("CLI tests passed")
finally:
    p.close()
