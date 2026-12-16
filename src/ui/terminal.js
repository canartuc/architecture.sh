// Executed by macOS osascript. Values from the shell are argv entries, never code.
ObjC.import('AppKit')
ObjC.import('CoreText')

const session = 3 // kCTFontManagerScopeSession

function present(name) {
    return !$.NSFont.fontWithNameSize(name, 14).isNil()
}

function register(name, path) {
    if (present(name)) return
    const url = $.NSURL.fileURLWithPath(path)
    $.CTFontManagerRegisterFontsForURL(url, session, null)
    if (!present(name)) throw Error('Could not activate the bundled font')
}

function run(args) {
    if (args[0] === 'installed') {
        if (args[1] !== $.NSHomeDirectory().js + '/Library/Fonts') return 'false'
        return String(args.slice(2).every(name => {
            const font = $.NSFont.fontWithNameSize(name, 14)
            if (font.isNil()) return false
            const url = font.fontDescriptor.objectForKey($.NSFontURLAttribute)
            return $.CTFontManagerGetScopeForURL(url) !== session
        }))
    }
    if (args[0] === 'unload') {
        // Only URLs in the application's cache, after the last tab releases it.
        for (const path of args.slice(1)) {
            const url = $.NSURL.fileURLWithPath(path)
            if ($.CTFontManagerGetScopeForURL(url) === session) {
                $.CTFontManagerUnregisterFontsForURL(url, session, null)
            }
        }
        return
    }

    const [mode, device, expected, requested, regularFile, bold, boldFile] = args
    const terminal = Application('com.apple.Terminal')
    if (!terminal.running()) throw Error('No local Terminal session')
    // A front window or selected tab can change while the user is typing.
    for (const window of terminal.windows()) {
        for (const tab of window.tabs()) {
            if (tab.tty() !== device) continue
            const current = tab.fontName()
            if (expected && current !== expected) throw Error('Tab font changed outside architecture.sh')
            if (mode === 'apply') {
                register(requested, regularFile)
                register(bold, boldFile)
            }
            if (requested !== current) {
                try {
                    tab.fontName = requested
                    if (tab.fontName() !== requested) throw Error('Terminal did not accept the font')
                } catch (error) {
                    tab.fontName = current
                    throw error
                }
            }
            return current
        }
    }
    throw Error('No matching Terminal tab')
}
