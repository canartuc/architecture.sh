"""Build release archives with stable ordering, permissions and anonymous metadata."""

import gzip
import sys
import tarfile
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


if __name__ == "__main__":
    _, kind, version, output, *args = sys.argv
    if kind == "binary":
        stage = Path(args[0])
        guide = stage / "README.md"
        repo = "https://github.com/canartuc/architecture.sh"
        guide.write_text(
            guide.read_text()
            .replace("](docs/", f"]({repo}/blob/v{version}/docs/")
            .replace("](demo/)", f"]({repo}/tree/v{version}/demo)")
        )
        archive(Path(output), stage, (Path(p.name) for p in stage.iterdir()))
    elif kind == "source":
        archive(Path(output), Path("."), sources())
    else:
        raise ValueError(f"Unexpected archive kind {kind}")
