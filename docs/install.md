# Install details

The [README](../README.md#install) has the one line that most people need. This page has the other cases.

## What the line does

```sh
curl -fsSL https://github.com/canartuc/architecture.sh/releases/latest/download/install.sh | sh
```

1. It gets the installer of the latest release. Each installer holds one version and the SHA-256 of the archive for that version.
2. The installer downloads the archive from the same release and compares the SHA-256.
3. It checks the signature, the version and the license text of the executable.
4. It puts the files in `~/.local/lib/archsh/VERSION` and links `~/.local/bin/archsh` to the executable.
5. It prints the two lines that put `~/.local/bin` on your PATH, if the folder is not there.

The installer changes no shell profile, needs no administrator password and sends no data. A failed check leaves an existing installation as it was.

To read the installer first, download it, read it, and then run it:

```sh
curl -fsSLO https://github.com/canartuc/architecture.sh/releases/latest/download/install.sh
less install.sh
sh install.sh
```

## Options

| Task | Command |
| --- | --- |
| Install in a different folder | `sh install.sh --prefix /absolute/path` |
| Install from an archive that you downloaded | `sh install.sh --archive archsh-vVERSION-aarch64-apple-darwin.tar.gz` |
| Remove the app | `sh install.sh --uninstall` |

With the pasted line, put the options after `sh -s --`:

```sh
curl -fsSL https://github.com/canartuc/architecture.sh/releases/latest/download/install.sh | sh -s -- --uninstall
```

The `ARCHSH_PREFIX` variable sets the folder when there is no `--prefix` option.

## Update and removal

An update installs the new version and moves the link. The files of the earlier version stay until you remove the app.

Removal deletes each version that an installer put in the folder, and the link. It works with the installer of any version. Removal keeps these items:

- Your history, preferences, caches, worktrees and evidence in `~/Library/Application Support/architecture.sh`. Back up the results that you want before you delete that folder.
- The fonts that you installed from the app.

## A Mac with no network

1. On a Mac with a network, download `archsh-vVERSION-aarch64-apple-darwin-offline.zip` from the [releases page](https://github.com/canartuc/architecture.sh/releases).
2. Copy the file to the other Mac and unpack it.
3. Open Terminal in the unpacked folder and run `sh install.sh`.

The installer uses the archive in the same folder. `shasum -a 256 -c SHA256SUMS` checks the files of the package. The fonts, the offline sample and the gallery are in the executable.

A local archive is copied without the quarantine mark of a browser download. The SHA-256 alone decides whether the installer trusts the archive.

## Build from source

The builds are ad-hoc signed for Apple Silicon. They have no Apple Developer ID notarization. If your policy requires trusted binaries, build the app with stable Rust, the Command Line Tools and Git:

```sh
cargo build --release --locked
./target/release/archsh demo
```

In a checkout with a release build, `scripts/package.sh` writes the archives to `dist/`, and `sh install.sh` installs the archive that it finds there.
