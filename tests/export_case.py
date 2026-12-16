"""Acceptance fixture. Apply only the reviewed, byte-for-byte known fixture sources."""

import json
import subprocess
import sys

from e2e import Project

writer = """import csv
import io


def export(rows):
    out = io.StringIO()
    table = csv.writer(out, lineterminator='\\n')
    table.writerow(['heading'])
    for row in rows:
        if row['visible']:
            table.writerow([row['heading']])
    return out.getvalue()
"""
content = {
    "design": "# Export policy\n\nKeep the heading on empty results and return only visible records.\n",
    "write": writer,
    "assemble": """from writer import export


def download(rows, query):
    return export(row for row in rows if query in row['heading'])
""",
}
cases = """from download import download
rows = [
    dict(heading='red,green', visible=True),
    dict(heading='red,hidden', visible=False),
    dict(heading='blue', visible=True),
]
assert download([], 'x') == 'heading\\n'
assert download(rows, 'red') == 'heading\\n"red,green"\\n'
assert download(rows, 'blue') == 'heading\\nblue\\n'
assert download(rows, 'hidden') == 'heading\\n'
"""
paths = {"design": "policy.md", "write": "writer.py", "assemble": "download.py"}
jobs = [
    (
        "design",
        "Policy",
        "Define",
        "claude",
        [],
        ["policy.md"],
        "Specify the export policy",
    ),
    (
        "write",
        "Output",
        "Build",
        "codex",
        ["design"],
        ["writer.py"],
        "Write CSV rows and a heading",
    ),
    (
        "assemble",
        "Report",
        "Build",
        "claude",
        ["design"],
        ["download.py"],
        "Filter rows and provide a download",
    ),
    (
        "inspect",
        "Output",
        "Security",
        "codex",
        ["write"],
        ["writer.py"],
        "Review visibility of each row",
    ),
    (
        "audit",
        "Tests",
        "Review",
        "codex",
        ["inspect", "assemble"],
        ["writer.py", "download.py"],
        "Check filtering and headers",
    ),
    (
        "signoff",
        "Tests",
        "Conformance",
        "claude",
        ["audit"],
        ["writer.py", "download.py"],
        "Check the final contract",
    ),
]


def acceptance(architect):
    project = Project()
    try:
        sample = {
            "plan": "Keep the active filter and check row visibility before writing.",
            "risks": ["Unauthorized records"],
            "questions": [],
            "parts": [
                {
                    "id": name.lower(),
                    "name": name,
                    "slice": "Reporting",
                    "purpose": name + " for filtered CSV",
                }
                for name in ("Policy", "Output", "Report", "Tests")
            ],
            "edges": [
                dict(**{"from": a}, to=b, relation=label)
                for a, b, label in [
                    ("report", "output", "filtered rows"),
                    ("output", "report", "CSV"),
                    ("tests", "output", "verifies"),
                ]
            ],
            "jobs": [
                {
                    "id": key,
                    "part": part.lower(),
                    "role": role,
                    "cli": cli,
                    "task": task,
                    "writes": key in paths,
                    "paths": files,
                    "references": ["empty.csv"] if key in ["write", "assemble"] else [],
                    "needs": needs,
                    "outputs": [task],
                    "checks": [task],
                }
                for key, part, role, cli, needs, files, task in jobs
            ],
        }
        sample["jobs"][1]["cli"] = "claude"
        project.sample.write_text(json.dumps(sample))
        project.env["FIXTURE"] = "export-bad"
        source = project.base / "contents.json"
        project.env["EXPORT_CONTENT"] = str(source)
        source.write_text(
            json.dumps(
                dict(content, write=writer.replace("if row['visible']:", "if True:"))
            )
        )
        key = project.run("plan", architect, "Export filtered records as CSV").strip()
        project.run("decline", key)
        assert [json.loads(v)[1] for v in project.log.read_text().splitlines()] == [
            "plan"
        ]
        plan = json.loads(project.run("export", key))
        plan["proposal"]["jobs"][1]["cli"] = "codex"
        edit = project.base / "edit.json"
        edit.write_text(json.dumps(plan))
        project.run("revise", key, edit)
        project.approve(key)
        failed = project.state(key)
        assert (
            failed["phase"] == "Blocked"
            and "visibility" in failed["tasks"]["inspect"]["evidence"]
            # A failed review says what it reported and keeps its findings.
            and "reported not passed with 1 of 1" in failed["tasks"]["inspect"]["evidence"]
            and "Agent-reported checks: checked" in failed["tasks"]["inspect"]["evidence"]
        )
        assert (
            failed["tasks"]["inspect"]["source"] == failed["tasks"]["write"]["result"]
        )
        assert failed["tasks"]["signoff"]["turns"] == 0
        project.env["FIXTURE"] = "export-good"
        source.write_text(json.dumps(content))
        plan["proposal"]["jobs"][1]["task"] += (
            " Check visibility before emitting a row."
        )
        edit.write_text(json.dumps(plan))
        project.run("revise", key, edit)
        project.approve(key)
        r = project.state(key)
        assert r["revision"] == 3 and r["phase"] == "Ready", r["events"]
        assert r["tasks"]["signoff"]["source"] == r["integrated"]
        assert r["tasks"]["inspect"]["source"] == r["tasks"]["write"]["result"]
        assert r["messages"][0]["resolved"] and r["messages"][1]["request"][
            "artifacts"
        ] == ["empty.csv"]
        calls = project.log.read_text()
        project.run("recover", key)
        project.run("continue", key, ok=False)
        assert (
            calls == project.log.read_text()
            and project.state(key)["tasks"] == r["tasks"]
        )
        checkout = project.base / "review"
        project.git("clone", "-q", str(project.repo), str(checkout))
        patch = project.run("diff", key)
        for args in [("--check",), ("--index",)]:
            subprocess.run(
                ["git", "apply", *args, "-"],
                input=patch,
                text=True,
                check=True,
                cwd=checkout,
                env=project.env,
            )
        for job, path in paths.items():
            assert (checkout / path).read_bytes() == content[job].encode()
        # Isolated Python with an explicit fixture import directory.
        subprocess.run(
            [
                sys.executable,
                "-I",
                "-B",
                "-c",
                "import sys; sys.path.insert(0,'.')\n" + cases,
            ],
            cwd=checkout,
            env=project.env,
            check=True,
        )
        assert project.original == project.git("status", "--porcelain")
        assert not any((project.repo / file).exists() for file in paths.values())
        print(
            architect,
            "filtered export, failed review, exact patch and execution passed",
            flush=True,
        )
    finally:
        project.close()


if __name__ == "__main__":
    for cli in ["claude", "codex"]:
        acceptance(cli)
