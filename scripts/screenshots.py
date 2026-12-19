"""Render the README pictures from actual demo frames. Needs tmux and Chrome.

The offline demo runs in a private tmux server. Each frame is captured with
its colors, laid out in the bundled JetBrains Mono Nerd Font and saved by
headless Chrome. No provider, network or user state is involved.
"""

import html
import os
import re
import shlex
import shutil
import subprocess
import tempfile
import time
import unicodedata
import uuid
from collections import Counter
from pathlib import Path

root = Path(__file__).resolve().parents[1]
exe = Path(os.environ.get("ARCHSH_EXE", root / "target/release/archsh")).resolve()
target = root / "docs/screenshots"
browser = (
    os.getenv("CHROME")
    or shutil.which("chromium")
    or "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
)
COLS, ROWS = 120, 34
# JetBrains Mono advances 0.6 em, so a cell is 9 by 18 CSS pixels and every
# box-drawing line meets its neighbour on a whole device pixel.
CELL, LINE = 9, 18
themes = dict(
    line.split(maxsplit=1)
    for line in subprocess.check_output([exe, "theme", "list"], text=True).splitlines()[
        :10
    ]
)


class Demo:
    """One offline demo in its own tmux server."""

    def __init__(self, theme, home, view="--question"):
        self.name = "shots-" + uuid.uuid4().hex[:8]
        # Keep the server out of the user's tmux configuration and sockets.
        self.sockets = tempfile.TemporaryDirectory()
        self.home = home
        cmd = [
            "env",
            "ARCHSH_HOME=" + home,
            "COLORTERM=truecolor",
            "TERM_PROGRAM=tmux",
            str(exe),
            "--font",
            "terminal",
            "--theme",
            theme,
            "demo",
            view,
        ]
        size = ["-x", str(COLS), "-y", str(ROWS)]
        self.tm("new-session", "-d", *size, "-s", "demo", shlex.join(cmd))

    def tm(self, *args, check=True):
        return subprocess.run(
            ["tmux", "-f", "/dev/null", "-L", self.name, *args],
            text=True,
            check=check,
            capture_output=True,
            env=dict(os.environ, TMUX_TMPDIR=self.sockets.name),
        ).stdout

    def press(self, *keys):
        for key in keys:
            self.tm("send-keys", "-t", "demo", key)
            time.sleep(0.4)

    def frame(self, *texts):
        """The screen once it shows every text and the running mark is at rest."""
        end = time.monotonic() + 8
        while time.monotonic() < end:
            raw = self.tm("capture-pane", "-Nept", "demo").rstrip("\n")
            if all(text in raw for text in texts) and "🚶" not in raw:
                assert self.home not in raw and str(Path.home()) not in raw
                return cells(raw)
            time.sleep(0.075)
        raise RuntimeError(texts)

    def close(self):
        self.tm("kill-server", check=False)


def wide(ch):
    return unicodedata.east_asian_width(ch) in "WF"


def cells(screen):
    """Split a capture into rows of (character, foreground, background, bold)."""
    rows = []
    fg = bg = None
    bold = reverse = False
    for line in screen.split("\n"):
        row = []
        for i, chunk in enumerate(re.split(r"\x1b\[([0-9;]*)m", line)):
            if not i % 2:
                a, b = (bg, fg) if reverse else (fg, bg)
                row += [(ch, a, b, bold) for ch in chunk]
                continue
            codes = [int(code or 0) for code in chunk.split(";")]
            while codes:
                code = codes.pop(0)
                if code == 0:
                    fg = bg = None
                    bold = reverse = False
                elif code in (1, 22):
                    bold = code == 1
                elif code in (7, 27):
                    reverse = code == 7
                elif code in (39, 49):
                    fg, bg = (None, bg) if code == 39 else (fg, None)
                elif code in (38, 48) and codes.pop(0) == 2:
                    color = "#%02x%02x%02x" % tuple(codes[:3])
                    del codes[:3]
                    fg, bg = (color, bg) if code == 38 else (fg, color)
                else:
                    raise ValueError(f"Unexpected terminal attribute in {chunk!r}")
        assert sum(1 + wide(cell[0]) for cell in row) == COLS, len(row)
        rows.append(row)
    assert len(rows) == ROWS, len(rows)
    return rows


def window(rows, title):
    """One terminal window as HTML, with the colors its frame uses most."""
    paper = Counter(cell[2] for row in rows for cell in row if cell[2]).most_common(1)
    ink = Counter(cell[1] for row in rows for cell in row if cell[1]).most_common(1)
    paper, ink = paper[0][0], ink[0][0]
    lines = []
    for row in rows:
        spans = []
        style = None
        for ch, fg, bg, bold in row:
            now = (fg or ink, bg or paper, bold)
            if now != style:
                if style:
                    spans.append("</span>")
                weight = ";font-weight:700" if bold else ""
                spans.append(
                    f'<span style="color:{now[0]};background:{now[1]}{weight}">'
                )
                style = now
            text = html.escape(ch)
            # A status mark takes two cells in a terminal, whatever the font.
            spans.append(f'<span class="w">{text}</span>' if wide(ch) else text)
        row = "".join(spans)
        lines.append(f'<div class="r"><span class="l">{row}</span></span></div>')
    return (
        f'<div class="win" style="--paper:{paper};--ink:{ink}">'
        f'<div class="bar"><span class="dots"><i></i><i></i><i></i></span>'
        f"{html.escape(title)}</div><pre>{''.join(lines)}</pre></div>"
    )


