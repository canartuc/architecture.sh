"""architecture.sh interaction study. No agents, network, disk writes or shell commands."""
import curses as c, textwrap, pathlib, hashlib, json
# Modified demo: reversible offline navigation and step history.
from copy import deepcopy
from dataclasses import dataclass, asdict, field
from part_skills import Editor, defaults, enabled
import architecture
from prompts import Dock
import sys

QUESTION = 'Should the summary compare against main or the last release?'

@dataclass
class Assignment:
    role: str
    cli: str
    model: str = 'default'
    effort: str = 'default'
    def label(self):
        return f'{self.cli} / {self.model} / {self.effort}'

@dataclass
class Part:
    name: str
    slice: str
    decision: str
    check: str
    needs: list
    agents: list
    skills: list = field(default_factory=defaults)

class Demo:
    def __init__(self):
        self.lead=Assignment('Architect','Claude')
        self.parts=[
          Part('Brief template','Design','Define Markdown sections for changes, evidence and a human decision.','Leave the decision pending until a human reviews the brief.',[],[Assignment('Design','Claude')]),
          Part('Change summary','Analysis','Summarize the diff against the selected Git revision.','Link each claim to the changed file or a test.',[0],[Assignment('Build','Claude'),Assignment('Review','Codex')]),
          Part('Brief assembly','Delivery','Combine the summary and evidence links in REVIEW.md.','Keep unverified checks visible as open tasks.',[0],[Assignment('Build','Codex')]),
          Part('Evidence check','Review','Verify Markdown links against the exact revision under review.','Flag missing evidence and sensitive content before handoff.',[1,2],[Assignment('Security','Codex'),Assignment('Sign-off','Claude')])]
        self.rows=[(-1,self.lead)]+[(i,a) for i,p in enumerate(self.parts) for a in p.agents]
        self.sel=0
        self.template=pathlib.Path(__file__).with_name('plan.md').read_text()
        self.brief=pathlib.Path(__file__).with_name('REVIEW.md').read_text()
        self.approved=None
        self.done=set()
        self.thread=[]
        self.messages=False
        self.waiting=False
        self.question_open=False
        self.answer=None
        self.replying=False
        self.draft=''
        self.mode='Setup'
        self.scroll=0
        self.editor=None
        self.dock=Dock()
        self.view='architecture'
        self.past=[]
        self.future=[]

    def snapshot(self):
        # Copy the graph as a unit so rows still point to the editable agents.
        return deepcopy({k:v for k,v in vars(self).items() if k not in ('past','future','dock')})

    def navigate(self, source, destination):
        if source:
            destination.append(self.snapshot())
            vars(self).update(source.pop())
        return True

    def digest(self):
        return hashlib.sha256(json.dumps([asdict(self.lead),[asdict(p) for p in self.parts],self.template,self.brief,architecture.LINKS],sort_keys=True).encode()).hexdigest()
    def ready(self):
        if self.approved!=self.digest(): return []
        r=[]
        for i,p in enumerate(self.parts):
            if all((d,len(self.parts[d].agents)-1) in self.done for d in p.needs):
                for j in range(len(p.agents)):
                    if (i,j) not in self.done:
                        r.append((i,j))
                        break
        if self.waiting:
            r=[item for item in r if item!=(2,0)]
        if self.question_open:
            r=[item for item in r if item!=(1,0)]
        return r[:2]
    def plan(self):
        return self.template.format(feature='Markdown review brief',architect=self.lead.label(),
          decision='Link evidence to the reviewed revision and leave the decision to a human.',
          parts='\n'.join(f'{i+1}  {p.slice} / {p.name}\n   {p.decision}\n   Skills: {enabled(p)}' for i,p in enumerate(self.parts)),
          steps='\n'.join(f'{i+1}  '+('after '+', '.join(str(d+1) for d in p.needs) if p.needs else 'first')+'  ·  '+' → '.join(a.role for a in p.agents) for i,p in enumerate(self.parts)),
          checks='\n'.join('• '+p.check for p in self.parts),questions='None in this fixture.').splitlines()
    def reply_key(self,k):
        if k=='\x1b':
            self.replying=False
        elif k in ('\n','\r','KEY_ENTER'):
            if self.draft.strip():
                self.replying=False
                self.past.append(self.snapshot())
                self.future.clear()
                self.answer=self.draft.strip()
                self.draft=''
                self.question_open=False
                self.messages=False
                self.view='questions'
                self.scroll=0
        elif k in ('KEY_BACKSPACE','\x7f','\b'):
            self.draft=self.draft[:-1]
        elif k=='\x15':
            self.draft=''
        elif len(k)==1 and k.isprintable() and len(self.draft)<1024:
            self.draft+=k
        return True

    def key(self,k):
        if self.replying:
            return self.reply_key(k)
        if self.editor is not None:
            self.editor.key(self,k)
            return True
        if self.dock.active:
            self.dock.key(self,k)
            return True
        if k in ('C','X','/'):
            provider={'C':'Claude','X':'Codex'}.get(k)
            self.dock.focus(self,provider)
            return True
        if self.mode!='Confirm' and (k=='!' or (self.view=='questions' and k=='\x1b')):
            self.view='architecture' if self.view=='questions' else 'questions'
            self.messages=False
            self.scroll=0
            return True
        if self.question_open and k in ('i', '\n','\r','KEY_ENTER'):
            self.replying=True
            self.messages=False
            self.view='questions'
            self.scroll=0
            return True
        if k in ('0','1','2','3','4'):
            self.sel=next(i for i,(part,_) in enumerate(self.rows) if part==int(k)-1)
            if self.view not in ('architecture','order'):
                self.view='architecture'
            self.messages=False
            self.scroll=0
            return True
        if self.mode!='Confirm':
            if k=='v':
                self.view='architecture' if self.view=='brief' else 'brief'
                self.messages=False
                self.scroll=0
                return True
            if k in ('g','p','o','\t'):
                views=('architecture','order','plan','brief','questions')
                self.view=views[(views.index(self.view)+1)%len(views)] if k=='\t' else dict(g=views[0],o=views[1],p=views[2])[k]
                self.messages=False
                self.scroll=0
                return True
        if k=='s' and self.mode=='Review':
            if not self.sel: self.sel=1
            self.editor=Editor()
            self.scroll=0
            return True
        if self.mode=='Confirm' and k in ('J','K','KEY_NPAGE','KEY_PPAGE'):
            self.scroll=max(0,self.scroll+(4 if k in ('J','KEY_NPAGE') else -4))
            return True
        if k=='q': return False
        if k=='r': self.__init__(); return True
        if k in ('KEY_LEFT','b'):
            return self.navigate(self.past,self.future)
        if k in ('KEY_RIGHT','f'):
            if self.future:
                return self.navigate(self.future,self.past)
            # At the newest step, forward can open the next screen, never approve.
            k={'Setup':'\n','Review':'a','Running':' '}.get(self.mode)
            if k is None: return True
        if k==' ' and self.question_open and not self.ready():
            self.view='architecture'
            self.messages=True
            self.scroll=0
            return True
        if self.mode in ('Setup','Review') and k in ('c','m','e'):
            self.future.clear()
        if self.mode=='Confirm' and k!='Y':
            self.navigate(self.past,self.future)
            self.future.clear()
            return True
        if ((self.mode=='Setup' and k in ('\n','\r','KEY_ENTER'))
                or (self.mode=='Review' and k=='a')
                or (self.mode=='Confirm' and k=='Y')
                or (self.mode=='Running' and k==' ' and self.approved==self.digest())):
            self.past.append(self.snapshot())
            self.future.clear()
        return self.advance(k)

    def advance(self,k):
        i,a=self.rows[self.sel]
        if self.mode=='Confirm':
            self.approved=self.digest(); self.mode='Running'; self.scroll=0; self.view='architecture'
            return True
        if k in ('c','m','e') and self.mode in ('Setup','Review'):
            if k=='c':
                a.cli='Codex' if a.cli=='Claude' else 'Claude'
                a.model=a.effort='default'
            elif k=='m':
                opts=['default','demo-fast','demo-deep']
                a.model=opts[(opts.index(a.model)+1)%len(opts)]
            else:
                opts=['default','low','medium','high']
                a.effort=opts[(opts.index(a.effort)+1)%len(opts)]
            self.scroll=0
        if k in ('j','KEY_DOWN','k','KEY_UP'):
            self.sel=(self.sel+(1 if k in ('j','KEY_DOWN') else -1))%len(self.rows)
            self.scroll=0
        if self.mode=='Setup':
            if k in ('\n','\r','KEY_ENTER'): self.mode='Review'
            return True
        if k=='a' and self.mode=='Review': self.mode='Confirm'; self.scroll=0; self.view='architecture'
        if k=='M' and self.approved:
            self.view='architecture'
            self.messages=not self.messages
            self.scroll=0
        if k==' ' and self.mode=='Running' and self.approved==self.digest():
            if (0,0) in self.done and not self.thread:
                sender=self.parts[2].agents[0].cli
                target=self.parts[1].agents[0].cli
                self.thread=[f'{sender} / Assembly → {target} / Summary','Where should I list checks without evidence?']
                self.waiting=True
                self.view='architecture'
                self.messages=True
                self.scroll=0
                return True
            if self.waiting:
                self.thread += [f'{self.parts[1].agents[0].cli} / Summary → {self.parts[2].agents[0].cli} / Assembly',
                    'Use unchecked tasks under Open checks in REVIEW.md.',
                    'Assembly verified the Markdown example and resolved the question.']
                self.waiting=False
                self.question_open=True
                self.view='architecture'
                self.messages=True
                self.scroll=0
                return True
            self.messages=self.question_open
            self.scroll=0
            self.done.update(self.ready())
            if not self.question_open and not self.ready(): self.mode='Final review'
        if k in ('J','KEY_NPAGE'): self.scroll+=4
        if k in ('K','KEY_PPAGE'): self.scroll=max(0,self.scroll-4)
        return True


