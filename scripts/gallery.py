"""Refresh the marked portions of the offline gallery from actual demo frames."""

import html
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
import unicodedata
import uuid
from pathlib import Path

root = Path(__file__).resolve().parents[1]
exe = Path(os.environ.get("ARCHSH_EXE", root / "target/debug/archsh")).resolve()
names = [
    line.split(maxsplit=1)
    for line in subprocess.check_output([exe, "theme", "list"], text=True).splitlines()[
        :10
    ]
]
s = "gallery-" + uuid.uuid4().hex[:8]
# Keep the server out of the user's tmux configuration and socket directory.
sockets = tempfile.TemporaryDirectory()


def tm(*args, check=True):
    return subprocess.run(
        ["tmux", "-f", "/dev/null", "-L", s, *args],
        text=True,
        check=check,
        capture_output=True,
        env=dict(os.environ, TMUX_TMPDIR=sockets.name),
    ).stdout


def wait(text):
    end = time.monotonic() + 7
    while time.monotonic() < end:
        raw = tm("capture-pane", "-Nept", "demo")
        overlay = "Theme preview" in raw or "Command palette" in raw
        # The mark of a running turn alternates. Keep the frame at rest.
        if text in raw and not overlay and "🚶" not in raw:
            return raw.rstrip("\n")
        time.sleep(0.075)
    raise RuntimeError(text)


def press(*keys):
    tm("send-keys", "-t", "demo", *keys)
    time.sleep(0.4)


def screens():
    """The board, and the board with the architecture. The two hold each color of a theme."""
    board = split(wait("A boxed number is the place"))
    press("g")
    chart = split(wait("Each box is a part of the solution."))
    press("Escape")
    wait("A boxed number is the place")
    return board, board + chart


def wide(ch):
    return unicodedata.east_asian_width(ch) in "WF"


def split(screen):
    colors = []
    rows = []
    fg = bg = None
    bright = reverse = False
    for line in screen.splitlines():
        row = []
        for i, chunk in enumerate(re.split(r"\x1b\[([0-9;]*)m", line)):
            if not (i % 2):
                if chunk:
                    a, b = (bg, fg) if reverse else (fg, bg)
                    assert a is not None and b is not None
                    row.append([a, b, bright, chunk])
                continue
            if chunk in ("0", ""):
                bright = reverse = False
                fg = bg = None
            elif chunk in ("1;7", "1", "7"):
                bright = "1" in chunk
                reverse = "7" in chunk
            else:
                role, mode, r, g, b = map(int, chunk.split(";"))
                assert mode == 2
                color = f"#{r:02x}{g:02x}{b:02x}"
                if color not in colors:
                    colors.append(color)
                if role == 38:
                    fg = color
                else:
                    bg = color
        assert sum(len(c[-1]) + sum(map(wide, c[-1])) for c in row) == 120
        rows.append(row)
    assert len(rows) == 36
    return rows


def annotated(rows, indices):
    def span(x):
        fg, bg, bold, text = x
        # A status mark takes two cells in a terminal, whatever the font.
        text = "".join(
            f'<span class="w">{ch}</span>' if wide(ch) else html.escape(ch)
            for ch in text
        )
        return f'<span class="f{indices[fg]} b{indices[bg]}{" strong" if bold else ""}">{text}</span>'

    return "\n".join("".join(map(span, row)) for row in rows)


def pairs(rows):
    for row in rows:
        for a, b, _, t in row:
            yield from [a, b]


