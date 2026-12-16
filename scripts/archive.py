"""Build release archives with stable ordering, permissions and anonymous metadata."""

import gzip
import hashlib
import sys
import tarfile
import zipfile
from pathlib import Path


def archive(target, base, paths):
    with (
        target.open("wb") as out,
        gzip.GzipFile(fileobj=out, filename="", mode="wb", mtime=0) as compressed,
        tarfile.open(fileobj=compressed, mode="w", format=tarfile.PAX_FORMAT) as tar,
    ):
        for path in sorted(paths):
            entry = base / path
            if entry.is_symlink() or not entry.is_file():
                raise ValueError(f"Expected a regular release file at {entry}")
            info = tarfile.TarInfo(path.as_posix())
            info.size = entry.stat().st_size
            info.mode = 0o755 if entry.stat().st_mode & 0o100 else 0o644
            with entry.open("rb") as source:
                tar.addfile(info, source)


def sources():
    for path in [
        ".gitignore",
        "Cargo.lock",
        "Cargo.toml",
        "DESIGN.md",
        "ENTERPRISE.md",
        "LICENSE",
        "README.md",
        "THIRD-PARTY-NOTICES.txt",
        "install.sh",
    ]:
        yield Path(path)
    for tree in (
        ".github",
        "assets",
        "demo",
        "docs",
        "examples",
        "scripts",
        "src",
        "templates",
        "tests",
    ):
        for path in Path(tree).rglob("*"):
            if set(path.parts) & {"__pycache__", ".DS_Store", ".ruff_cache", ".git"}:
                continue
            if path.is_symlink() or not path.is_dir():
                yield path


def offline(target, version, binary):
    """Keep the installer next to the exact archive it verifies, even offline."""
    guide = f"""architecture.sh v{version} for Apple Silicon Macs

Open Terminal in this extracted folder and run

    shasum -a 256 -c SHA256SUMS
    less install.sh
    sh install.sh
    "$HOME/.local/bin/archsh" demo --question

Press Enter to answer the question, type your reply and press Enter again.
Ctrl+P opens the command palette. Search for font, theme or gallery.
Press q to leave the demo.

JetBrains Mono Nerd Font and six other families are inside the executable.
Apple Terminal can use the current tab temporarily. In other terminals,
choose Change font, press i and confirm to install for your user, then
select JetBrainsMono Nerd Font in the terminal profile.

The demo works offline. Running a live plan requires Git and a signed-in
Claude Code or Codex CLI. To remove the app, run sh install.sh --uninstall.
History and fonts you explicitly installed stay on your machine.
"""
    files = {
        "INSTALL.txt": guide.encode(),
        "LICENSE": Path("LICENSE").read_bytes(),
        "install.sh": (binary.parent / "install.sh").read_bytes(),
        binary.name: binary.read_bytes(),
    }
    files["SHA256SUMS"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n"
        for name, data in sorted(files.items())
    ).encode()
    with zipfile.ZipFile(target, "w") as archive_file:
        for name, data in sorted(files.items()):
            entry = zipfile.ZipInfo(f"archsh-v{version}/{name}")
            entry.create_system = 3
            entry.external_attr = (0o100755 if name == "install.sh" else 0o100644) << 16
            archive_file.writestr(entry, data)


if __name__ == "__main__":
    _, kind, version, output, *args = sys.argv
    if kind == "binary":
        stage = Path(args[0])
        guide = stage / "README.md"
        repo = "https://github.com/canartuc/architecture.sh"
        guide.write_text(
            guide.read_text()
            .replace("](docs/screenshots/", f"]({repo}/raw/v{version}/docs/screenshots/")
            .replace("](docs/", f"]({repo}/blob/v{version}/docs/")
            .replace("](demo/)", f"]({repo}/tree/v{version}/demo)")
        )
        archive(Path(output), stage, (Path(p.name) for p in stage.iterdir()))
    elif kind == "source":
        archive(Path(output), Path("."), sources())
    elif kind == "offline":
        offline(Path(output), version, Path(args[0]))
    else:
        raise ValueError(f"Unexpected archive kind {kind}")
