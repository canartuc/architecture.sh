// Optional desktop smoke test. Run only on an unlocked macOS desktop.
// osascript -l JavaScript tests/apple-terminal.js /absolute/path/to/archsh /absolute/new/test/home
ObjC.import('AppKit')
function run([program, state]) {
    const term = Application('com.apple.Terminal')
    const quote = value => "'" + value.replace(/'/g, "'\\''") + "'"
    const assert = (ok, message) => {if (!ok) throw Error(message)}
    assert(program.startsWith('/') && state.startsWith('/'), 'Use absolute paths')
    assert(!$.NSFileManager.defaultManager.fileExistsAtPath(state), 'Choose a new test home')
    const faces = ['JetBrainsMonoNF-Regular', 'FiraCodeNF-Reg', 'CaskaydiaCoveNF-Regular',
                   'JetBrainsMono-Regular', 'FiraCode-Regular', 'CascadiaCode-Regular', 'IBMPlexMono']
    const present = name => !$.NSFont.fontWithNameSize(name, 14).isNil()
    const before = faces.map(present)
    const tab = term.doScript("echo 'architecture.sh font smoke test'")
    const tty = tab.tty()
    const win = term.windows().find(w => w.tabs().some(t => t.tty()===tty))
    const id = win.id()
    const current = () => term.windows.byId(id).tabs().find(t=>t.tty()===tty)
    const check = (predicate, message) => {
        const start = Date.now()
        while (Date.now()-start < 12000) {
            if (predicate()) return
            delay(0.06)
        }
        throw Error(message)
    }
    const dashboard = () => current().busy() && current().contents().includes('Ctrl+P commands')
    const send = keys => term.doScript(keys,{in:current()})
    delay(0.6)
    check(()=>!current().busy(),'Test shell failed to start')
    const initial = current().fontName()
    const size = current().fontSize()
    const profile = current().currentSettings().name()
    const profileFont = () => term.settingsSets.byName(profile).fontName()
    const originalProfile = profileFont()
    try {
        win.numberOfColumns = 120
        win.numberOfRows = 36
        const start = Date.now()
        send('env -u ARCHSH_FONT ARCHSH_HOME='+quote(state)+' '+quote(program)+' demo --theme tokyo-night')
        check(dashboard,'The test dashboard did not start')
        console.log('First dashboard observed after '+(Date.now()-start)+' ms including shell and UI polling')
        check(()=>current().fontName()===faces[0], 'Default font was not selected')
        console.log('Default font observed after '+(Date.now()-start)+' ms including shell and UI polling')
        for (const [i,name] of faces.entries()) {
            assert(dashboard(), 'Lost the test dashboard')
            send(':font')
            check(()=>current().contents().includes('Font preference'),'Font picker failed to open')
            send(String(i+1))
            check(()=>dashboard() && !current().contents().includes('Font preference'),'Failed to return to the dashboard')
            assert(current().fontName()===name, 'Unexpected face for '+name)
            assert(current().fontSize()===size && profileFont()===originalProfile, 'Size or profile changed')
            console.log(name+' passed'+(before[i]?' (existing)':' (activated from the bundle)'))
        }
    } finally {
        if (dashboard() && !current().contents().includes('Font preference')) send('q')
        check(()=>!current().busy(),'The test app is still running')
        assert(current().fontName()===initial && profileFont()===originalProfile,'Original font was not restored')
        if (win.tabs().length===1 && win.selectedTab().tty()===tty) win.close()
    }
    return 'All seven faces passed and the original font was restored.'
}
