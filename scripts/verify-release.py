"""Install an existing build in isolation and verify the installed executable."""

import argparse
import hashlib
import os
import pathlib
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parents[1]
dist = root / "dist"
install = dist / "install.sh"
version = next(
    s.split("=", 1)[1]
    for s in install.read_text().splitlines()
    if s.startswith("version=")
)
name = f"archsh-v{version}-aarch64-apple-darwin.tar.gz"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument(
    "--published",
    action="store_true",
    help="Download and compare the public release against dist",
)
parser.add_argument(
    "--acceptance",
    action="store_true",
    help="Run the installed app through fixture CLI and terminal tests",
)
options = parser.parse_args()


def download(url, output):
    subprocess.run(
        [
            "curl",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--fail",
            "--show-error",
            "--silent",
            "--location",
            "--retry",
            "3",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            url,
            "-o",
            output,
        ],
        check=True,
    )


with tempfile.TemporaryDirectory(prefix="archsh verify ") as work:
    private = pathlib.Path(work).resolve()
    prefix = private / "personal tools"
    app = prefix / "bin/archsh"
    project_home = private / "state"
    env = dict(os.environ, ARCHSH_HOME=str(project_home), ARCHSH_PREFIX=str(prefix))
    args = ["sh", str(install), "--archive", str(dist / name)]
    if options.published:
        base = (
            f"https://github.com/canartuc/architecture.sh/releases/download/v{version}"
        )
        download(f"{base}/SHA256SUMS", private / "SHA256SUMS")
        assert (private / "SHA256SUMS").read_bytes() == (
            dist / "SHA256SUMS"
        ).read_bytes()
        manifest = (dist / "SHA256SUMS").read_text().splitlines()
        for row in manifest:
            expected, path = row.split()
            assert path == pathlib.Path(path).name
            download(f"{base}/{path}", private / path)
            assert hashlib.sha256((private / path).read_bytes()).hexdigest() == expected
        install = private / "install.sh"
        assert install.read_bytes() == (root / "install.sh").read_bytes()
        args = ["sh", str(install)]
    subprocess.run(args, cwd=private, env=env, check=True)
    try:
        assert (
            subprocess.check_output([app, "--version"], env=env, text=True).strip()
            == f"archsh {version}"
        )
        assert (
            subprocess.check_output([app, "--license"], env=env)
            == (root / "LICENSE").read_bytes()
        )
        assert app.read_bytes() == (root / "target/release/archsh").read_bytes()
        subprocess.run(["codesign", "--verify", "--strict", app], env=env, check=True)
        if options.acceptance:
            env["ARCHSH_EXE"] = str(app)
            for test in (
                "e2e.py",
                "export_case.py",
                "terminal.py",
                "commands.py",
                "transitions.py",
            ):
                subprocess.run(
                    [sys.executable, root / "tests" / test],
                    cwd=private,
                    env=env,
                    check=True,
                )
    finally:
        subprocess.run(["sh", install, "--uninstall"], cwd=private, env=env, check=True)
    assert not app.exists() and not app.is_symlink()
print("Release verification passed")
