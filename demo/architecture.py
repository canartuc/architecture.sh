"""Terminal geometry and connections for the Markdown review example."""
from dataclasses import dataclass
from part_skills import enabled

# Existing query and output are context, not agent assignments.
SNAPSHOT, FILE = 4, 5
NAMES = {SNAPSHOT: 'Git snapshot', FILE: 'REVIEW.md'}
CONTEXT = {SNAPSHOT: 'Source', FILE: 'Human review'}
LINKS = (
    (2, SNAPSHOT, 'commit'), (SNAPSHOT, 1, 'diff'), (1, 2, 'Markdown summary'),
    (2, FILE, 'writes'), (3, SNAPSHOT, 'verifies links'), (0, 1, 'sections')
)


@dataclass(frozen=True)
class Style:
    base: int
    title: int
    focus: int
    link: int
    done: int
    wait: int
    dim: int


def name(d, node):
    return NAMES[node] if node in NAMES else d.parts[node].name


def status(d, index, ready):
    part = d.parts[index]
    if not d.approved:
        return ' + '.join(dict.fromkeys(a.cli for a in part.agents))
    if d.question_open and index == 1:
        return 'Needs you'
    if d.waiting and index == 2:
        return 'Awaiting reply'
    if (index, len(part.agents)-1) in d.done:
        return 'Done'
    for i, j in ready:
        if index == i:
            return part.agents[j].role + ' live'
    return 'Waiting'


def inspector(d, execution):
    index, agent = d.rows[d.sel]
    if index < 0:
        yield 'Architect   ' + agent.label()
        if execution:
            yield 'Both branches need the contract. Release waits for both branches.'
        else:
            yield 'Turn a Git change into REVIEW.md with evidence for a human decision.'
        if d.mode == 'Setup':
            yield 'Enter to review the design and configure each part.'
        return
    part = d.parts[index]
    yield f'{part.name}   /   {agent.role}   /   {agent.label()}'
    yield part.decision
    if execution:
        needs = [d.parts[p].name for p in part.needs]
        yield 'Prerequisites   ' + (', '.join(needs) or 'None')
        yield 'Order   ' + ' → '.join(a.role for a in part.agents)
    else:
        for a,b,label in LINKS:
            if index in (a,b):
                yield f'{name(d,a)} → {name(d,b)}   ·   {label}'
    yield 'Check   ' + part.check
    yield 'Skills   ' + enabled(part)


def draw(d, put, x, y, width, tall, style):
    """Draw the fixture at two densities. Return the first row below it."""
    focus = d.rows[d.sel][0]
    ready = set(d.ready()) if d.approved else set()
    execution = d.view == 'order'
    edges = ([(source, target, '') for target, part in enumerate(d.parts)
              for source in part.needs] if execution else LINKS)
    neighbors = {n for a,b,_ in edges if focus in (a,b) for n in (a,b)}
    gap = 10 if width >= 80 else 9
    box = min(32, (width - gap*2)//3)
    left = x + (width - 3*box - 2*gap)//2
    xs = [left+i*(box+gap) for i in range(3)]
    mids = [a + box//2 for a in xs]
    height = 5 if tall else 4

    def ink(a,b):
        if focus < 0: return style.link
        return style.focus if focus in (a,b) else style.dim

    def card(node, col, row):
        start = xs[col]
        selected = focus == node
        context = node in CONTEXT
        color = (style.focus if selected else style.link if node in neighbors
                 else style.dim if context else style.base)
        title = name(d, node)
        corners = '╔╗╚╝═║' if selected else '╭╮╰╯─│' if context else '┌┐└┘─│'
        tl,tr,bl,br,h,v = corners
        rule = h*(box-2) if context else h*2+f' {node+1} '+h*(box-7)
        put(row,start,tl+rule+tr,color)
        put(row+height-1,start,bl+h*(box-2)+br,color)
        for k in range(1,height-1):
            put(row+k,start,v,color)
            put(row+k,start+box-1,v,color)
        def line(off, value, attr):
            put(row+off,start+1,value[:box-2].center(box-2),attr)
        line(1,title,style.focus if selected else style.title)
        if tall:
            line(2,CONTEXT[node] if context else d.parts[node].slice,style.dim)
        if context:
            line(height-2, 'Pinned revision' if node==SNAPSHOT else 'Markdown',style.base)
        else:
            value = status(d,node,ready)
            attr = (style.done if value=='Done' or value.endswith(' live') else
                    style.wait if value in ('Awaiting reply','Needs you') else style.base)
            line(height-2,value,attr)

    if execution:
        # Fixed two-branch routing, based on the fixture's prerequisite edges.
        top, bottom = y+1, y+height+3
        middle = y+height//2+2
        for node,col,row in ((0,0,middle),(1,1,top),(2,1,bottom),(3,2,middle)):
            card(node,col,row)
        for a,b,_ in edges:
            branch = b if a == 0 else a
            row = (top if branch == 1 else bottom)+height//2
            mid = middle+height//2
            start = xs[0 if a==0 else 1]+box
            elbow = start + gap//2
            attr = ink(a,b)
            if a==0:
                if branch==1: put(mid,start,'─'*(gap//2)+'┤',ink(0,0) if focus not in (1,2) else style.focus)
                put(row,elbow,('┌' if row<mid else '└')+'─'*(gap-gap//2-2)+'▶',attr)
            else:
                put(row,start,'─'*(gap//2)+('┐' if row<mid else '┘'),attr)
                if branch==1: put(mid,elbow,'├'+'─'*(gap-gap//2-2)+'▶',ink(3,3) if focus not in (1,2) else style.focus)
            for k in range(min(mid,row)+1,max(mid,row)):
                put(k,elbow,'│',attr)
        return bottom+height

    top = y+2
    bottom = top+height+3
    for col,node in enumerate((2,SNAPSHOT,1)):
        card(node,col,top)
    for col,node in enumerate((FILE,3,0)):
        card(node,col,bottom)
    for a,b,label in LINKS:
        attr = ink(a,b)
        active = focus in (a,b)
        horizontal, vertical, left_turn, right_turn = '━┃┏┓' if active else '─│┌┐'
        if (a,b)==(1,2):
            put(y,mids[0],left_turn+(' '+label+' ').center(mids[2]-mids[0]-1,horizontal)+right_turn,attr)
            put(y+1,mids[0],'▼',attr)
            put(y+1,mids[2],vertical,attr)
        elif (a,b) in ((2,SNAPSHOT),(SNAPSHOT,1)):
            col = 0 if a==2 else 1
            put(top+height//2,xs[col]+box,label.center(gap-1,horizontal)+'▶',attr)
        else:
            col = (FILE,3,0).index(b if b==FILE else a)
            center = mids[col]
            put(top+height,center,vertical if b==FILE else '▲',attr)
            put(top+height+1,center-len(label)//2,label,attr)
            put(top+height+2,center,'▼' if b==FILE else vertical,attr)
    return bottom+height
