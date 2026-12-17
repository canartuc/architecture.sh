#!/usr/bin/env python3
"""Exercise the actual release in temporary prefixes without touching shell profiles."""

import hashlib
import os
import pathlib
import re
import subprocess
import tarfile
import tempfile
import zipfile

P = pathlib.Path
root = P(__file__).resolve().parents[1]
dist = root / "dist"
version = re.search(r"^version=(.+)", (dist / "install.sh").read_text(), re.MULTILINE)[
    1
]
binary = dist / f"archsh-v{version}-aarch64-apple-darwin.tar.gz"
src = dist / f"archsh-v{version}-source.tar.gz"
offline = dist / f"archsh-v{version}-aarch64-apple-darwin-offline.zip"
hits = set()
trace = re.compile(r"^\++archsh-line-(\d+): ", re.MULTILINE)
with tempfile.TemporaryDirectory() as temp:
    prefix = P(temp) / "custom path"
    app = prefix / "bin/archsh"

    standalone = P(temp) / "standalone installer.sh"
    standalone.write_bytes((dist / "install.sh").read_bytes())

    def install(*extra, ok=True, env=None, script=standalone, piped=False):
        # The README line pipes the installer into sh, so it is no file there.
        source = ["-s", "--"] if piped else [script]
        with open(script if piped else os.devnull) as stdin:
            result = subprocess.run(
                ["/bin/sh", "-x", *source, "--prefix", prefix, *extra],
                check=False,
                capture_output=True,
                text=True,
                cwd=temp,
                stdin=stdin,
                env=dict(env or os.environ, PS4="+archsh-line-$LINENO: "),
            )
        hits.update(int(number) for number in trace.findall(result.stderr))
        assert (result.returncode == 0) == ok, (result.stdout, result.stderr)
        return result.stdout + "\n".join(
            line for line in result.stderr.splitlines() if not trace.match(line)
        )

    install("--help")
    install("--bogus", ok=False)
    install("--archive", ok=False)
    assert "missing archive" in install("--archive", "", ok=False)
    install("--prefix", ok=False)
    assert "dedicated prefix" in install("--prefix", "", ok=False)
    # No home directory is needed once a prefix is given.
    install("--help", env={"PATH": os.environ["PATH"]})
    install("--prefix", "relative", ok=False)
    install("--prefix", "/", ok=False)
    install("--prefix", str(prefix) + "/../outside", ok=False)
    install("--uninstall", "--archive", binary, ok=False)
    with zipfile.ZipFile(offline) as package:
        assert set(package.namelist()) == {
            f"archsh-v{version}/{name}"
            for name in (
                "INSTALL.txt",
                "LICENSE",
                "install.sh",
                binary.name,
                "SHA256SUMS",
            )
        }
        package.extractall(temp)
    folder = P(temp) / f"archsh-v{version}"
    subprocess.run(["shasum", "-a", "256", "-c", "SHA256SUMS"], cwd=folder, check=True)
    assert (folder / "install.sh").read_bytes() == standalone.read_bytes()
    assert (folder / binary.name).read_bytes() == binary.read_bytes()
    install(script=folder / "install.sh")
    assert app.is_symlink()
    install("--prefix", str(prefix) + "/", "--archive", binary)
    assert app.is_symlink()
    assert (
        subprocess.check_output([app, "--license"]) == (root / "LICENSE").read_bytes()
    )
    install("--archive", binary)
    original = app.read_bytes()
    install(script=dist / "install.sh")
    install(script=root / "install.sh")
    assert app.read_bytes() == original
    # Follow INSTALL.txt in a fresh home without the developer's PATH or preferences.
    profile = P(temp) / "new machine"
    profile.mkdir()
    blocked = P(temp) / "blocked tools"
    blocked.mkdir()
    for tool in ("brew", "curl", "wget", "git", "cargo", "claude", "codex"):
        stub = blocked / tool
        stub.write_text('#!/bin/sh\necho "$0" >> "$HOME/attempted"\nexit 85\n')
        stub.chmod(0o755)
    # A new Mac has zsh as the login shell. Without SHELL here, sh takes the
    # login shell of the account that runs the test, and the profile name in
    # the next step follows it.
    child_env = {
        "HOME": str(profile),
        "PATH": f"{blocked}:/usr/bin:/bin:/usr/sbin:/sbin",
        "SHELL": "/bin/zsh",
    }

    def offline_command(*args):
        return subprocess.check_output(
            args, env=child_env, text=True, cwd=folder, timeout=30
        )

    # The installer says what to run next and changes no shell profile.
    said = offline_command("sh", "install.sh")
    folder_on_path = f'{profile}/.local/bin:$PATH"'
    assert said == (
        f"==> Installed archsh {version}\n"
        "==> Next step\n"
        "Put archsh on your PATH. Run these two lines:\n"
        f"    echo 'export PATH=\"{folder_on_path}' >> ~/.zprofile\n"
        f'    export PATH="{folder_on_path}\n'
        "==> Try the offline sample\n"
        "    archsh demo --question\n"
    ), said
    fresh_app = profile / ".local/bin/archsh"
    assert fresh_app.read_bytes() == original
    assert "JetBrains Mono Nerd Font" in offline_command(fresh_app, "font")
    assert not (profile / "Library/Fonts").exists()
    offline_command(fresh_app, "font", "install")
    assert offline_command("sh", "install.sh", "--uninstall") == (
        f"==> Removed archsh {version}\n"
        "Your project history stays in ~/Library/Application Support/architecture.sh\n"
    )
    assert not fresh_app.exists() and not fresh_app.is_symlink()
    assert not (profile / "attempted").exists()
    for name in (".zshrc", ".zprofile", ".bash_profile", ".profile"):
        assert not (profile / name).exists()
    for face in ("Regular", "Bold"):
        name = f"JetBrainsMonoNerdFont-{face}.ttf"
        assert (profile / "Library/Fonts" / name).read_bytes() == (
            root / "assets/fonts" / name
        ).read_bytes()
    on_path = dict(os.environ, PATH=str(app.parent) + ":" + os.environ["PATH"])
    said = install("--archive", binary, env=on_path)
    assert "    archsh demo --question\n" in said and "Next step" not in said
    # A bash user gets the profile that bash reads.
    bash = dict(os.environ, PATH="/usr/bin:/bin", SHELL="/bin/bash")
    assert ">> ~/.bash_profile\n" in install("--archive", binary, env=bash)
    # A folder name that needs other quoting is shown, with no line to paste.
    odd = P(temp) / "it's"
    said = install("--prefix", odd, "--archive", binary)
    assert f"Add this folder to your PATH:\n    {odd}/bin\n" in said
    assert "export PATH" not in said
    install("--prefix", odd, "--uninstall")
    assert not (odd / "bin/archsh").is_symlink()
    directory = P(os.readlink(app)).parent
    guide = (directory / "README.md").read_text()
    assert "](docs/" not in guide and "](demo/)" not in guide
    assert f"/blob/v{directory.name}/docs/workflow.md" in guide
    # A picture must load as an image, not as a page about the image.
    assert f"](https://github.com/canartuc/architecture.sh/raw/v{directory.name}/docs/screenshots/map.png)" in guide
    assert "/blob/v" + directory.name + "/docs/screenshots/" not in guide
    assert (
        "The Rust Standard Library" in (directory / "RUST-STD-NOTICES.html").read_text()
    )
    marker = directory / ".archsh-install"
    saved = marker.read_bytes()
    for content in ("unknown\n", "abc123\n", ""):
        marker.write_text(content)
        assert "unrecognized build" in install("--uninstall", ok=False)
        install("--archive", binary, ok=False)
        assert app.read_bytes() == original
    # Another build of this version blocks the install. The same installer
    # removes it, so the user is never left without a way forward.
    marker.write_text("0" * 64 + "\n")
    assert "--uninstall first" in install("--archive", binary, ok=False)
    install("--uninstall")
    assert not app.is_symlink() and not directory.exists()
    install("--archive", binary)
    assert app.read_bytes() == original and marker.read_bytes() == saved
    # A browser download is quarantined. Nothing installed may inherit the
    # mark, or macOS refuses to run the binary. The flags say "approved", so
    # even a regression here cannot raise a system dialog.
    downloaded = P(temp) / "downloads" / binary.name
    downloaded.parent.mkdir()
    downloaded.write_bytes(binary.read_bytes())
    subprocess.run(
        ["xattr", "-w", "com.apple.quarantine", "00c1;00000000;Safari;", downloaded],
        check=True,
    )
    browser = P(temp) / "from browser"
    install("--prefix", browser, "--archive", downloaded)
    installed = list((browser / "lib/archsh" / version).iterdir())
    assert len(installed) == 7
    for item in installed:
        marks = subprocess.check_output(["xattr", item], text=True)
        assert "com.apple.quarantine" not in marks, item
    install("--prefix", browser, "--uninstall")
    invalid = P(temp) / "bad.tar.gz"
    invalid.write_bytes(b"wrong")
    assert "mismatch" in install("--archive", invalid, ok=False)
    sibling = standalone.parent / binary.name
    sibling.write_bytes(b"corrupt")
    assert "mismatch" in install(ok=False)
    install("--archive", binary)
    sibling.unlink()
    assert app.read_bytes() == original
    install("--uninstall")
    assert not app.exists() and not app.is_symlink()
    install("--uninstall")
    destination = prefix / "lib/archsh"
    destination.rename(prefix / "preserved")
    destination.symlink_to(prefix / "preserved", target_is_directory=True)
    install("--archive", binary, ok=False)
    install("--uninstall", ok=False)
    destination.unlink()
    (prefix / "preserved").rename(destination)
    app.write_text("other program")
    install("--archive", binary, ok=False)
    assert app.read_text() == "other program"
    app.unlink()
    app.symlink_to("/bin/sh")
    install("--uninstall", ok=False)
    assert os.readlink(app) == "/bin/sh"
    app.unlink()
    app.symlink_to(directory.parent / "unknown" / "archsh")
    install("--archive", binary, ok=False)
    app.unlink()
    # Verify a managed upgrade changes only the link and preserves older files.
    older = directory.parent / "0.0.9"
    older.mkdir()
    (older / "archsh").write_text("legacy")
    (older / ".archsh-install").write_text("legacy")
    app.symlink_to(older / "archsh")
    tools = P(temp) / "tools"
    tools.mkdir()
    curl = tools / "curl"
    curl.write_text("""#!/bin/sh
set -eu
while [ "$#" -gt 0 ]; do
 case "$1" in
    https://github.com/canartuc/architecture.sh/releases/download/v*/archsh-v*-aarch64-apple-darwin.tar.gz) found=true ;;
    -o) [ "$found" = true ]; cp "$ARCHIVE" "$2"; exit 0 ;;
 esac
 shift
done
exit 2
""")
    curl.chmod(0o755)
    env = dict(
        os.environ, PATH=str(tools) + ":" + os.environ["PATH"], ARCHIVE=str(binary)
    )
    install(env=dict(env, ARCHIVE=str(invalid)), ok=False)
    assert app.read_text() == "legacy"
    signature = tools / "codesign"
    signature.write_text("#!/bin/sh\nexit 1\n")
    signature.chmod(0o755)
    assert "signature check failed" in install(env=env, ok=False)
    assert app.read_text() == "legacy"
    signature.unlink()
    install(env=env)
    assert app.read_bytes() == original and (older / "archsh").read_text() == "legacy"
    assert not list(directory.parent.glob(".install.*"))
    # One uninstall removes each version that an installer put here, also a
    # version that this installer does not carry. The folder with no checksum
    # mark stays.
    second = directory.parent / "0.0.8"
    second.mkdir()
    (second / "archsh").write_text("earlier build")
    (second / ".archsh-install").write_text("1" * 64 + "\n")
    said = install("--uninstall")
    assert f"==> Removed archsh 0.0.8\n==> Removed archsh {version}\n" in said
    assert not second.exists() and not directory.exists() and not app.is_symlink()
    assert (older / "archsh").read_text() == "legacy"
    assert f"archsh is not installed in {prefix}\n" in install("--uninstall")
    second.mkdir()
    (second / "archsh").write_text("earlier build")
    (second / ".archsh-install").write_text("1" * 64 + "\n")
    app.symlink_to(second / "archsh")
    assert "==> Removed archsh 0.0.8\n" in install("--uninstall")
    assert not second.exists() and not app.is_symlink()
    # Pasted from the README, the installer comes from a pipe. It downloads
    # its archive and ignores a file of that name in the current folder.
    sibling.write_bytes(b"corrupt")
    said = install(env=env, piped=True)
    sibling.unlink()
    assert said.startswith(
        f"==> Downloading archsh {version}\n==> Installed archsh {version}\n"
    ), said
    assert app.read_bytes() == original
    assert f"==> Removed archsh {version}\n" in install("--uninstall", piped=True)
    assert not app.is_symlink()
    assert (older / "archsh").read_text() == "legacy"
    uname = tools / "uname"
    uname.write_text(
        '#!/bin/sh\nif [ "$1" = -s ]; then echo Darwin; else echo x86_64; fi\n'
    )
    uname.chmod(0o755)
    assert "Apple Silicon" in install(env=env, ok=False)
    uname.write_text("#!/bin/sh\necho Linux\n")
    assert "macOS" in install(env=env, ok=False)
    for name in ["LICENSE", "ENTERPRISE.md", "THIRD-PARTY-NOTICES.txt"]:
        for archive in (binary, src):
            with tarfile.open(archive) as tar:
                assert tar.extractfile(name).read() == (root / name).read_bytes()
    notices = (root / "THIRD-PARTY-NOTICES.txt").read_text()
    for palette in (root / "docs/theme-licenses").glob("*.txt"):
        assert palette.read_text().strip() in notices
    for font in (root / "docs/font-licenses").glob("*.txt"):
        assert font.read_text().strip() in notices
    for entry in (dist / "SHA256SUMS").read_text().splitlines():
        sha, path = entry.split()
        assert hashlib.sha256((dist / path).read_bytes()).hexdigest() == sha
    for package in (src, binary):
        with tarfile.open(package) as tar:
            assert tar.getnames() == sorted(set(tar.getnames()), key=P)
            for item in tar.getmembers():
                assert item.isfile() and item.mtime == item.uid == item.gid == 0
                assert not item.uname and not item.gname
                assert item.mode == (
                    0o755
                    if item.name == "archsh"
                    or (package == src and (root / item.name).stat().st_mode & 0o100)
                    else 0o644
                )
    with tarfile.open(src) as tar:
        assert {
            "scripts/package.sh",
            "scripts/archive.py",
            "scripts/coverage.sh",
            "src/main.rs",
            "src/ui/terminal.js",
            "assets/fonts/JetBrainsMonoNerdFont-Regular.ttf",
            "assets/fonts/JetBrainsMonoNerdFont-Bold.ttf",
            "docs/terminal/themes.html",
            "Cargo.lock",
            "demo/skills/LICENSE",
            ".github/workflows/check.yml",
        } <= set(tar.getnames())
        for item in tar.getmembers():
            path = P(item.name)
            assert not path.is_absolute() and ".." not in path.parts
            assert not {
                "target",
                "dist",
                ".git",
                "__pycache__",
                "CODEX-PROMPT.md",
            } & set(path.parts)
            if item.isfile():
                assert tar.extractfile(item).read() == (root / path).read_bytes(), path

# macOS /bin/sh reports each expanded command at the first physical line.
# Count command starts, including shell tests. A hit does not imply both arms
# of a compound command or every outcome of a conditional have been tested.
script = (dist / "install.sh").read_text().splitlines()
expected = {
    i
    for i, line in enumerate(script, 1)
    if line.strip()
    and not line.lstrip().startswith("#")
    and line.strip() not in {"fi", "done", "esac", "else", "}"}
    and not line.rstrip().endswith("() {")
    and not (i > 1 and script[i - 2].endswith("\\"))
}
assert expected <= hits, f"Unexercised installer lines: {sorted(expected - hits)}"
print(f"Installer command lines {len(hits & expected)}/{len(expected)}")
print(
    "Install, upgrade, tamper rejection, conflict protection, removal and notices passed"
)
