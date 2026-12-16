#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# A misspelled flag must not turn the gate into a report that always passes.
case "${1-}" in
    ''|--unit|--require-100) ;;
    *) echo 'Use scripts/coverage.sh [--unit|--require-100]' >&2; exit 2 ;;
esac
bin=$(scripts/llvm.sh)
export CARGO_TARGET_DIR="$PWD/target/coverage"
export RUSTC_WORKSPACE_WRAPPER="$PWD/scripts/instrument.sh"
export ARCHSH_EXE="$CARGO_TARGET_DIR/debug/archsh"
mkdir -p "$CARGO_TARGET_DIR"
dir=$(mktemp -d "$CARGO_TARGET_DIR/profiles.XXXXXXXX")
export ARCHSH_HOME="$dir/state"
export LLVM_PROFILE_FILE="$dir/%p-%m.profraw"
cargo build --locked
cargo test --locked --no-run --message-format=json > "$dir/build.json"
unit=$(python3 - "$dir/build.json" <<'PY'
import sys,json
for l in open(sys.argv[1]):
    v=json.loads(l)
    if v.get('executable') and v['profile'].get('test') and v['target']['name']=='archsh':
        print(v['executable']);break
PY
)
"$unit"
if [ "${1-}" != "--unit" ]; then
    python3 tests/e2e.py
    python3 tests/export_case.py
    python3 tests/terminal.py
    python3 tests/commands.py
    python3 tests/transitions.py
fi
"$bin/llvm-profdata" merge -sparse "$dir"/*.profraw -o "$dir/data.profdata"
report() {
    "$bin/llvm-cov" "$1" "$unit" -object "$ARCHSH_EXE" -instr-profile="$dir/data.profdata" "${2-}" "$PWD/src"
}
"$bin/llvm-cov" report "$unit" -object "$ARCHSH_EXE" -instr-profile="$dir/data.profdata" "$PWD/src" | tee "$CARGO_TARGET_DIR/report.txt"
report show -show-line-counts-or-regions > "$CARGO_TARGET_DIR/lines.txt"
report export -format=lcov > "$CARGO_TARGET_DIR/coverage.lcov"
python3 scripts/count.py "$CARGO_TARGET_DIR/coverage.lcov" "${1-}"
