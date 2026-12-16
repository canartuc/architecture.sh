"""Offline part skills. Markdown is data and never executed."""
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urlsplit
import textwrap

ROOT = Path(__file__).with_name('skills')
UPSTREAM = 'https://github.com/wondelai/skills/blob/main/'
DEFAULTS = (
    ('Release It!', 'release-it.md', 'release-it/SKILL.md',
     'Plan for failure with timeouts, isolation and bounded retries.'),
    ('Tracer Bullets', 'tracer-bullets.md',
     'plugins/wondelai-skills/skills/pragmatic-programmer/references/tracer-bullets.md',
     'Build a thin end-to-end path first, then refine it with feedback.'),
)

@dataclass
class Skill:
    name: str
    source: str
    body: str
    summary: str
    enabled: bool = True
    standard: bool = False


def defaults():
    return [Skill(name, UPSTREAM + path, (ROOT / file).read_text(encoding='utf8'),
                  summary, standard=True) for name, file, path, summary in DEFAULTS]


def custom(value):
    value = value.strip()
    if not value or not value.isprintable() or len(value) > 512:
        raise ValueError('Enter 1–512 printable characters.')
    if '://' in value:
        url = urlsplit(value)
        if url.scheme != 'https' or not url.hostname or url.username is not None or any(c.isspace() for c in value):
            raise ValueError('Use an HTTPS link without credentials or spaces.')
        path = Path(url.path)
        name = path.parent.name if path.name.lower() == 'skill.md' else path.stem
        return Skill(name or url.hostname, value, '', 'Link only. This offline demo does not fetch URLs.')
    if value.startswith(('/', './', '../', '~/')) or value.lower().endswith('.md'):
        path = Path(value).expanduser()
        if path.suffix.lower() != '.md' or not path.is_file():
            raise ValueError('Choose an existing Markdown file (.md).')
        with path.open('rb') as f:
            data = f.read(65537)
        if len(data) > 65536 or not data.strip() or b'\x00' in data:
            raise ValueError('Choose a nonempty UTF-8 Markdown file up to 64 KiB.')
        name = path.resolve().parent.name if path.name.lower() == 'skill.md' else path.stem
        return Skill(name, str(path.resolve()), data.decode('utf8'), 'Local Markdown snapshot')
    name, sep, body = value.partition('=')
    if not name.strip() or (sep and not body.strip()):
        raise ValueError('Enter a name or Name = instructions.')
    return Skill(name.strip(), 'Inline', body.strip() if sep else value,
                 body.strip() if sep else 'Named skill reference')


def enabled(part):
    return ', '.join(s.name for s in part.skills if s.enabled) or 'None'


def clean(text):
    return ''.join(ch if ch.isprintable() else ' ' for ch in text)


class Editor:
    def __init__(self):
        self.cursor = 0
        self.entry = None
        self.error = ''
        self.preview = False
        self.offset = 0

    def key(self, demo, key):
        index = demo.rows[demo.sel][0]
        skills = demo.parts[index].skills
        enter = key in ('\n', '\r', 'KEY_ENTER')
        back = key in ('b', 'KEY_LEFT', '\x1b', 'q')
        if self.entry is not None:
            self.error = ''
            if key == '\x1b':
                self.entry = None
            elif enter:
                try:
                    skill = custom(self.entry)
                    if any(s.name.casefold() == skill.name.casefold() for s in skills):
                        raise ValueError('That name is already in this part.')
                except (ValueError, OSError, RuntimeError) as err:
                    self.error = clean(str(err))
                    return
                skills.append(skill)
                self.cursor = len(skills) - 1
                self.entry = None
                demo.future.clear()
            elif key in ('KEY_BACKSPACE', '\x7f', '\b'):
                self.entry = self.entry[:-1]
            elif key == '\x15':
                self.entry = ''
            elif len(key) == 1 and key.isprintable():
                if len(self.entry) < 513:
                    self.entry += key
                if len(self.entry) > 512:
                    self.error = 'Too long. Use at most 512 characters.'
            return
        delta = int(key in ('j', 'KEY_DOWN')) - int(key in ('k', 'KEY_UP'))
        if self.preview:
            if back or enter or key == 'v':
                self.preview = False
            else:
                self.offset = max(0, self.offset + delta + 8 * ((key in ('J','KEY_NPAGE')) - (key in ('K','KEY_PPAGE'))))
            return
        self.error = ''
        if back or key == 's':
            demo.editor = None
        elif key == '\t':
            target = (index + 1) % len(demo.parts)
            demo.sel = next(i for i, (part, _) in enumerate(demo.rows) if part == target)
            self.cursor = demo.scroll = 0
        elif delta:
            self.cursor = (self.cursor + delta) % len(skills)
        elif enter or key == 'v':
            self.preview = True
            self.offset = 0
        elif key == ' ':
            skills[self.cursor].enabled = not skills[self.cursor].enabled
            demo.future.clear()
        elif key in ('+', 'a'):
            self.entry = ''
        elif key == 'd':
            if skills[self.cursor].standard:
                self.error = 'Standard skill. Press Space to disable it.'
            else:
                skills.pop(self.cursor)
                self.cursor = min(self.cursor, len(skills) - 1)
                demo.future.clear()

    def draw(self, put, part, width, height, accent, reverse, warning):
        x = 36
        size = width - x - 2
        skill = part.skills[self.cursor]
        put(2, x, 'SKILLS   /   ' + part.name, accent)
        put(3, x, 'Shared by ' + ', '.join(a.role for a in part.agents))
        if self.entry is not None:
            put(5, x, 'Add a skill to this part', accent)
            put(7, x, 'Name = instructions, a local .md path,')
            put(8, x, 'or an HTTPS link (reference only).')
            put(10, x, '> ' + self.entry[-(size-4):] + '▏', reverse)
            help_line = 'Enter add   Esc cancel   Ctrl-U clear'
        elif self.preview:
            lines = [line for raw in (skill.source + '\n\n' + (skill.body or skill.summary)).splitlines()
                     for line in (textwrap.wrap(clean(raw), size) or [''])]
            self.offset = min(self.offset, max(0, len(lines) - (height-9)))
            for y, line in enumerate(lines[self.offset:self.offset+height-9], 5):
                put(y, x, line)
            help_line = '↑/↓ scroll   J/K page   ← back to skills'
        else:
            count = sum(s.enabled for s in part.skills)
            put(5, x, f'{count} of {len(part.skills)} enabled', accent)
            visible = height - 17
            start = max(0, self.cursor - visible + 1)
            for i, item in enumerate(part.skills[start:start+visible], start):
                label = 'Default' if item.standard else 'Custom'
                put(7+i-start, x, f'{"[x]" if item.enabled else "[ ]"}  {label:8} {item.name}'[:size],
                    reverse if i == self.cursor else 0)
            for y, line in enumerate(textwrap.wrap(skill.summary, size)[:3], height-9):
                put(y, x, line, accent)
            help_line = '↑/↓ select   Space toggle   + add   d remove   Enter preview   Tab next part'
        put(height-5, x, self.error, warning)
        put(height-3, 1, help_line, accent)
        put(height-2, 1, '← / Esc return to plan   Changes apply immediately' if self.entry is None and not self.preview else '')
        put(height-1, 1, 'Offline simulation   •   No skills executed')
