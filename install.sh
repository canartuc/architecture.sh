#!/bin/sh
# architecture.sh · per-user Apple Silicon installer
set -eu
umask 022
version=0.3.0
sha256=b683f67a895cee572953efe0c3e8689fb375acf6483a47c70d18fe82909abe83
prefix=${ARCHSH_PREFIX:-${HOME:+$HOME/.local}}
archive=
mode=install
fail() { printf '%s\n' "archsh: $*" >&2; exit 1; }
while [ "$#" -gt 0 ]; do
    case "$1" in
        --prefix) [ "$#" -ge 2 ] || fail 'missing prefix'; prefix=$2; shift 2 ;;
        --archive) [ "$#" -ge 2 ] && [ -n "$2" ] || fail 'missing archive'; archive=$2; shift 2 ;;
        --uninstall) mode=uninstall; shift ;;
        --help|-h) echo 'sh install.sh [--prefix DIR] [--archive FILE] [--uninstall]'; exit 0 ;;
        *) fail "unknown option $1" ;;
    esac
done
while [ "$prefix" != / ] && [ "$prefix" != "${prefix%/}" ]; do prefix=${prefix%/}; done
case "$prefix" in /|'') fail 'choose a dedicated prefix' ;; /*) ;; *) fail 'prefix must be absolute' ;; esac
case "$prefix/" in */../*|*/./*|*//*) fail 'use a normalized absolute prefix' ;; esac
bindir="$prefix/bin"
base="$prefix/lib/archsh"
dest="$base/$version"
link="$bindir/archsh"
files='archsh LICENSE ENTERPRISE.md THIRD-PARTY-NOTICES.txt RUST-STD-NOTICES.html README.md'
[ ! -L "$base" ] || fail "refusing to use a symlink at $base"
if [ -e "$link" ] || [ -L "$link" ]; then
    [ -L "$link" ] || fail "refusing to overwrite $link"
    target=$(readlink "$link")
    case "$target" in "$base"/*/archsh) ;; *) fail "unmanaged link at $link" ;; esac
    old=${target%/archsh}
    case "${old##*/}" in ''|*[!0-9.]*|.|..) fail "unmanaged link at $link" ;; esac
    [ "${old%/*}" = "$base" ] && [ ! -L "$old" ] && [ -f "$old/.archsh-install" ] || fail "unmanaged link at $link"
fi
# An installer of this project marks each build with the checksum of its archive.
ours() {
    [ -d "$1" ] && [ ! -L "$1" ] && [ ! -L "$1/.archsh-install" ] && [ -f "$1/.archsh-install" ] || return 1
    mark=$(cat "$1/.archsh-install")
    case "$mark" in *[!0-9a-f]*) return 1 ;; esac
    [ "${#mark}" -eq 64 ]
}
if [ "$mode" = uninstall ]; then
    [ -z "$archive" ] || fail 'choose either --archive or --uninstall'
    if [ -e "$dest" ] || [ -L "$dest" ]; then ours "$dest" || fail "unrecognized build at $dest"; fi
    # One command removes every installed version, whatever version this
    # installer has. A directory without the mark is left alone.
    found=
    for build in "$base"/*; do
        ours "$build" || continue
        if [ -L "$link" ] && [ "$(readlink "$link")" = "$build/archsh" ]; then unlink "$link"; fi
        for file in $files .archsh-install; do
            if [ -f "$build/$file" ]; then unlink "$build/$file"; fi
        done
        rmdir "$build" 2>/dev/null || :
        echo "==> Removed archsh ${build##*/}"
        found=yes
    done
    [ -n "$found" ] || echo "archsh is not installed in $prefix"
    echo 'Your project history stays in ~/Library/Application Support/architecture.sh'
    exit 0
