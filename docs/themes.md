# Terminal themes

Press **Ctrl+P**, type `theme` and press **Enter**. While browsing, **:** opens the same palette. **↑/↓** or **j/k** previews each theme on the current view. The number keys jump to an entry, with **0** for GitHub Light. The picker opens on your current choice, so **Enter** without a move changes nothing. **Enter** saves the preview for future sessions. **Esc** restores the starting theme. **m** previews monochrome and **a** previews automatic selection. To compare all ten palettes with [seven bundled fonts](fonts.md), run `archsh gallery`.

Use a theme for one session with `archsh --theme tokyo-night demo --question`. Use `archsh theme nord` to save a preference. Show the effective theme with `archsh theme`, list names with `archsh theme list` and return to automatic selection with `archsh theme reset`.

## Selection

The command-line choice takes priority, followed by `ARCHSH_THEME`, the saved setting, then `auto`. The user setting is a single name stored in `~/Library/Application Support/architecture.sh/theme` or `$ARCHSH_HOME/theme`. The picker can change the current session even when started with a flag. Flags or environment overrides apply again on the next launch.

Automatic selection uses Catppuccin Mocha, or monochrome when `NO_COLOR` is nonempty. An explicit theme, including a saved choice, enables colors even with `NO_COLOR`. Select `mono` for text emphasis without colors. Nothing edits the shell profile or project. CLI exports, Markdown and JSON stay plain text.

The renderer uses RGB on terminals advertising 24-bit support. Apple Terminal and other terminals without a true-color indication use the fixed xterm 256-color palette. Color roles cover the canvas, side panel, prompt, assignment state, active connections, headings and proposed changes. The renderer adjusts foreground shades as needed for a minimum 4.5 to 1 contrast on both surfaces in the reference palettes. Actual display depends on the terminal profile. Double borders, heavy connections, text labels, state marks and selection markers remain in monochrome.

## Palette sources and licenses

These ten adaptations map selected upstream colors to terminal roles. Each source link pins the inspected revision. The application stores the palette values locally and makes no network requests to switch themes. Tokyo Night adapts the Night variant from Folke Lemaitre's project. GitHub Light uses the GitHub Primer colors distributed with github-nvim-theme. Both MIT notices for that file are included.

| Appearance | Theme | Command name | Upstream palette | Terms |
| --- | --- | --- | --- | --- |
| Dark | Catppuccin Mocha | `catppuccin` | [catppuccin/palette](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json) | [MIT](theme-licenses/catppuccin.txt) |
| Dark | Tokyo Night | `tokyo-night` | [folke/tokyonight.nvim](https://github.com/folke/tokyonight.nvim/blob/d22bc9dfa46761758f9e6a92cec6b490a78f49f8/extras/lua/tokyonight_night.lua) | [Apache 2.0](theme-licenses/tokyo-night.txt) |
| Dark | Dracula | `dracula` | [dracula/dracula-theme](https://github.com/dracula/dracula-theme/blob/f7dd2bb6a8a35637a398e8a8a3a0bab5174aa18d/README.md) | [MIT](theme-licenses/dracula.txt) |
| Dark | Nord | `nord` | [nordtheme/nord](https://github.com/nordtheme/nord/blob/1cef71605416a222e57225b544540ce0fcec18d4/src/nord.css) | [MIT](theme-licenses/nord.txt) |
| Dark | Gruvbox Dark | `gruvbox` | [ellisonleao/gruvbox.nvim](https://github.com/ellisonleao/gruvbox.nvim/blob/48262cda6a8a921b159c8ec3e21b48ccd870b7b2/lua/gruvbox.lua) | [MIT](theme-licenses/gruvbox.txt) |
| Dark | One Dark | `one-dark` | [navarasu/onedark.nvim](https://github.com/navarasu/onedark.nvim/blob/8bdecba8ab17ce2736e878631e9b2e2b433998ac/lua/onedark/palette.lua) | [MIT](theme-licenses/one-dark.txt) |
| Dark | Kanagawa Wave | `kanagawa` | [rebelot/kanagawa.nvim](https://github.com/rebelot/kanagawa.nvim/blob/bb85e4bfc8d89b0e62c8fa53ccdd13d12e2f77b3/lua/kanagawa/colors.lua) | [MIT](theme-licenses/kanagawa.txt) |
| Light | Solarized Light | `solarized` | [altercation/solarized](https://github.com/altercation/solarized/blob/62f656a02f93c5190a8753159e34b385588d5ff3/README.md) | [MIT](theme-licenses/solarized.txt) |
| Light | Rosé Pine Dawn | `rose-pine` | [rose-pine/palette](https://github.com/rose-pine/palette/blob/92af52b465ab6e47437aca223c9b8d3009a2023b/palette.json) | [MIT](theme-licenses/rose-pine.txt) |
| Light | GitHub Light | `github-light` | [projekt0n/github-nvim-theme](https://github.com/projekt0n/github-nvim-theme/blob/c106c9472154d6b2c74b74565616b877ae8ed31d/lua/github-theme/palette/primitives/light.lua) | [MIT](theme-licenses/github-light.txt) |

The [third-party notices](../THIRD-PARTY-NOTICES.txt) accompany the binary and source packages. Theme names identify the upstream projects.
