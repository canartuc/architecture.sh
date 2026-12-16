"""Synchronize control requests against fake provider events and check durable state."""

import json
import threading
import time
from concurrent.futures import ThreadPoolExecutor

from e2e import Project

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
    for case in ["badwait", "sensitive", "pause-during", "sleep", "newhead"]:
        p.env["FIXTURE"] = case
        p.log.write_text("")
        key = p.run("plan", "claude", "Control").strip()
        if case in ["badwait", "sensitive"]:
            p.approve(key)
            assert p.state(key)["phase"] == "Blocked"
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