fi
[ "$(uname -s)" = Darwin ] || fail 'this release is for macOS'
[ "$(uname -m)" = arm64 ] || fail 'run in a native Apple Silicon shell'
[ "${#sha256}" -eq 64 ] || fail 'use the versioned installer from a built release'
mkdir -p "$base" "$bindir"
stage=$(mktemp -d "$base/.install.XXXXXXXX")
cleanup() {
    for item in "$stage"/archive.tgz "$stage"/link "$stage"/app/* "$stage"/app/.archsh-install; do
        if [ -f "$item" ] || [ -L "$item" ]; then unlink "$item"; fi
    done
    rmdir "$stage/app" "$stage" 2>/dev/null || :
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
file="archsh-v$version-aarch64-apple-darwin.tar.gz"
# Piped from curl, the installer is not a file and has no archive next to it.
if [ -z "$archive" ] && [ -f "$0" ]; then
    here=$(dirname "$0")
    for candidate in "$here/$file" "$here/dist/$file"; do
        if [ -f "$candidate" ]; then
            archive=$candidate
            break
        fi
    done
fi
if [ -n "$archive" ]; then
    # Copy the bytes only. cp would carry the quarantine mark of a browser
    # download to the binary, and macOS would refuse to run it. The checksum
    # below decides whether the archive is trusted.
    cat < "$archive" > "$stage/archive.tgz"
else
    echo "==> Downloading archsh $version"
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 --fail --silent --show-error --location --retry 2 --connect-timeout 15 --max-time 180 \
        "https://github.com/canartuc/architecture.sh/releases/download/v$version/$file" -o "$stage/archive.tgz"
fi
actual=$(shasum -a 256 "$stage/archive.tgz" | awk '{print $1}')
[ "$actual" = "$sha256" ] || fail 'SHA-256 mismatch; existing installation untouched'
mkdir "$stage/app"
# The list is fixed above and contains only literal filenames.
# shellcheck disable=SC2086
tar -xzf "$stage/archive.tgz" -C "$stage/app" $files
for f in $files; do
    [ -s "$stage/app/$f" ] && [ ! -L "$stage/app/$f" ] || fail "missing $f"
done
chmod 755 "$stage/app/archsh"
codesign --verify --strict "$stage/app/archsh" || fail 'binary signature check failed'
[ "$("$stage/app/archsh" --version)" = "archsh $version" ] || fail 'invalid binary'
"$stage/app/archsh" --license | cmp - "$stage/app/LICENSE"
printf '%s\n' "$sha256" > "$stage/app/.archsh-install"
if [ -e "$dest" ] || [ -L "$dest" ]; then
    [ ! -L "$dest" ] && [ -f "$dest/.archsh-install" ] || fail "unmanaged directory $dest"
    for f in $files .archsh-install; do
        if [ -L "$dest/$f" ] || ! cmp -s "$stage/app/$f" "$dest/$f"; then
            fail "different build already installed at $dest; run this installer with --uninstall first"
        fi
    done
else
    mv "$stage/app" "$dest"
fi
ln -s "$dest/archsh" "$stage/link"
mv -fh "$stage/link" "$link"
echo "==> Installed archsh $version"
# Shell profiles are never changed. The next step is text for the human to
# run, so a folder name that needs other quoting is shown as it is.
profile=.zprofile
case "${SHELL:-}" in */bash) profile=.bash_profile ;; esac
step=lines
case "$bindir" in *[\'\"\`\$\\]*) step=folder ;; esac
case ":$PATH:" in *":$bindir:"*) step=none ;; esac
if [ "$step" = folder ]; then printf '==> Next step\nAdd this folder to your PATH:\n    %s\n' "$bindir"; fi
if [ "$step" = lines ]; then
    printf '==> Next step\nPut archsh on your PATH. Run these two lines:\n'
    printf "    echo 'export PATH=\"%s:\$PATH\"' >> ~/%s\n" "$bindir" "$profile"
    printf "    export PATH=\"%s:\$PATH\"\n" "$bindir"
fi
printf '==> Try the offline sample\n    archsh demo --question\n'
