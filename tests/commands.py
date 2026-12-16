"""Public CLI and adversarial input coverage in a disposable project."""

import json

from e2e import Project, root

p = Project()
try:
    assert p.run("--license") == (root / "LICENSE").read_text()
    assert p.run("template") == (root / "templates/plan.md").read_text()
    assert "archsh" in p.run("--version") and "plan" in p.run("help")
    assert json.loads(p.run("schema"))["additionalProperties"] == False
    assert json.loads(p.run("example"))["jobs"]
    assert "subscription login" in p.run("doctor")
    assert "max" in p.run("models", "claude")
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
    for case in ("nohelp", "old", "api", "paginate"):
        p.env["FIXTURE"] = case
        p.run("models", "codex", ok=False)
        if case == "api":
            assert "unverified" in p.run("doctor")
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