def page(body, columns=1, zoom=1.0):
    faces = "".join(
        f"@font-face{{font-family:shot;font-weight:{weight};src:url('"
        f"{(root / 'assets/fonts' / f'JetBrainsMonoNerdFont-{face}.ttf').as_uri()}')}}"
        for face, weight in (("Regular", 400), ("Bold", 700))
    )
    return f"""<!doctype html><html><meta charset="utf-8"><style>{faces}
html,body{{margin:0;background:transparent;width:max-content}}
#shot{{display:inline-grid;grid-template-columns:repeat({columns},auto);gap:{round(16 / zoom)}px;zoom:{zoom}}}
.win{{border-radius:12px;overflow:hidden;background:var(--paper);
 border:1px solid color-mix(in srgb,var(--ink) 24%,var(--paper))}}
.bar{{height:34px;display:flex;align-items:center;justify-content:center;position:relative;
 font:13px -apple-system,system-ui,sans-serif;letter-spacing:.01em;
 color:color-mix(in srgb,var(--ink) 62%,var(--paper));
 background:color-mix(in srgb,var(--ink) 7%,var(--paper))}}
.dots{{position:absolute;left:14px;display:flex;gap:8px}}
.dots i{{width:12px;height:12px;border-radius:50%;background:color-mix(in srgb,var(--ink) 26%,var(--paper))}}
pre{{margin:0;padding:12px 16px 16px;font:15px/{LINE}px shot,monospace;font-variant-ligatures:none}}
.r{{height:{LINE}px;white-space:pre}}.l{{display:inline-block;height:{LINE}px}}
.w{{display:inline-block;width:{2 * CELL}px;text-align:center}}
</style><div id="shot">{body}</div><script>
document.fonts.ready.then(()=>{{
 const box=document.getElementById('shot').getBoundingClientRect();
 const off=[...document.querySelectorAll('.l')].filter(l=>Math.abs(l.getBoundingClientRect().width-{COLS * CELL}*{zoom})>.5);
 document.body.setAttribute('data-size',Math.ceil(box.width)+'x'+Math.ceil(box.height));
 document.body.setAttribute('data-off',String(off.length));
}});
</script></html>"""


def chrome(work, *args):
    return subprocess.run(
        [
            browser,
            "--headless",
            "--disable-background-networking",
            "--no-first-run",
            "--disable-extensions",
            "--hide-scrollbars",
            "--user-data-dir=" + str(work / "browser"),
            "--virtual-time-budget=6000",
            *args,
        ],
        capture_output=True,
        timeout=60,
        check=True,
    ).stdout


def save(work, name, document):
    file = work / f"{name}.html"
    file.write_text(document)
    # Measure in a window that is larger than any picture.
    dom = chrome(work, "--window-size=4000,4000", "--dump-dom", file.as_uri()).decode()
    size = re.search(r'data-size="(\d+)x(\d+)"', dom)
    # Every row must be exactly as wide as the terminal grid.
    assert size and 'data-off="0"' in dom, (name, dom[-300:])
    picture = target / f"{name}.png"
    chrome(
        work,
        "--force-device-scale-factor=2",
        "--default-background-color=00000000",
        f"--window-size={size[1]},{size[2]}",
        f"--screenshot={picture}",
        file.as_uri(),
    )
    assert picture.read_bytes().startswith(b"\x89PNG"), name
    print(f"{name}.png", f"{size[1]}x{size[2]}", picture.stat().st_size, "bytes")


def tour(home):
    """The views of one demo, in the order the README shows them."""
    demo = Demo("tokyo-night", home)
    try:
        yield "board", "archsh demo --question", demo.frame("Step 2 asks", "Needs you")
        demo.press("g")
        yield "map", "g · architecture", demo.frame("Each box is a part", "Change summary · new · steps 2, 3")
        demo.press("o")
        yield "order", "o · order", demo.frame("An arrow goes from a step")
        demo.press("M")
        yield "messages", "M · messages", demo.frame("3 messages")
        demo.press("Escape", "C-p", "Enter")
        yield "palette", "Ctrl+P · commands", demo.frame("Command palette", "Theme ·")
        demo.press("Escape", "r", "a")
        yield "approval", "a · approval", demo.frame("Approve revision", "# Review of revision 1")
        demo.press("Escape", "R", "Enter")
        yield "revision", "R · change the plan", demo.frame("proposes revision 2")
    finally:
        demo.close()
    demo = Demo("tokyo-night", home, "--options")
    try:
        cards = demo.frame("recommends A", "C  Generated report")
        yield "options", "archsh demo --options", cards
        demo.press("c")
        yield "compare", "c · compare", demo.frame("# Compare the options")
    finally:
        demo.close()


def main():
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as scratch:
        work = Path(scratch)
        for name, title, rows in tour(scratch):
            save(work, name, page(window(rows, title)))
        gallery = []
        for slug in ("catppuccin", "dracula", "nord", "gruvbox", "solarized", "github-light"):
            demo = Demo(slug, scratch)
            try:
                gallery.append(window(demo.frame("Step 2 asks", "Needs you"), themes[slug]))
            finally:
                demo.close()
        save(work, "themes", page("".join(gallery), columns=2, zoom=0.5))


if __name__ == "__main__":
    main()