def dashboard(d,put,b,h,style):
    room=4
    if d.dock.active or d.replying:
        room=8 if h>=36 else 6
    elif h>=28 and (d.dock.session(d).messages or (d.sel==2 and (d.question_open or d.answer))):
        room=5
    wide = b>=114 or d.editor is not None
    x=36 if wide else 1
    width=b-x-2
    index,agent=d.rows[d.sel]
    put(0,1,'architecture.sh   /   Markdown review brief',style.title)
    put(0,b-28,'SIMULATION   '+d.mode,style.wait)
    if wide:
        put(2,1,'ARCHITECT',style.link)
        put(3,1,'  '+d.lead.label(),c.A_REVERSE if not d.sel else 0)
        y=5
        row=1
        ready=set(d.ready()) if d.approved else set()
        for z,p in enumerate(d.parts):
            put(y,1,str(z+1)+' '+p.slice+' / '+p.name,style.focus if z==index else style.title)
            y+=1
            for j,ag in enumerate(p.agents):
                active=(z,j) in ready
                status='done' if (z,j) in d.done else 'live' if active else 'wait' if d.approved else 'plan'
                if d.waiting and z==2: status='ask'
                if d.question_open and (z,j)==(1,0): status='YOU'
                attr=c.A_REVERSE if row==d.sel else style.done if active else style.wait if status in ('ask','YOU') else 0
                put(y,1,f'  {ag.role:9} {ag.cli:7} {status:5}',attr)
                row+=1
                y+=1
            y+=1
        for z in range(2,h-3 if d.editor else h-room): put(z,x-2,'│',style.dim)
    if d.editor:
        d.editor.draw(put,d.parts[index],b,h,style.link,c.A_REVERSE,style.wait)
        return
    tabs=[('architecture','g  Architecture'),('order','o  Work order'),('plan','p  Plan'),('brief','v  .md')]
    at=x
    for view,title in tabs:
        put(2,at,title,style.link|style.title if view==d.view else style.dim)
        at+=len(title)+4
    if d.question_open:
        put(2,b-21,'! Needs your answer',style.focus)
    elif d.waiting:
        put(2,b-19,'1 peer question',style.wait)
    elif d.approved:
        put(2,b-17,f'{len(d.done)} / 6 done',style.done)
    elif not wide:
        put(2,b-23,'Lead   '+d.lead.cli,style.link)
    y=4
    if d.view in ('architecture','order'):
        y=architecture.draw(d,put,x,y,width,h>=29,style)
        if h>=28: y+=1
    if d.mode=='Confirm':
        lines=['# Approve this simulated plan?   '+d.digest()[:10],
               'Architect   '+d.lead.label()]
        for p in d.parts:
            lines.extend([p.name+'   ·   Skills   '+enabled(p)]+['   '+a.role+'   '+a.label() for a in p.agents])
    elif d.view=='questions':
        who=d.parts[1].agents[0].cli
        lines=['# Questions for you   /   '+('1 pending' if d.question_open else '0 pending'),'']
        if d.question_open or d.answer:
            lines += [who+'   /   Change summary   /   Build',QUESTION,'']
            if d.answer:
                lines += ['# Answered','You → '+who+'   '+d.answer,'','Reply recorded in this simulation.']
            else:
                lines += ['# Waiting on your answer','Change summary is paused. Evidence check depends on it.',
                          'Brief assembly can continue.' if d.ready() else 'No other assignment is ready.',
                          '','Typing a reply below…' if d.replying else 'Enter to reply'+('   ·   Draft saved' if d.draft else '')]
        else:
            lines+=['No agent has asked you a question yet.']
        if not d.replying: lines+=['','! or Esc returns to the architecture.']
    elif d.messages:
        state='Waiting' if d.waiting else 'Resolved' if d.thread else 'Empty'
        lines=['# Agent messages   /   '+state]+d.thread
        if d.waiting: lines.append('Space simulates a direct reply and resolution.')
        if d.answer:
            who=d.parts[1].agents[0].cli
            lines=['# Answered   ·   '+who+' / Change summary',QUESTION,
                   'You → '+who+'   '+d.answer,'Simulated reply recorded.']+['']+lines
    elif d.view=='brief':
        lines=['# REVIEW.md   ·   Sample output','']+d.brief.splitlines()
    elif d.view=='plan':
        lines=d.plan()
    else:
        lines=list(architecture.inspector(d,d.view=='order'))
        lines[0]='# '+lines[0]
        if d.mode=='Final review':
            lines.insert(0,'# Ready for human review   ·   No merge')
        elif d.waiting:
            lines.insert(0,'# Brief assembly is waiting for the change summary. M opens the question.')
        elif d.mode=='Review' and index<0:
            lines.append('Select a box with 1–4. Press s to customize its skills.')
        if d.approved:
            lines.append('Approved revision   '+d.approved[:10])
        if h>=32 and d.mode in ('Setup','Review') and index<0 and d.view=='architecture':
            lines+=['','# Delivery plan']
            for i,part in enumerate(d.parts):
                after='after '+ ' + '.join(d.parts[k].name for k in part.needs) if part.needs else 'first'
                lines.append(f'{i+1}   {part.name:<18} {after}')
                if h>=40: lines.append('    '+part.decision)
        elif h>=36 and index>=0 and d.view=='architecture':
            part=d.parts[index]
            lines+=['','# Assignments']
            lines += [f'{a.role:<11} {a.label()}' for a in part.agents]
            if h>=40:
                lines+=['','# Prerequisites',', '.join(d.parts[k].name for k in part.needs) or 'None']
    if d.question_open and d.messages and d.view!='questions':
        who=d.parts[1].agents[0].cli
        lines=['# '+who+' / Change summary → You',QUESTION,
               '! Questions   ·   Enter to answer']+['']+lines
    available=h-room-y
    flat=[s for line in lines for s in (textwrap.wrap(line,width-3,replace_whitespace=False) or [''])]
    d.scroll=min(d.scroll,max(0,len(flat)-available))
    for z,line in enumerate(flat[d.scroll:d.scroll+available]):
        put(y+z,x,line,style.link if line.startswith('#') else 0)
    if d.scroll: put(y,b-3,'↑',style.wait)
    if d.scroll+available<len(flat): put(h-room-1,b-3,'↓',style.wait)
    if d.replying:
        put(h-room,1,'Reply to '+who+'   ·   2 Change summary  /  Build',style.focus)
        chunks=textwrap.wrap(d.draft+'▏',b-6,replace_whitespace=False,drop_whitespace=False)
        for n,line in enumerate(chunks[-(room-3):]):
            put(h-room+1+n,1,'› '+line,style.title)
        put(h-2,1,'Enter send   Esc keep draft   Ctrl-U clear',style.title)
        put(h-1,1,'Offline demo   ·   Your answer stays in this session.',style.dim)
        return
    d.dock.draw(d,put,b,h,style,room)
    if d.dock.active: return
    hints={'Setup':'1–4 part   0 lead   ↑/↓ agent   Enter review   c CLI   m model   e effort',
           'Review':'1–4 part   ↑/↓ agent   s skills   c CLI   m model   e effort   a approve',
           'Confirm':'1–4 part   0 overview   Y confirm   Esc decline   J/K scroll',
           'Running':'Space step   M messages   1–4 part   ↑/↓ agent',
           'Final review':'1–4 part   ↑/↓ agent   M messages'}
    if d.question_open:
        hints['Running']='Enter reply   M messages   1–4 part'+('   Space advance other work' if d.ready() else '')
    if d.view=='questions':
        hints[d.mode]=('Enter reply   ' if d.question_open else '')+'Esc map   J/K scroll'
    put(h-2,1,hints[d.mode],style.title)
    put(h-1,1,('! Questions  ' if d.mode!='Confirm' else '')+'←/→ history  J/K scroll  / prompt  r reset  q quit  ·  Offline',style.dim)

