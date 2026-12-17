"""Offline prompt dock. Session identity follows the assignment and CLI."""
from dataclasses import dataclass, field
import textwrap

NAMES = {'Claude':'Claude Code','Codex':'Codex'}


@dataclass
class Session:
    draft: str = ''
    messages: list = field(default_factory=list)
    cursor: int = 0


class Dock:
    def __init__(self):
        self.active = False
        self.sessions = {}
        self.offset = 0

    def session(self,d):
        # The map and prompt always use the same selected assignment.
        return self.sessions.setdefault((d.sel,d.rows[d.sel][1].cli), Session())

    def label(self,d):
        part,agent = d.rows[d.sel]
        scope = 'Markdown review brief' if part < 0 else f'{part+1} {d.parts[part].name}'
        return f'{NAMES[agent.cli]}  ·  {scope}  /  {agent.role}'

    def focus(self,d,provider=None):
        if provider and d.rows[d.sel][1].cli != provider:
            match = next((i for i,(_,a) in enumerate(d.rows) if a.cli==provider),None)
            if match is None:
                return
            d.sel=match
            d.scroll=0
        self.active=True
        self.offset=0

    def key(self,d,k):
        if k=='\x1b':
            self.active=False
            self.offset=0
            return
        if k in ('KEY_UP','KEY_DOWN','\t'):
            d.sel=(d.sel+(-1 if k=='KEY_UP' else 1))%len(d.rows)
            d.scroll=self.offset=0
            return
        s=self.session(d)
        if k in ('KEY_PPAGE','KEY_NPAGE','KEY_SR','KEY_SF'):
            self.offset=max(0,self.offset+(3 if k in ('KEY_PPAGE','KEY_SR') else -3))
            return
        self.offset=0
        if k in ('\n','\r','KEY_ENTER'):
            if s.draft.strip():
                s.messages.append(s.draft.strip())
                s.draft=''
                s.cursor=0
        elif k in ('KEY_BACKSPACE','\x7f','\b') and s.cursor:
            s.draft=s.draft[:s.cursor-1]+s.draft[s.cursor:]
            s.cursor-=1
        elif k=='KEY_DC':
            s.draft=s.draft[:s.cursor]+s.draft[s.cursor+1:]
        elif k=='KEY_LEFT':
            s.cursor=max(0,s.cursor-1)
        elif k=='KEY_RIGHT':
            s.cursor=min(len(s.draft),s.cursor+1)
        elif k=='\x15':
            s.draft=''
            s.cursor=0
        elif len(k)==1 and k.isprintable() and len(s.draft)<4096:
            s.draft=s.draft[:s.cursor]+k+s.draft[s.cursor:]
            s.cursor+=1

    def draw(self,d,put,b,h,style,room):
        w=b-3
        y=h-room
        s=self.session(d)
        title=' '+self.label(d)+' '
        attr=style.focus if self.active else style.link
        put(y,1,title.ljust(w,'━' if self.active else '─'),attr)
        count=room-4
        if count:
            history=[]
            for message in s.messages:
                history.extend(textwrap.wrap('You › '+message,w))
            if d.sel==2 and d.question_open:
                history.append('! Waiting for you   ·   Open Questions to reply')
            if d.sel==2 and d.answer:
                history.extend(textwrap.wrap('Reply › '+d.answer,w))
            self.offset=min(self.offset,max(0,len(history)-count))
            end=len(history)-self.offset
            for n,line in enumerate(history[max(0,end-count):end]):
                put(y+1+n,1,line[:w],style.base if self.active else style.dim)
        if self.active:
            start=max(0,s.cursor-w+6)
            message=s.draft[start:s.cursor]+'▏'+s.draft[s.cursor:]
        else:
            message=s.draft or 'Press / to prompt this agent'
        put(h-3,1,('› '+message)[:w],attr if self.active else style.dim)
        if self.active:
            put(h-2,1,'Enter send   ↑/↓ select agent   Shift+↑/↓ history   Esc return',style.title)
            put(h-1,1,'Simulation only   ·   No CLI launched or prompt transmitted.',style.dim)
