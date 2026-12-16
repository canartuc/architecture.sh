// Test the exact script embedded in the binary without contacting the user's
// desktop. The macOS PTY tests cover the Rust side of the same interface.
import assert from "node:assert/strict"
import {readFileSync} from "node:fs"
import {test} from "node:test"
import {fileURLToPath} from "node:url"
import vm from "node:vm"

const filename = fileURLToPath(new URL("../src/ui/terminal.js", import.meta.url))
const source = readFileSync(filename, "utf8")
const userDir = "/test/Library/Fonts"

function fixture() {
    const fonts = new Map([["Stock", 0], ["Personal", 2]])
    const changes = []
    let current = "Stock"
    const tab = {
        tty: () => "/dev/ttys012",
        get fontName() {return () => current},
        set fontName(value) {
            changes.push(value)
            if (value !== "Rejected") current = value
        }
    }
    const desktop = {
        running: () => true,
        windows: () => [{tabs: () => [{tty: () => "/dev/ttys999"}, tab]}]
    }
    const context = {
        ObjC: {import: () => {}},
        $: {
            NSHomeDirectory: () => ({js: "/test"}),
            NSFont: {
                fontWithNameSize: name => ({
                    isNil: () => !fonts.has(name),
                    fontDescriptor: {objectForKey: () => name},
                }),
            },
            NSURL: {fileURLWithPath: path => path},
            CTFontManagerGetScopeForURL: url => fonts.get(url),
            CTFontManagerRegisterFontsForURL(url, scope) {
                if (url !== "Invalid") fonts.set(url, scope)
            },
            CTFontManagerUnregisterFontsForURL(url, scope) {
                assert.equal(scope,3)
                fonts.delete(url)
            },
        },
        Application: id => {
            assert.equal(id,"com.apple.Terminal")
            return desktop
        },
    }
    vm.runInNewContext(source,context,{filename})
    return {call:(...args)=>context.run(args), desktop,tab,fonts,changes}
}

test("uninstalled fonts are loaded only for the session and released after use",()=>{
    const {call,fonts,tab,changes} = fixture()
    const apply=["apply",tab.tty(),"","Regular","Regular","Bold","Bold"]
    assert.equal(call("installed","/different/home","Stock"),"false")
    assert.equal(call("installed",userDir,"Stock","Personal"),"true")
    assert.equal(call("installed",userDir,"Regular"),"false")
    assert.equal(call(...apply),"Stock")
    assert.equal(fonts.get("Regular"),3)
    assert.equal(fonts.get("Bold"),3)
    assert.equal(call("installed",userDir,"Regular"),"false")
    assert.equal(call(...apply),"Regular")
    assert.equal(call("restore",tab.tty(),"Regular","Stock"),"Regular")
    assert.equal(tab.fontName(),"Stock")
    assert.deepEqual(changes,["Regular","Stock"])
    call("unload","Bold","Regular","Stock","Personal")
    assert.deepEqual([...fonts.keys()],["Stock","Personal"])
})

test("preserves unrelated tabs and later changes in the target tab",()=>{
    const {call,desktop,tab,changes} = fixture()
    assert.throws(()=>call("apply","/dev/ttys123","","New"),/matching Terminal tab/)
    assert.throws(()=>call("restore",tab.tty(),"Other","New"),/outside/)
    desktop.running=()=>false
    assert.throws(()=>call("apply",tab.tty(),"","New"),/local Terminal/)
    assert.deepEqual(changes,[])
})

test("failed registration and rejected changes preserve the original font",()=>{
    const {call,tab,changes} = fixture()
    assert.throws(()=>call("apply",tab.tty(),"","Invalid","Invalid"),/activate/)
    assert.deepEqual(changes,[])
    assert.throws(()=>call("apply",tab.tty(),"","Rejected","Rejected","Bold","Bold"),/accept/)
    assert.deepEqual(changes,["Rejected","Stock"])
    assert.equal(tab.fontName(),"Stock")
})
