"""Merge line counts by source path across the application and test binaries."""

import pathlib
import sys

src = pathlib.Path("src").resolve()
data = {}
current = None
functions = hit = 0
for line in pathlib.Path(sys.argv[1]).read_text().splitlines():
    if line.startswith("SF:"):
        path = pathlib.Path(line[3:].strip()).resolve()
        current = (
            data.setdefault(path.relative_to(src), {})
            if path.is_relative_to(src)
            else None
        )
    if line.startswith("DA:") and current is not None:
        i, count = map(int, line[3:].split(",")[:2])
        current[i] = current.get(i, 0) + count
    if current is not None and line.startswith("FNF:"):
        functions += int(line[4:])
    if current is not None and line.startswith("FNH:"):
        hit += int(line[4:])
total = miss = 0
for path, rows in sorted(data.items()):
    empty = [i for i, n in rows.items() if not n]
    total += len(rows)
    miss += len(empty)
    print(path, len(rows) - len(empty), "/", len(rows), empty[:40])
missing = {p.relative_to(src) for p in src.rglob("*.rs")} - data.keys()
if missing or not total or not functions:
    sys.exit(f"Incomplete Rust coverage data: {sorted(missing)}")
print(f"Rust executable lines {total - miss}/{total} ({(total - miss) / total:.2%})")
print(f"Rust functions {hit}/{functions} ({hit / functions:.2%})")
if "--require-100" in sys.argv and (miss or hit != functions):
    sys.exit(1)
