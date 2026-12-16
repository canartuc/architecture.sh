#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
sysroot=$(rustc --print sysroot)
host=$(rustc -vV | sed -n 's/^host: //p')
bin="$sysroot/lib/rustlib/$host/bin"
if [ -x "$bin/llvm-cov" ]; then echo "$bin"; exit; fi
manifest="$sysroot/lib/rustlib/multirust-channel-manifest.toml"
pkg=$(grep -F -A6 "[pkg.llvm-tools-preview.target.$host]" "$manifest")
url=$(echo "$pkg" | awk -F '"' '/^xz_url =/{print $2}')
hash=$(echo "$pkg" | awk -F '"' '/^xz_hash =/{print $2}')
dir="$PWD/target/llvm/$hash"
mkdir -p "$dir"
if [ ! -e "$dir/.ok" ]; then
  curl -fsSL --retry 2 "$url" -o "$dir/tools.tar.xz"
  echo "$hash  $dir/tools.tar.xz" | shasum -c - >&2
  tar -xJf "$dir/tools.tar.xz" -C "$dir"
  touch "$dir/.ok"
fi
dirname "$(find "$dir" -name llvm-cov -type f | head -1)"
