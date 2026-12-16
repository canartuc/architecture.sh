#!/usr/bin/env python3
"""Strict deterministic subprocess fixture for both provider protocols."""

import json
import os
import pathlib
import subprocess
import sys
import time

P = pathlib.Path
args = sys.argv[1:]
cli = P(sys.argv[0]).name
case = os.environ.get("FIXTURE", "")


def emit(obj):
    print(json.dumps(obj), flush=True)


def finish(obj):
    emit(obj)
    sys.exit(0)


if "--version" in args:
    print(cli + " fixture " + ("2" if case == "upgrade" else "1"))
    sys.exit()
if "--help" in args and case == "nohelp":
    sys.exit(1)
if "--help" in args and case == "old":
    print("old")
    sys.exit()
if "--help" in args:
    print(
        "--print --json-schema --restricted --strict-mcp-config --tools --disable-slash-commands --permission-mode plan --output-schema --ignore-user-config --sandbox read-only --json"
    )
    sys.exit()
if args == ["login", "status"] and case == "api":
    print("API key")
    sys.exit()
if args == ["login", "status"]:
    print("Logged in using ChatGPT")
    sys.exit()
if args[:2] == ["auth", "status"]:
    finish({"loggedIn": True, "authMethod": "claude.ai", "apiProvider": "firstParty"})
if args[0] == "app-server":
    for line in sys.stdin:
        data = json.loads(line)
        if "id" not in data:
            continue
        emit(
            {
                "id": data["id"],
                "result": {
                    "nextCursor": "more" if case == "paginate" else None,
                    "data": [
                        {},
                        {
                            "id": "codex-test",
                            "supportedReasoningEfforts": [{"reasoningEffort": "xhigh"}],
                        },
                    ],
                },
            }
        )
    sys.exit()
if "--input-format" in args:
    finish(
        {
            "type": "control_response",
            "response": {
                "response": {
                    "models": [
                        {
                            "value": "claude-test",
                            "supportedEffortLevels": ["high", "max"],
                        }
                    ]
                }
            },
        }
    )
if args[0] == "resume" or "--resume" in args:
    print("resumed fixture")
    sys.exit(1 if case == "resume-fail" else 0)
payload = json.load(sys.stdin)
mode = payload["mode"]
if cli == "codex":
    assert (
        args[args.index("--sandbox") + 1] == "read-only"
        and "--ignore-user-config" in args
    )
    spec = json.loads(P(args[args.index("--output-schema") + 1]).read_text())
else:
    assert (
        "--restricted" in args
        and "--strict-mcp-config" in args
        and args[args.index("--tools") + 1] == ""
    )
    spec = json.loads(args[args.index("--json-schema") + 1])
assert spec["additionalProperties"] == False
assert '"uint64"' not in json.dumps(spec) and '"minimum"' not in json.dumps(spec)
job = payload.get("assignment", {}).get("id", "")
log = P(os.environ["FAKE_LOG"])
with log.open("a") as f:
    f.write(json.dumps([cli, mode, job, payload.get("source", ""), time.time()]) + "\n")
if case == "authfail":
    sys.stderr.write("login")
    sys.exit(1)
if case == "otherfail":
    sys.exit(1)
if case == "slowplan":
    time.sleep(10)
if case == "move-while-planning":
    deadline = time.monotonic() + 15
    while not (log.parent / "moved").exists():
        assert time.monotonic() < deadline
        time.sleep(0.05)
if case == "quota":
    sys.stderr.write("quota api_key=never_leak")
    sys.exit(1)
if case == "bad":
    print("broken")
    sys.exit()
if case == "flood":
    print("X" * 5000000)
    sys.exit()
if mode == "plan":
    assert not os.environ.get("ARCHSH_MESSAGE_SOCKET")
    result = json.loads(P(os.environ["ARCHSH_SAMPLE"]).read_text())
    if case == "single":
        result["jobs"] = result["jobs"][:1]
        result["parts"] = result["parts"][:1]
        result["edges"] = []
    if case == "cycle":
        result["jobs"][0]["needs"] = ["audit"]
    if case == "partial":
        result.pop("plan")
    if case == "questions":
        result["questions"] = ["Which base?"]
    if case == "reverse":
        for j in result["jobs"]:
            j["cli"] = "codex" if j["cli"] == "claude" else "claude"
    if case == "same":
        for j in result["jobs"]:
            j["cli"] = "codex"
elif mode == "coordinate":
    if case in ["pause-during", "newhead"]:
        time.sleep(2)
    result = {
        "actions": [
            {
                "kind": "dispatch",
                "assignment": k,
                "reason": "All prerequisites verified",
            }
            for k in payload["ready"][:2]
        ]
        or [
            {
                "kind": "summarize",
                "assignment": "architect",
                "reason": "Ready for human review",
            }
        ],
        "messages": [],
        "resolve": [],
    }
    if case == "malicious":
        result["actions"][0]["assignment"] = "signoff"
    if case == "hold":
        result["actions"] = [
            {"kind": "hold", "assignment": "architect", "reason": "Needs decision"}
        ]
    if case == "lead-asks" and not payload["discussion"]:
        result.update(
            actions=[],
            messages=[
                {
                    "key": "decision",
                    "kind": "question",
                    "body": "Which base?",
                    "required": "base",
                    "to": "human",
                    "reply_to": 0,
                    "artifacts": [],
                }
            ],
        )
    elif case == "lead-asks" and payload["inbox"]:
        assert payload["inbox"][0]["request"]["body"] == "main"
        result["resolve"] = [1]
    if case == "escalate" and len(payload["discussion"]) == 1:
        assert payload["discussion"][0]["escalated"] == 1
        result["actions"] = []
    if case == "ask-lead" and payload["inbox"]:
        assert payload["inbox"][0]["from"] == "design"
        result.update(
            actions=[],
            messages=[
                {
                    "key": "answer",
                    "kind": "answer",
                    "to": "design",
                    "body": "main",
                    "required": "",
                    "reply_to": 1,
                    "artifacts": [],
                }
            ],
        )
