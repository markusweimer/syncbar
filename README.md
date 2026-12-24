# SyncBar

> ⚠️ **AI-developed, work in progress.**
> This project was written with [Claude Code](https://claude.ai/code) (Anthropic).
> The code is experimental and not yet ready for production use.
> Expect bugs, incomplete features, and breaking changes.

A native macOS menu-bar application for [Syncthing](https://syncthing.net/), written in Rust.

It aims to be a lightweight replacement for the existing [syncthing-macos](https://github.com/syncthing/syncthing-macos) wrapper, built on [iced](https://github.com/iced-rs/iced) instead of a WebView.

## Installation

### Homebrew (recommended)

```sh
brew tap markusweimer/syncbar
brew install --cask syncbar
```

Homebrew will install [Syncthing](https://syncthing.net/) as a dependency if it is not already present.

**First launch:** macOS may block the app because it is not signed by an identified developer. To allow it:

- Right-click `SyncBar.app` in `/Applications`, choose **Open**, then click **Open** in the dialog, or
- Run: `xattr -d com.apple.quarantine /Applications/SyncBar.app`

## Features

- Menu bar icon with status color (idle / syncing / error / paused / disconnected)
- Context menu: Show Window, Open Web UI, folder shortcuts, Pause All, Resume All, Rescan All, Restart, Quit
- Main window: folder list with status badges and completion percentage, device list with connection indicators
- Folder management: add, edit (label, path, type, sharing, rescan interval), and delete folders
- Device info window: uptime, transfer totals, local file count, listener and discovery status
- Automatically starts and manages the Syncthing daemon; finds it via Homebrew or `$PATH`; coexists with an already-running instance
- `LSUIElement` mode — no Dock icon, no app switcher entry

## Building from source

### Requirements

- macOS 13 or later (Apple Silicon or Intel)
- Rust toolchain (`rustup` recommended)
- Syncthing on `$PATH` (e.g. `brew install syncthing`)

### Steps

```sh
# Debug build + app bundle
make bundle

# Release build + app bundle
make bundle-release

# Build and launch immediately
make run

# Build release and copy to /Applications
make install
```

The resulting app bundle is written to `target/debug/SyncBar.app` (or `target/release/`).

## Architecture

| Crate | Purpose |
|---|---|
| [iced 0.14](https://github.com/iced-rs/iced) | GUI framework (MVU, `iced::daemon` for menu-bar mode) |
| [muda 0.22](https://github.com/tauri-apps/muda) | Native NSMenu for the status-bar context menu |
| [objc2](https://github.com/madsmtm/objc2) | Direct Objective-C bindings for `NSStatusItem` / `NSImage` |
| [reqwest 0.13](https://github.com/seanmonstar/reqwest) | HTTP client for the Syncthing REST API |
| [roxmltree 0.21](https://github.com/RazrFalcon/roxmltree) | Parses `config.xml` to read the API key |
| [tokio 1](https://tokio.rs/) | Async runtime |

The app uses `iced::daemon` (not `iced::application`) so the event loop keeps running with no windows open — the standard pattern for a macOS menu-bar-only app.

## Status

- [x] Phase 0 — Menu bar icon + context menu
- [x] Phase 1 — Main window: folder list, device list, action buttons
- [x] Phase 2 — Live updates via Syncthing event long-poll
- [x] Device info window — uptime, transfer totals, local files, listeners, discovery
- [x] Folder CRUD — add, edit, and delete folders from the native UI
- [ ] Phase 3 — Folder ignore patterns
- [ ] Phase 4 — Device detail / edit / pending device flow
- [ ] Phase 5 — Settings (GUI, Connections, Advanced)
- [ ] Phase 6 — Log viewer, recent changes
- [ ] Phase 7 — Polish, login item, code signing

## License

Apache 2.0 — see [LICENSE](LICENSE).

Syncthing itself is licensed under the MPL-2.0 and is not bundled with this app; it is installed separately as a dependency.