with tempfile.TemporaryDirectory() as d:
    try:
        cmd = [
            "env",
            "ARCHSH_HOME=" + d,
            "COLORTERM=truecolor",
            "TERM_PROGRAM=tmux",
            str(exe),
            "--font",
            "terminal",
            "--theme",
            "catppuccin",
            "demo",
            "--question",
        ]
        tm("new-session", "-d", "-x", "120", "-y", "36", "-s", "demo", shlex.join(cmd))
        board, base = screens()
        elements = list(dict.fromkeys(pairs(base)))
        indices = {k: i for i, k in enumerate(elements)}
        templates = [annotated(board, indices)]
        palettes = [elements]
        for i in range(1, 10):
            press("C-p", "themes", "Enter", str((1 + i) % 10), "Enter")
            _, current = screens()
            assert Path(d, "theme").read_text().strip() == names[i][0]
            mapping = {}
            for ref, actual in zip(base, current, strict=True):

                def cells(line):
                    for fg, bg, bold, t in line:
                        for ch in t:
                            yield ch, fg, bg

                for (u, a, b), (v, x, y) in zip(cells(ref), cells(actual), strict=True):
                    assert u == v
                    if u.strip():
                        mapping[a] = x
                    mapping[b] = y
            palettes.append([mapping[c] for c in elements])
        press("C-p", "themes", "Enter", "1", "Enter", "Enter")
        templates.append(annotated(split(wait("Type your answer, then press Enter")), indices))
        press("Escape")
        time.sleep(0.4)
        press("r", "R", "Enter")
        templates.append(annotated(split(wait("proposes revision 2")), indices))
        press("q")
    finally:
        tm("kill-server", check=False)


def keys(label):
    return f"v{indices[label]}"


roles = {
    name: keys(color)
    for name, color in [
        ("bg", "#1e1e2e"),
        ("pane", "#181825"),
        ("ink", "#cdd6f4"),
        ("dim", "#9399b2"),
        ("accent", "#89b4fa"),
        ("alt", "#cba6f7"),
        ("highlight", "#f9e2af"),
        ("pass", "#a6e3a1"),
    ]
}
data = [
    {"name": label, "slug": slug, "colors": palettes[i]}
    for i, (slug, label) in enumerate(names)
]
styles = "".join(
    f".f{i}{{color:var(--v{i})}}.b{i}{{background-color:var(--v{i})}}"
    for i in range(len(elements))
)
views = "".join(
    f'<pre id="v{i}" {"hidden" if i else ""}>{v}</pre>' for i, v in enumerate(templates)
)
font_rows = subprocess.check_output([exe, "font", "list"], text=True).splitlines()
manifest = json.loads((root / "assets/fonts/manifest.json").read_text())
font_css = []
font_data = []
for i, (row, asset) in enumerate(zip(font_rows[:-1], manifest, strict=True)):
    slug, name = row.split(maxsplit=1)
    font_data.append({"slug": slug, "name": name.split(" · ")[0]})
    for filename in asset["fonts"]:
        weight = 700 if filename.endswith("Bold.ttf") else 400
        font_css.append(
            f"@font-face{{font-family:archsh-{i};src:url('../../assets/fonts/{filename}') "
            f"format('truetype');font-style:normal;font-weight:{weight};font-display:swap}}"
        )

page = root / "docs/terminal/themes.html"
out = page.read_text()


def replace_section(text, start, end, value):
    assert text.count(start) == text.count(end) == 1
    prefix, rest = text.split(start)
    _, suffix = rest.split(end)
    return prefix + start + value + end + suffix


out = replace_section(
    out, "/* bundled fonts */", "/* end fonts */", "\n" + "\n".join(font_css) + "\n"
)
out = replace_section(out, "/* capture styles */", "/* end styles */", styles)
out = replace_section(out, "<!-- demo frames -->", "<!-- end frames -->", views)
out = replace_section(
    out,
    "// generated theme data",
    "// end data",
    f"\nconst data={json.dumps(data, ensure_ascii=False)}, roles={json.dumps(roles)}, fonts={json.dumps(font_data)};\n",
)
if "--check" in sys.argv:
    if out != page.read_text():
        raise SystemExit(
            "Gallery is stale. Run python3 scripts/gallery.py and rebuild."
        )
else:
    page.write_text(out)
print(len(templates), "screens,", len(data), "themes,", len(font_data), "fonts")
