#!/usr/bin/env python3
"""Drive the compiled executable, real Git, pipes, SQLite and a controlling PTY."""

import fcntl
import json
import os
import pathlib
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time

P = pathlib.Path
root = P(__file__).resolve().parents[1]
exe = P(os.getenv("ARCHSH_EXE", root / "target/debug/archsh")).resolve()


class Project:
    def __init__(self, object_format="sha1"):
        self.temp = tempfile.TemporaryDirectory()
        self.base = P(self.temp.name).resolve()
        self.repo = self.base / "repo with spaces"
        self.repo.mkdir()
        self.bin = self.base / "bin"
        self.bin.mkdir()
        self.log = self.base / "log"
        self.log.touch()
        self.sample = self.base / "sample.json"
        data = json.loads((root / "examples/brief.json").read_text())
        for j in data["jobs"]:
            if j["id"] in ["write", "assemble"]:
                j["references"].append("empty.csv")
        self.sample.write_text(json.dumps(data))
        self.env = dict(
            os.environ,
            PATH=str(self.bin) + ":" + os.environ["PATH"],
            ARCHSH_HOME=str(self.base / "state"),
            ARCHSH_EXE=str(exe),
            FAKE_LOG=str(self.log),
            ARCHSH_SAMPLE=str(self.sample),
            ARCHSH_OPTIONS=str(root / "examples/options.json"),
            TERM="xterm-256color",
        )
        for k in list(self.env):
            if k in {"ARCHSH_THEME", "ARCHSH_FONT"}:
                del self.env[k]
            if k.startswith(
                ("GIT_", "ANTHROPIC_", "OPENAI_", "CLAUDE_CODE_", "CODEX_")
            ):
                del self.env[k]
        # Fixture repositories must not depend on the developer's Git settings,
        # such as commit signing, hooks or a template directory.
        self.env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        for name in ["claude", "codex"]:
            f = self.bin / name
            shutil.copyfile(root / "tests/fake_cli.py", f)
            f.chmod(0o755)
        self.git("init", "-q", f"--object-format={object_format}")
        assert self.git("rev-parse", "--show-object-format").strip() == object_format
        self.git("config", "user.name", "Fixture")
        self.git("config", "user.email", "fixture@local.invalid")
        (self.repo / "empty.csv").write_text("heading\n")
        (self.repo / "README.md").write_text("Hello\n")
        self.git("add", ".")
        self.git("commit", "-qm", "Initial")
        (self.repo / "README.md").write_text("uncommitted\n")
        (self.repo / "local").write_text("private")
        self.original = self.git("status", "--porcelain")

    def git(self, *args):
        return subprocess.check_output(
            ["git", *args], cwd=self.repo, env=self.env, text=True
        )

    def run(self, *args, ok=True):
        p = subprocess.run(
            [exe, *args],
            cwd=self.repo,
            env=self.env,
            text=True,
            check=False,
            capture_output=True,
            stdin=subprocess.DEVNULL,
            timeout=60,
        )
        assert (p.returncode == 0) == ok, (args, p.stderr[-800:], p.stdout[:200])
        return p.stdout if ok else p.stderr

    def state(self, key):
        return json.loads(self.run("inspect", key))

    def approve(self, key, ok=True, keys=None, expect_prompt=True):
        fd, slave = pty.openpty()
        attrs = termios.tcgetattr(slave)
        p = subprocess.Popen(
            [exe, "approve", key],
            cwd=self.repo,
            env=self.env,
            stdin=slave,
            stdout=slave,
            stderr=slave,
        )
        os.close(slave)
        data = b""
        sent = False
        start = time.time()
        try:
            while time.time() - start < 70:
                if select.select([fd], [], [], 0.2)[0]:
                    try:
                        chunk = os.read(fd, 65536)
                    except OSError:
                        break
                    if not chunk:
                        break
                    data += chunk
                m = re.search(rb"Type ([0-9a-f]{8}) then Enter", data)
                if m and not sent and b"?2004h" in data:
                    assert expect_prompt, "Unexpected approval request"
                    code = m.group(1)
                    fcntl.ioctl(
                        fd, termios.TIOCSWINSZ, struct.pack("HHHH", 36, 120, 0, 0)
                    )
                    os.kill(p.pid, signal.SIGWINCH)
                    time.sleep(0.04)
                    os.write(fd, keys(code) if keys else b"a\x7f" + code + b"\r")
                    sent = True
                if p.poll() is not None:
                    break
            assert (p.wait(timeout=3) == 0) == ok and sent == expect_prompt, data[-800:]
            assert termios.tcgetattr(fd) == attrs, "terminal settings changed"
            return data
        finally:
            if p.poll() is None:
                p.kill()
                p.wait()
            os.close(fd)

    def check(self, case, cli):
        self.env["FIXTURE"] = case
        self.log.write_text("")
        key = self.run("plan", cli, "Test a Markdown review").strip()
        assert self.state(key)["phase"] == "Review"
        self.run("approve", key, ok=False)
        self.run("runner", key, ok=False)
        assert len(self.log.read_text().splitlines()) == 1
        self.run("decline", key)
        assert self.state(key)["phase"] == "Declined"
        plan = json.loads(self.run("export", key))
        plan["proposal"]["jobs"][0]["task"] += " One revision."
        path = self.base / "edit.json"
        path.write_text(json.dumps(plan))
        self.run("revise", key, path)
        self.approve(key, case != "malicious")
        r = self.state(key)
        print(case, cli, r["phase"], r["events"][-1], flush=True)
        if case in ["fail", "scope", "malicious"]:
            assert r["phase"] == "Blocked" and not r["tasks"]["signoff"]["turns"], r[
                "events"
            ]
            self.run("continue", key, ok=False)
            if case == "fail":
                self.env["FIXTURE"] = "ok"
                self.run("revise", key, path)
                self.approve(key)
                assert self.state(key)["phase"] == "Ready"
        elif case == "hold":
            assert r["phase"] == "Paused"
        else:
            if case in ["ask", "escalate", "lead-asks"]:
                sender = "architect" if case == "lead-asks" else "design"
                assert (
                    r["phase"] == "Running"
                    and r["tasks"][sender]["status"] == "Waiting"
                ), r["events"]
                assert r["messages"][0]["sender_turn"] == 1
                assert (
                    r["messages"][0]["revision"] == r["revision"]
                    and r["messages"][0]["feature"] == key
                )
                if case == "escalate":
                    assert r["messages"][0]["escalated"] == 2
                self.run("reply", key, "1", "main")
                self.run("reply", key, "1", "again", ok=False)
                self.run("continue", key)
                r = self.state(key)
            if case in ["ask", "escalate", "lead-asks", "ask-lead", "ask-soft"]:
                assert (
                    r["messages"][0]["resolved"]
                    and r["messages"][1]["recipient_turn"] == 2
                )
            if case == "ask-soft":
                # The step waited on a question that named no wanted answer.
                # The app made it one that needs an answer, and said so.
                wanted = r["messages"][0]["request"]["required"]
                assert wanted == "An answer to this question.", wanted
                said = [e for e in r["events"] if e.endswith("design repaired #1")]
                assert len(said) == 1, r["events"]
                # The architect named that thread to close in its summary.
                # Only its asker closes it, and the summary is not lost.
                kept = [e for e in r["events"] if e.endswith("architect kept #1")]
                assert len(kept) == 1, r["events"]
            assert r["phase"] == "Ready", r["events"]
            assert r["tasks"]["inspect"]["source"] == r["tasks"]["write"]["result"]
            assert r["tasks"]["signoff"]["source"] == r["tasks"]["audit"]["result"]
            assert r["integrated"] == r["tasks"]["signoff"]["source"]
            assert "SUMMARY.md" in self.run("diff", key)
            master, slave = pty.openpty()
            try:
                subprocess.run(
                    [exe, "diff", key],
                    env=self.env,
                    cwd=self.repo,
                    stdout=slave,
                    check=True,
                )
                assert b"diff --git" in os.read(master, 65536)
            finally:
                os.close(master)
                os.close(slave)
            if case in ["direct", "same", "reverse"]:
                assert len(r["messages"]) == 2 and r["messages"][0]["resolved"]
                # A reply that says a sent message again keeps the first one.
                said = [e for e in r["events"] if e.endswith("assemble repeated #1")]
                assert len(said) == (case == "same"), r["events"]
                first = "Should empty exports include headers?"
                assert r["messages"][0]["request"]["body"] == first
                seq = [
                    json.loads(line)[2] for line in self.log.read_text().splitlines()
                ]
                a = seq.index("assemble")
                assert "" not in seq[a + 1 : seq.index("assemble", a + 1)], seq
            self.run("continue", key, ok=False)
        assert self.original == self.git("status", "--porcelain")
        assert (self.repo / "README.md").read_text() == "uncommitted\n"
        assert len(self.git("worktree", "list").splitlines()) == 1

    def close(self):
        self.temp.cleanup()


if __name__ == "__main__":
    project = Project()
    try:
        for i, case in enumerate(
            sys.argv[1:]
            or [
                "direct",
                "reverse",
                "same",
                "fail",
                "scope",
                "malicious",
                "ask",
                "hold",
                "lead-asks",
                "escalate",
                "ask-lead",
                "ask-soft",
            ]
        ):
            project.check(case, ["claude", "codex"][i % 2])
    finally:
        project.close()
