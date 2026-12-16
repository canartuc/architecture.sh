#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export COPYFILE_DISABLE=1
export CARGO_TARGET_DIR="$PWD/target"
# Omit the builder's home directory from compiler-generated panic locations.
# One encoded flag also works when the user's home path contains spaces.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builder"
version=$(awk -F '"' '/^version =/{print $2;exit}' Cargo.toml)
test "$(uname -m)" = arm64
test "$(uname -s)" = Darwin
if grep -iE 'draft|\[FULL LEGAL NAME|\[VERIFIED CONTACT' LICENSE ENTERPRISE.md; then echo 'License is unfinished' >&2; exit 1; fi
grep -Fq "version=$version" install.sh
# Keep the Mach-O UUID for diagnostics and ask the linker to ignore
# incidental build metadata when generating the final executable.
cargo rustc --release --locked --bin archsh -- -Clink-arg=-Wl,-reproducible
python3 scripts/notices.py
mkdir -p dist
stage=$(mktemp -d "$PWD/target/release-stage.XXXXXXXX")
cleanup() {
    for path in "$stage"/*; do
        if [ -f "$path" ]; then unlink "$path"; fi
    done
    rmdir "$stage" 2>/dev/null || :
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
name=archsh-v$version-aarch64-apple-darwin.tar.gz
cp target/release/archsh LICENSE ENTERPRISE.md THIRD-PARTY-NOTICES.txt README.md "$stage/"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$stage/RUST-STD-NOTICES.html"
"$stage/archsh" --license | cmp - LICENSE
codesign --verify --strict "$stage/archsh"
if LC_ALL=C grep -aFq "$HOME/" "$stage/archsh"; then
    echo 'Found a local home path in the binary' >&2
    exit 1
fi
python3 scripts/archive.py binary "$version" "dist/$name" "$stage"
digest=$(shasum -a 256 "dist/$name" | awk '{print $1}')
sed "s/^sha256=.*/sha256=$digest/" install.sh > dist/install.sh
chmod +x dist/install.sh
cp dist/install.sh install.sh
src=archsh-v$version-source.tar.gz
python3 scripts/archive.py source "$version" "dist/$src"
offline=archsh-v$version-aarch64-apple-darwin-offline.zip
python3 scripts/archive.py offline "$version" "dist/$offline" "dist/$name"
(cd dist && shasum -a 256 "$name" "$src" "$offline" install.sh > SHA256SUMS)
for bundle in "dist/$src" "dist/$name"; do
    for doc in LICENSE ENTERPRISE.md THIRD-PARTY-NOTICES.txt; do tar -xOf "$bundle" "$doc" | cmp - "$doc"; done
done
cat dist/SHA256SUMS
