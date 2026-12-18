"""Check the real offline gallery with a local Chromium browser and a clean profile."""

import html
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
source = (
    Path(sys.argv[1]) if len(sys.argv) > 1 else root / "docs/terminal/themes.html"
).resolve()
text = source.read_text()
assert "http" not in text.replace("http://www.w3.org/2000/svg", "")
assert "C themes" not in text
assert text.count("@font-face") == 14
tests = r"""
<script>
(async()=>{
 const press=(key,ctrlKey=false)=>window.dispatchEvent(new KeyboardEvent('keydown',{key,ctrlKey,bubbles:true,cancelable:true}));
 function require(value,msg){if(!value)throw Error(msg)}
 const ui=document.querySelector('#open');
 require(typeface===0 && fonts[0].name==='JetBrains Mono Nerd Font','default');
 press('p',true);
 require(palette.open && document.activeElement===input,'keyboard shortcut');
 press('ArrowDown');require(typeface===1,'font preview');
 press('p',true);require(!palette.open && typeface===0,'cancel');
 press(':');input.value='unmatched';input.dispatchEvent(new Event('input'));
 require(!empty.hidden,'no results');
 input.value='theme nord';input.dispatchEvent(new Event('input'));press('Enter');
 require(selected===3 && !palette.open,'theme selection');
 press('ArrowUp');require(selected===2,'previous theme');
 press('ArrowDown');require(selected===3,'next theme');
 press('0');require(selected===9,'last theme');
 press(':');press('ArrowUp');require(view===2,'wrap to revision');
 palette.dispatchEvent(new Event('cancel'));palette.close();
 require(selected===9 && view===0,'cancel restores view');
 press(':');press('ArrowDown');palette.click();
 require(typeface===0&&!palette.open,'backdrop restores font');
 for(const item of commands.filter(c=>c.slug)){
  press(':');input.value=item.slug;input.dispatchEvent(new Event('input'));
  require(filtered.includes(item),'missing command id '+item.slug);
  press('p',true);
 }
 await Promise.all([...document.fonts].map(face=>face.load()));
 await document.fonts.ready;
 require([...document.fonts].every(face=>face.status==='loaded'),'local fonts');
 let total=0;
 for(const [j,font] of fonts.entries()){
  ui.click();
  input.value='fonts';input.dispatchEvent(new Event('input'));
  require(list.children.length===7,'font results');
  list.children[j].click();
  require(typeface===j&&document.querySelector('#family').textContent===font.name,'font selection');
  require(document.querySelector('#command').textContent==='archsh font '+font.slug,'font command');
  for(const [i,theme] of data.entries()){
   document.querySelectorAll('aside button')[i].click();
   require(document.querySelector('#name').textContent===theme.name,'theme');
   require(document.querySelector('#command').textContent==='archsh theme '+theme.slug,'command');
   for(let k=0;k<3;k++){
    document.querySelectorAll('nav button')[k].click();
    const pre=document.querySelector('pre:not([hidden])'),term=document.querySelector('.shell');
    require(getComputedStyle(pre).fontFamily.startsWith('archsh-'+j),'font style');
    require(pre.textContent.includes(['Step 2 asks','Type your answer, then press Enter','proposes revision 2'][k]),'view');
    if(innerWidth>=1300)require(term.clientWidth+1>=term.scrollWidth,'overflow '+font.name+' '+term.clientWidth+' '+term.scrollWidth);
    else require(document.body.scrollWidth<=innerWidth,'mobile page overflow');
    total++;
   }
  }
 }
 document.body.setAttribute('data-passed',String(total));
})().catch(err=>document.body.setAttribute('data-failed',String(err)));
</script>
"""
browser = (
    os.getenv("CHROME")
    or shutil.which("chromium")
    or "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
)
with tempfile.TemporaryDirectory() as work:
    private = Path(work)
    file = private / "index.html"
    file.write_text(
        text.replace(
            "<title>", f'<base href="{html.escape(source.as_uri())}"><title>'
        ).replace("</html>", tests + "</html>")
    )
    for size in ["1360,820", "530,850"]:
        out = subprocess.run(
            [
                browser,
                "--headless",
                "--disable-background-networking",
                "--no-first-run",
                "--disable-extensions",
                "--user-data-dir=" + str(private / "browser"),
                "--window-size=" + size,
                "--virtual-time-budget=12000",
                "--dump-dom",
                file.as_uri(),
            ],
            capture_output=True,
            timeout=45,
            check=True,
        )
        if b'data-passed="210"' not in out.stdout:
            index = out.stdout.find(b"data-failed=")
            raise AssertionError(
                out.stdout[index : index + 145] if index != -1 else out.stderr[-280:]
            )
        print("Offline gallery passed 210 display combinations at", size)
# Every picture that the README shows is a PNG in the repository.
pictures = re.findall(r"!\[[^\]]+\]\((docs/[^)]+)\)", (root / "README.md").read_text())
assert len(pictures) == 10 and len(set(pictures)) == 10, pictures
for picture in pictures:
    assert (root / picture).read_bytes().startswith(b"\x89PNG"), picture
print("README shows", len(pictures), "pictures")