def ui(w):
    try: c.curs_set(0)
    except c.error: pass
    if c.has_colors():
        c.start_color()
        try: c.use_default_colors(); bg=-1
        except c.error: bg=c.COLOR_BLACK
        for n,col in enumerate((c.COLOR_CYAN,c.COLOR_GREEN,c.COLOR_YELLOW),1): c.init_pair(n,col,bg)
    def color(n): return c.color_pair(n) if c.has_colors() else c.A_BOLD
    style=architecture.Style(0,c.A_BOLD,color(3)|c.A_BOLD,color(1),color(2),color(3),c.A_DIM)
    d=Demo()
    if '--question' in sys.argv:
        # Seed the offline walkthrough at the human question.
        for key in '2\naY   ':
            d.key(key)
    while True:
        h,b=w.getmaxyx(); w.erase()
        def put(y,x,t,s=0):
            if 0<=y<h and x<b-1:
                try: w.addnstr(y,x,t,b-x-1,s)
                except c.error: pass
        if b<80 or h<24: put(0,0,'Demo needs 80 × 24. Resize or press q to leave.')
        else:
            dashboard(d,put,b,h,style)
        w.refresh()
        try:
            key=w.get_wch()
            if isinstance(key,int): key=c.keyname(key).decode('ascii','replace')
        except c.error: continue
        if key!='KEY_RESIZE' and not d.key(key): break
if __name__=='__main__': c.wrapper(ui)