elif mode == "work":
    assert payload["assignment"]["cli"] == cli
    assert len(payload["skills"]) == 2
    checks = payload["assignment"]["checks"]
    result = {
        "passed": True,
        "evidence": "Fixture checked " + job,
        "checks": ["checked " + c for c in checks],
        "edits": [],
        "messages": [],
        "resolve": [],
        "waiting": False,
    }
    if payload["assignment"]["writes"]:
        result["edits"] = [
            {"path": payload["assignment"]["paths"][0], "content": "# " + job + "\n"}
        ]
    if case.startswith("export-"):
        source = json.loads(P(os.environ["EXPORT_CONTENT"]).read_text())
        if payload["assignment"]["writes"]:
            result["edits"][0]["content"] = source[job]
        if job == "inspect":
            assert payload["files"]["writer.py"] == source["write"] and cli == "codex"
            if "if row['visible']" not in source["write"]:
                result.update(
                    passed=False, evidence="Writer omitted the visibility check"
                )
        if job in ("audit", "signoff"):
            assert payload["files"]["writer.py"] == source["write"]
            assert payload["files"]["download.py"] == source["assemble"]
    elif job == "audit":
        assert "SUMMARY.md" in payload["files"] and "REVIEW.md" in payload["files"]
        if case == "fail":
            result.update(passed=False, evidence="Access gate refused")
    elif job == "inspect":
        assert "SUMMARY.md" in payload["files"]
    if job == "design" and case == "scope":
        result["edits"][0]["path"] = "../escape"
    if job == "design" and case == "sleep":
        time.sleep(2)
    if job == "design" and case == "badwait":
        result["waiting"] = True
    if job == "design" and case == "sensitive":
        result["evidence"] = "secret=hidden"
    if (
        job == "design"
        and case in ["ask", "escalate", "ask-lead"]
        and not payload["inbox"]
    ):
        recipient = {"ask": "human", "escalate": "signoff", "ask-lead": "architect"}[
            case
        ]
        result.update(
            waiting=True,
            edits=[],
            messages=[
                {
                    "key": "human1",
                    "kind": "question",
                    "body": "Which base?",
                    "required": "base",
                    "to": recipient,
                    "reply_to": 0,
                    "artifacts": [],
                }
            ],
        )
    if job == "design" and case in ["ask", "escalate", "ask-lead"] and payload["inbox"]:
        assert any(
            m["request"]["body"] == "main" and m["request"]["kind"] == "answer"
            for m in payload["inbox"]
        )
        result["resolve"] = [1]
    if job in ["write", "assemble"] and case in [
        "direct",
        "reverse",
        "same",
        "export-good",
    ]:

        def rpc(name, arguments):
            req = {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": name, "arguments": arguments},
            }
            notification = json.dumps(
                {"jsonrpc": "2.0", "method": "notifications/initialized"}
            )
            out = subprocess.check_output(
                [
                    os.environ["ARCHSH_EXE"],
                    "bridge",
                    os.environ["ARCHSH_MESSAGE_SOCKET"],
                ],
                input=(notification + "\n" + json.dumps(req) + "\n").encode(),
            )
            return json.loads(json.loads(out)["result"]["content"][0]["text"])

        if job == "assemble" and not payload["inbox"]:
            req = {
                "key": "headers",
                "kind": "question",
                "to": "write",
                "body": "Should empty exports include headers?",
                "required": "yes/no",
                "reply_to": 0,
                "artifacts": [],
            }
            assert rpc("send", req) == rpc("send", req)
            result.update(waiting=True, edits=[])
        elif job == "write":
            for _ in range(60):
                inbox = rpc("inbox", {})
                if inbox:
                    break
                time.sleep(0.05)
            assert inbox[0]["from"] == "assemble"
            rpc("acknowledge", {"id": 1})
            rpc(
                "reply",
                {
                    "key": "response",
                    "kind": "answer",
                    "to": "assemble",
                    "body": "Yes. See empty.csv.",
                    "required": "",
                    "reply_to": 1,
                    "artifacts": ["empty.csv"],
                },
            )
        else:
            assert payload["inbox"][0]["request"]["body"] == "Yes. See empty.csv."
            result["resolve"] = [1]
else:
    raise AssertionError(mode)
if cli == "claude":
    finish(
        {
            "structured_output": result,
            "session_id": "claude-1",
            "modelUsage": {"claude-test": {}},
            "usage": {"input_tokens": 2, "output_tokens": 1},
        }
    )
emit({"type": "thread.started", "thread_id": "codex-1"})
P(args[args.index("--output-last-message") + 1]).write_text(json.dumps(result))
emit({"type": "turn.completed", "usage": {"input_tokens": 2, "output_tokens": 1}})
