# tileherd

**Auto-arrange your AI agent terminals and desktop apps into your own split layouts.**

Running five Claude Code / Codex / Gemini CLI sessions in your terminal next to the Claude, ChatGPT and Gemini desktop apps? tileherd keeps them tiled for you — without replacing your desktop with a tiling window manager. It only touches the apps you choose.

> Platforms: **Windows** 10/11, **macOS** 11+ (Accessibility API, experimental — not yet field-tested), **Linux** X11 sessions (EWMH window managers: GNOME on Xorg, KDE, Xfce, Cinnamon, MATE, Openbox, i3 …). Wayland is not supported yet — see [docs/PLATFORMS.md](docs/PLATFORMS.md).

![Settings – apps](docs/images/settings-apps.png)

## Features

- **Rule-based**: manage only the apps you pick (by executable, title, or class). Everything else is left alone.
- **Auto layout**: splits each monitor by window count (3 → three columns, 5 → 3 + 2, 10 → 3/3/4). Portrait monitors flip rows and columns.
- **Your own layouts**: equal grids or free ratio zones (`[x, y, w, h]`), cycled with a hotkey.
- **Re-fills on change**: when a managed window opens, closes or minimizes, the rest re-tile.
- **Drag to swap** (Windows): drop a managed window onto another zone to swap places.
- **Terminal font fitting**: Windows Terminal font size follows each zone's width, with global +/- hotkeys.
- **Settings app**: pick apps from currently open windows, edit layouts with thumbnails and live preview, rebind every hotkey by pressing it.
- **Hotkey conflict check**: flags combos used twice (swap or disable in one click; saving is blocked until resolved) and combos already taken by Windows or other apps.
- **Light**: single small executable, near-zero idle CPU. Aligns to visible frames (no shadow gaps). Launching it again while it runs opens the settings window.

## Install

Grab a build from [Releases](https://github.com/BAEM1N/tileherd/releases):

| OS | Files |
|---|---|
| Windows (x64, arm64) | `…-setup.exe` installer, portable `.exe`, `.zip` |
| macOS (Apple Silicon + Intel) | `…-macos-universal.dmg` — drag tileherd to Applications |
| Linux (x86_64, aarch64) | `.deb`, or `.tar.gz` with `install.sh` (installs to `~/.local`) |

**macOS first run.** Builds are not notarized yet, so macOS blocks the first launch. Right-click tileherd.app → Open, or run `xattr -dr com.apple.quarantine /Applications/tileherd.app`. Then allow it in System Settings → Privacy & Security → **Accessibility** (the menu bar icon shows a reminder until you do). Updating to a new build may require toggling that permission off and on.

**Linux.** Log in to an X11 (Xorg) session. GNOME needs the AppIndicator extension to show the tray icon; hotkeys work without it.

Or build from source:

```powershell
cargo build --release
.\target\release\tileherd.exe            # tray app
.\target\release\tileherd.exe settings   # settings window
```

winget / Scoop manifests are in [packaging/](packaging/).

## Default hotkeys (Ctrl+Alt + …, all rebindable)

| Key | Action |
|---|---|
| A | Arrange now |
| L / Shift+L | Next / previous layout |
| 1–9 | Move focused window to zone N (swap) |
| → / ← | Swap with next / previous zone |
| Enter | Move to zone 1 (main) |
| M | Move to next monitor |
| X | Stop managing focused window |
| Space | Show zone numbers |
| T | Toggle auto-arrange |
| = / - / 0 | Terminal font bigger / smaller / reset (all windows) |
| S | Open settings |
| R | Reload config |

## CLI

```
tileherd                     run in tray
tileherd settings            settings window
tileherd list                list windows (● = managed) — handy for writing rules
tileherd arrange [layout]    arrange once and exit
tileherd config              print config path
```

Config lives in `%APPDATA%\tileherd\config.toml` (macOS: `~/Library/Application Support/tileherd`, Linux: `~/.config/tileherd`).

## Limitations

- Windows: windows of elevated (admin) processes can only be moved if tileherd also runs elevated.
- Terminal font fitting and the zone number overlay are Windows-only for now. Drag to swap needs Windows.
- macOS: native full-screen windows and other Spaces are left alone. Linux: Wayland sessions are not supported yet.
- Windows Terminal tabs share one window. Open a new window (Ctrl+Shift+N) per agent to give each its own zone.
- Zone borders cannot be dragged to resize yet.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
