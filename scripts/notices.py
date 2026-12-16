#!/usr/bin/env python3
"""Collect the verbatim license and notice files for the locked macOS build."""

import json
import pathlib
import subprocess

P = pathlib.Path
packages = json.loads(
    subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--locked",
            "--format-version",
            "1",
            "--filter-platform",
            "aarch64-apple-darwin",
        ]
    )
)["packages"]
notices = {}


def collect(title, body):
    notices.setdefault(body.strip(), []).append(title)


for package in sorted(packages, key=lambda p: p["name"]):
    if package["name"] == "archsh":
        continue
    base = P(package["manifest_path"]).parent
    files = [
        f
        for f in base.iterdir()
        if f.is_file()
        and f.name.lower().startswith(
            ("license", "licence", "copying", "notice", "copyright")
        )
    ]
    if package.get("license_file"):
        files.append(base / package["license_file"])
    assert files and all(f.is_file() for f in files), package["name"]
    for file in sorted(set(files)):
        collect(
            f"{package['name']} {package['version']} · {package['license']} · {file.name}",
            file.read_text(),
        )
collect(
    "Wondelai skills · Release It! and Tracer Bullets · MIT",
    P("demo/skills/LICENSE").read_text(),
)
palettes = sorted(P("docs/theme-licenses").glob("*.txt"))
assert len(palettes) == 10, "Missing theme license"
for path in palettes:
    source = (
        " · Folke Lemaitre · Apache-2.0" if path.stem == "tokyo-night" else " · MIT"
    )
    collect(
        f"Adapted terminal palette · {path.stem}{source} · colors mapped to UI roles and adjusted for contrast",
        path.read_text(),
    )
fonts = sorted(P("docs/font-licenses").glob("*.txt"))
assert {f.stem for f in fonts} == {
    "JetBrainsMono",
    "NerdFonts",
    "NerdFontIcons",
    "FiraCode",
    "IBMPlexMono",
    "CascadiaCode",
}, "Missing font license"
for path in fonts:
    collect(f"Bundled fonts · {path.stem}", path.read_text())
collect(
    "SQLite · bundled via libsqlite3-sys",
    "SQLite is in the public domain. See https://sqlite.org/copyright.html",
)
sysroot = P(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
for name in ["MIT.txt", "Apache-2.0.txt", "LLVM-exception.txt"]:
    f = sysroot / "share/doc/rust/licenses" / name
    if f.is_file():
        collect("Rust standard library · " + name, f.read_text())
with open("THIRD-PARTY-NOTICES.txt", "w") as f:
    print(
        "architecture.sh dependency notices\n\nAlternative licenses are reproduced as supplied. Each dependency retains its original terms.",
        file=f,
    )
    for body, headers in notices.items():
        print("\n" + "-" * 76 + "\n" + "\n".join(headers) + "\n\n" + body, file=f)
print(len(packages) - 1, "locked dependency packages reviewed")
