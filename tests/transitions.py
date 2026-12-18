"""Synchronize control requests against fake provider events and check durable state."""

import json
import signal
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor

from e2e import Project, exe

p = Project(object_format="sha256")
try:
    p.env["FIXTURE"] = "move-while-planning"
    p.log.write_text("")
    with ThreadPoolExecutor(max_workers=1) as pool:
        result = pool.submit(p.run, "plan", "codex", "Confirm base", ok=False)
        deadline = time.monotonic() + 12
        while not p.log.read_text().strip():
            assert time.monotonic() < deadline
            time.sleep(0.05)
        p.git("commit", "--allow-empty", "-qm", "move while planning")
        (p.log.parent / "moved").touch()
        assert "HEAD changed while planning" in result.result()
    assert json.loads(p.run("list")) == []
    # A signal stops a turn in flight and its provider process. The message
    # tells a requested stop from a passed time limit.
    p.env["FIXTURE"] = "slowplan"
    p.log.write_text("")
    turn = subprocess.Popen(
        [exe, "plan", "claude", "Stop me"],
        cwd=p.repo,
        env=p.env,
        text=True,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    deadline = time.monotonic() + 12
    while not p.log.read_text().strip():
        assert time.monotonic() < deadline
        time.sleep(0.05)
    asked = time.monotonic()
    turn.send_signal(signal.SIGTERM)
    _, err = turn.communicate(timeout=8)
    assert turn.returncode != 0 and time.monotonic() - asked < 5
    assert err.strip().endswith("Interrupted") and "imed out" not in err, err
    assert json.loads(p.run("list")) == []
    cases = ["badwait", "nowait", "sensitive", "mute", "pause-during", "sleep", "newhead"]
    for case in cases:
        p.env["FIXTURE"] = case
        p.log.write_text("")
        key = p.run("plan", "claude", "Control").strip()
        if case in ["badwait", "nowait", "sensitive", "mute"]:
            p.approve(key)
            state = p.state(key)
            assert state["phase"] == "Blocked"
            # A step that waits needs a question, and it must not write.
            if case == "badwait":
                assert "A step that waits must not write files." in state["events"][-1]
            if case == "nowait":
                assert "The step waits, but it asked no question." in state["events"][-1]
            # The gate names the one failure that the counts do not show.
            if case == "mute":
                gate = "Evidence gate failed · reported passed with 1 of 1 check results"
                assert gate + " and no evidence\n" in state["events"][-1], state["events"][-1]
            # The dropped reply is named by kind and never repeated.
            if case == "sensitive":
                assert "it holds a value that looks like a secret" in state["events"][-1]
                assert "hidden" not in json.dumps(state)
            continue

        def race(case=case, key=key):
            start = time.monotonic()
            while time.monotonic() - start < 20:
                events = p.log.read_text().splitlines()
                if events and json.loads(events[-1])[1] == (
                    "work" if case == "sleep" else "coordinate"
                ):
                    if case == "newhead":
                        p.git("commit", "--allow-empty", "-qm", "move")
                    else:
                        p.run("cancel" if case == "sleep" else "pause", key)
                    return
                time.sleep(0.04)
            raise AssertionError("missing race event")

        runner = threading.Thread(target=race)
        runner.start()
        p.approve(key, case != "newhead")
        runner.join(5)
        r = p.state(key)
        assert (
            r["phase"]
            == {"pause-during": "Paused", "sleep": "Cancelled", "newhead": "Blocked"}[
                case
            ]
        ), r["events"]
        if case == "sleep":
            assert r["tasks"]["design"]["status"] == "Unknown"
        if case == "pause-during":
            assert r["tasks"]["design"]["turns"] == 0
    # A pause that lands while the architect reads a question leaves it unread.
    # The architect then answers it when the run continues.
    p.env["FIXTURE"] = "pause-inbox"
    key = p.run("plan", "claude", "Pause with a question").strip()

    def pause_while_reading(key=key):
        deadline = time.monotonic() + 30
        while not (p.log.parent / "reading").exists():
            assert time.monotonic() < deadline, "missing coordination"
            time.sleep(0.04)
        p.run("pause", key)

    runner = threading.Thread(target=pause_while_reading)
    runner.start()
    p.approve(key)
    runner.join(5)
    r = p.state(key)
    assert r["phase"] == "Paused" and not r["messages"][0]["delivered"], r["events"]
    p.run("continue", key)
    r = p.state(key)
    assert r["phase"] == "Ready" and r["messages"][0]["resolved"], r["events"]
    p.env["FIXTURE"] = "single"
    key = p.run("plan", "claude", "Single").strip()
    data = json.loads(p.run("export", key))
    for settings in [data["architect"], data["settings"]["design"]]:
        settings.update(model="claude-test", effort="max")
    file = p.base / "explicit.json"
    file.write_text(json.dumps(data))
    p.run("revise", key, file)
    p.approve(key)
    assert len(p.state(key)["integrated"]) == 64
    assert "template.md" in p.run("diff", key, "design")
    p.env["FIXTURE"] = "ask"
    sample = json.loads(p.sample.read_text())
    base = dict(sample["jobs"][0], writes=False, paths=["README.md"], part="template")
    sample["jobs"].extend(
        [dict(base, id="unrelated"), dict(base, id="independent", needs=["unrelated"])]
    )
    p.sample.write_text(json.dumps(sample))
    key = p.run("plan", "codex", "Unrelated work during a human decision").strip()
    p.approve(key)
    state = p.state(key)
    assert state["tasks"]["design"]["status"] == "Waiting"
    assert state["tasks"]["independent"]["status"] == "Passed"
    assert state["tasks"]["write"]["status"] == "Pending"
    p.run("cancel", key)
    print("Cancellation, pause, drift, model settings and evidence gates passed")
finally:
    p.close()
