# Bundled fonts

**JetBrains Mono Nerd Font is the project default.** Each `archsh` executable contains regular and bold files for all seven families. The installer, source build, offline demo and gallery use the same files. No Homebrew casks or font downloads are required.

## Choose a font

1. Press **Ctrl+P**, type `font`, and press **Enter**. While browsing, **:** opens the same command palette. Search for a name such as `Cascadia` to jump to a specific family. The palette also accepts CLI names such as `fira-code-nerd`.
2. Select a font with **↑/↓**, **j/k** or a number. **0** keeps your terminal’s original font.
3. **Enter** saves the preference. **Esc** cancels the preview. From the palette, search for `gallery` to compare all seven fonts and ten themes on the map, reply and revision screens.

The gallery opens in your browser and loads local fonts directly. Its selections are temporary. To take a copy to another computer, run `archsh gallery ./preview` and copy the whole directory. Open `index.html` inside that directory.

| Key | Font | CLI name | Exact family in a terminal profile |
| --- | --- | --- | --- |
| 1 | JetBrains Mono Nerd Font | `jetbrains-mono-nerd` | `JetBrainsMono Nerd Font` |
| 2 | Fira Code Nerd Font | `fira-code-nerd` | `FiraCode Nerd Font` |
| 3 | CaskaydiaCove Nerd Font | `caskaydia-cove-nerd` | `CaskaydiaCove Nerd Font` |
| 4 | JetBrains Mono | `jetbrains-mono` | `JetBrains Mono` |
| 5 | Fira Code | `fira-code` | `Fira Code` |
| 6 | Cascadia Code | `cascadia-code` | `Cascadia Code` |
| 7 | IBM Plex Mono | `ibm-plex-mono` | `IBM Plex Mono` |
| 0 | Terminal’s own font | `terminal` | Leave the profile as it is |

## Apple Terminal

For a local, direct Apple Terminal session, the app identifies its tab by terminal device. It uses the tab’s existing font size and changes only the font name. Existing faces take precedence. When a face is missing, architecture.sh extracts the bundled files into its versioned cache and registers it with [Core Text for the login session](https://developer.apple.com/documentation/coretext/ctfontmanagerscope/session). The typeface may be available to other apps while registered. The app leaves saved profiles and other tabs alone.

On a normal exit, the app restores the tab’s original font unless you changed it independently. The last active instance sharing a cache unregisters temporary faces. A forced kill can skip cleanup. In that case, open a fresh tab. Temporary registrations expire at logout.

macOS may ask to allow [Automation](https://support.apple.com/guide/mac-help/allow-apps-to-automate-and-control-other-apps-mchl108e1718/mac). If access is unavailable, the dashboard continues in the terminal’s own font. Run `archsh --font terminal demo` to skip automatic font changes for one session or `archsh font terminal` to save that choice.

## Other terminals, multiplexers and remote connections

The terminal application renders the characters. For a terminal that controls its own font, follow these steps on the machine displaying the terminal.

1. Choose **Ctrl+P** → **Appearance** → **Font** → **Change font**, or search for `font`. Highlight a family and press **i**. Review the installation prompt and press **Enter** to install or **Esc** to go back. The equivalent shell command is `archsh font install jetbrains-mono-nerd`.
2. Select the exact profile family from the table. Restart the terminal if it caches its font list. For example, use the font selector in [iTerm2’s profile text settings](https://iterm2.com/documentation-preferences-profiles-text.html), set [Ghostty’s font-family](https://ghostty.org/docs/config/reference#font-family) to `JetBrainsMono Nerd Font`, or set [VS Code’s terminal font](https://code.visualstudio.com/docs/terminal/appearance) to that name.
3. Save your choice in architecture.sh with **Enter**. The font picker reports when the emulator controls the display. A saved preference alone cannot change those profiles.

On macOS, explicit installation writes to `~/Library/Fonts`. Existing files with different contents are preserved. User-installed fonts remain available to other programs after you close or uninstall architecture.sh. To remove an installed family, use Font Book. In SSH, run the installer on the computer running the terminal. The remote process cannot set a local profile. The automatic tab integration also skips tmux and screen.

## Commands and precedence

```sh
archsh font
archsh font list
archsh font fira-code
archsh --theme tokyo-night --font jetbrains-mono-nerd demo --question
archsh font export ./font-files ibm-plex-mono
archsh gallery
archsh font reset
```

The launch flag overrides `ARCHSH_FONT`, then the saved preference, then the built-in default. The stored setting is a single font name at `$ARCHSH_HOME/font`. The usual app directory is `~/Library/Application Support/architecture.sh`. The cache is in `fonts/<version>` within that directory. Preferences stay out of project files, plans, model requests and approval digests. Both `font install` and `font export DIR` accept an optional family name and otherwise use the current preference. The export includes regular and bold TrueType files and license notices.

## Sources and licenses

[The asset manifest](../assets/fonts/manifest.json) records upstream archives, versions and SHA-256 digests for every archive and individual file. The project keeps the distributed font files unmodified. They retain their own licenses. The binary release includes the notices in `THIRD-PARTY-NOTICES.txt`.

- [Nerd Fonts 3.5.1](https://github.com/ryanoasis/nerd-fonts/releases/tag/v3.5.1) supplies the three patched families. See the [project license](font-licenses/NerdFonts.txt) and [icon attributions](font-licenses/NerdFontIcons.txt).
- [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304) uses the [SIL Open Font License](font-licenses/JetBrainsMono.txt).
- [Fira Code](https://github.com/tonsky/FiraCode/releases/tag/6.2) uses the [SIL Open Font License](font-licenses/FiraCode.txt).
- [Cascadia Code](https://github.com/microsoft/cascadia-code/releases/tag/v2407.24) uses the [SIL Open Font License](font-licenses/CascadiaCode.txt).
- [IBM Plex Mono](https://github.com/IBM/plex/releases/tag/%40ibm%2Fplex-mono%402.5.0) uses the [SIL Open Font License](font-licenses/IBMPlexMono.txt).
