# Installing Kikitori

## Installing without paid signing

The builds are not signed by an identified developer, and the Mac app is not notarised. It has the free ad-hoc signature that Apple silicon requires. The one-line installers avoid the warnings, because macOS and Windows warn about files that a browser marked as downloaded, and `curl` and `irm` add no such mark:

```sh
curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh                                      # macOS and Linux
curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh -s -- --uninstall                    # keeps settings and language packs; --delete-data removes them
```

```powershell
irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1 | iex                                           # Windows
& ([scriptblock]::Create((irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1))) -Uninstall         # keeps settings and language packs; -DeleteData removes them
```

They install for the current user and need no administrator: `~/Applications/Kikitori.app` on macOS, `%LOCALAPPDATA%\Kikitori` on Windows, `~/.local/opt/kikitori` with a menu entry on Linux (the AppImage, unpacked, so it needs no FUSE). They check the download against the release's `SHA256SUMS`, which catches a damaged download but not a tampered release, since both come from the same place. Running one again updates the app: it asks a running copy to quit, replaces it and opens the new one.

Settings and language packs, which can be several gigabytes, are kept on update and uninstall. They are in `~/Library/Application Support/com.nitinnat.kikitori` on macOS, `%APPDATA%\com.nitinnat.kikitori` on Windows, and `~/.local/share/com.nitinnat.kikitori` and `~/.config/com.nitinnat.kikitori` on Linux.

Because an ad-hoc signature changes with every build, macOS will probably ask again to allow system-audio recording after each update.

## If you downloaded the file in a browser

- **macOS:** open the .dmg, drag Kikitori to Applications and open it. macOS says it could not verify the app: choose Done. Then System Settings, Privacy & Security, Open Anyway, and confirm.
- **Windows:** if the browser holds the file back, choose Keep. At "Windows protected your PC", choose More info, then Run anyway. The installer installs for you alone. Windows 11 with Smart App Control on blocks unsigned apps with no way past it, however they were installed.
- **Linux:** `sudo apt install ./<file>.deb`, or `chmod +x` the AppImage and run it. An AppImage needs FUSE; without it, `./<file>.AppImage --appimage-extract-and-run` starts it.

## Building from source

You need Rust and `cmake`.

```sh
cd app/src-tauri
cargo build --release
./target/release/overlay
```

`IMPLEMENTATION_LOG.md` has the commands for running with a pack under development and for packaging the app.

## Cutting a release

1. Set `version` in `app/src-tauri/tauri.conf.json`, the only place it is kept, and merge that to `main`.
2. The `desktop` workflow builds on pushes to `main` that touch the app, the crates or the scripts; it can also be run by hand from the Actions tab. It builds a .dmg for Apple silicon and Intel Macs, a per-user installer for Windows, and an AppImage and .deb for Linux, each with a `SHA256SUMS`, installs and removes each one with the install scripts, and keeps the files for 14 days.
3. Run the `release` workflow with the id of a finished, green `desktop` run of `main` (the workflow's token cannot tag a commit whose workflow files differ from `main`'s) and the tag `v` plus the version, such as `v0.1.0`. It checks that the run passed on every system and that the tag matches the version, verifies every file against its checksum, joins the lists into one `SHA256SUMS` and drafts a release with the files and both install scripts.
4. Read the draft and publish it. The install scripts fetch from the latest published release.
