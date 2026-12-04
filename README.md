<div align="center">

# RustTorrent

**A lightweight, single-binary BitTorrent desktop client for Windows — built in Rust with a clean, minimal macOS-inspired interface.**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?logo=windows)](https://www.microsoft.com/windows)
[![GUI](https://img.shields.io/badge/UI-egui%20%2F%20eframe%200.38-0A84FF)](https://github.com/emilk/egui)
[![Engine](https://img.shields.io/badge/Engine-librqbit%209.1-30D158)](https://github.com/ikatson/rqbit)

</div>

---

## Overview

**RustTorrent** pairs a fast, asynchronous BitTorrent engine (`librqbit`) with an immediate-mode native GPU desktop UI (`eframe` / `egui`). It compiles down to a single standalone Windows executable with low memory overhead, crisp typography, and zero runtime dependencies.

## Features

### Adding & Managing Torrents
- **Multiple Input Methods**: Open `.torrent` files via file picker, **drag-and-drop** directly onto the window, or add **Magnet links**, `.torrent` URLs, and 40-character info hashes.
- **Pre-Download Preview & File Selection**: Inspect torrent metadata and choose which files and destination folder to download before starting.
- **Live File Selection**: Toggle individual files on or off even after a torrent has been added.
- **Full Lifecycle Control**: Pause or resume single torrents or all torrents at once, remove from the list or delete downloaded files from disk, open output folders, and copy info hashes via context menu.
- **CLI Integration**: Launch with `.torrent` paths or `magnet:` / `http(s):` URLs as command-line arguments.

### BitTorrent Engine
- Powered by **`librqbit` 9.1** running on a dedicated multi-threaded Tokio runtime isolated from the UI thread.
- **Full Protocol Support**: DHT (trackerless peer discovery), HTTP/HTTPS/UDP trackers, Local Service Discovery (LSD), and automatic UPnP port forwarding.
- **Fastresume & Session Persistence**: Automatically restores active, paused, and seeding torrents across restarts.
- **Live Bandwidth Throttling**: Configure global download and upload rate limits (`KiB/s`) with immediate effect.

### Design & Ergonomics
- **Clean, Minimal macOS-Inspired UI**: Layered neutral surfaces, hairline dividers, pill status badges, capsule progress bars, segmented controls, and a Finder-style sidebar.
- **Dark & Light Modes**: Instant theme switching persisted across sessions.
- **Bilingual UI (`EN` / `VI`)**: One-click switching between English and Vietnamese, with native Windows font loading (`SegUIVar` / `Segoe UI` + `Consolas`) for full glyph and diacritic support.
- **Resizable Inspector Drawer**: View **General** stats, **Files** progress/selection, and live **Peers** (`TCP` / `uTP` / `SOCKS`, client name, transfer counters).
- **Instant Search & Sorting**: Filter by status (`All`, `Downloading`, `Seeding`, `Paused`, `Error`), search by name, and sort by name, progress, speed, size, or status.

---

## Getting Started

### Prerequisites
- **OS**: Windows (`x86_64-pc-windows-msvc`)
- **Toolchain**: [Rust & Cargo](https://rustup.rs/) (supports Rust 2024 edition; uses Windows Schannel for TLS, so no OpenSSL install is required)

### Clone & Build

```powershell
git clone https://github.com/sdvn89/rusttorrent.git
cd rusttorrent

# Run in debug mode
cargo run

# Build optimized single-binary release executable
cargo build --release
```

The compiled release binary is located at:

```text
target\release\rust-torrent.exe
```

### Command-Line Usage

You can pass one or more `.torrent` file paths or magnet/HTTP URLs directly when launching:

```powershell
.\target\release\rust-torrent.exe "C:\path\to\file.torrent"
.\target\release\rust-torrent.exe "magnet:?xt=urn:btih:..."
```

---

## Configuration & Data Storage

All user preferences can be edited from the **Settings** dialog (`settings.json`):

| Setting | Description | Notes |
| --- | --- | --- |
| **Default download folder** | Destination directory for new torrents | Defaults to the user's `Downloads` folder |
| **Download / Upload limit** | Global speed cap in `KiB/s` (`0` = unlimited) | Applied immediately without restart |
| **Listen port** | Incoming TCP peer port (`0` = automatic) | Takes effect on next app launch |
| **Enable DHT / UPnP** | Toggle trackerless discovery & router mapping | Takes effect on next app launch |
| **Language / Theme** | `VI` / `EN` and `Dark` / `Light` | Applied immediately |

Configuration and session persistence files are stored under Windows Local AppData:

```text
%LOCALAPPDATA%\rusttorrent\RustTorrent\data\
├── settings.json
└── session\
```

---

## Architecture

```text
src/
├── main.rs      # Entry point, tracing setup, CLI argument forwarding, eframe window config
├── app.rs       # Immediate-mode UI: toolbar, sidebar, torrent list, inspector drawer, modals, drag & drop
├── theme.rs     # macOS-inspired Dark/Light palettes, typography loader, and custom minimal widgets
├── engine.rs    # Dedicated Tokio worker wrapping librqbit Session/Api, snapshots, and async commands
├── config.rs    # AppSettings serialization, defaults, and Windows AppData path resolution
├── format.rs    # Binary byte sizes, transfer speeds, durations, and share ratio formatters
└── i18n.rs      # Strongly-typed English (EN) and Vietnamese (VI) UI string tables
```

---

## Tech Stack

| Crate | Purpose |
| --- | --- |
| [`eframe`](https://crates.io/crates/eframe) / [`egui`](https://crates.io/crates/egui) / [`egui_extras`](https://crates.io/crates/egui_extras) | Native GPU-accelerated desktop GUI (`wgpu`) & table views |
| [`librqbit`](https://crates.io/crates/librqbit) | BitTorrent protocol engine (DHT, trackers, LSD, UPnP, fastresume) |
| [`tokio`](https://crates.io/crates/tokio) | Multi-threaded async runtime for the background engine |
| [`rfd`](https://crates.io/crates/rfd) | Native Windows file and folder picker dialogs |
| [`directories`](https://crates.io/crates/directories) | Standard Windows Known Folder & AppData paths |
| [`open`](https://crates.io/crates/open) | Opening downloaded folders in Windows Explorer |
| [`serde`](https://crates.io/crates/serde) / [`serde_json`](https://crates.io/crates/serde_json) | Settings serialization |
| [`tracing`](https://crates.io/crates/tracing) / [`tracing-subscriber`](https://crates.io/crates/tracing-subscriber) | Structured diagnostics & logging |

---

## Development

```powershell
# Run unit tests
cargo test

# Lint with strict Clippy checks
cargo clippy --all-targets -- -D warnings

# Build stripped size-optimized release binary
cargo build --release
```

---

## Contributing

Contributions are welcome!

1. Fork the repository and create a feature branch (`git checkout -b feat/my-feature`).
2. Ensure `cargo test` and `cargo clippy --all-targets -- -D warnings` pass cleanly.
3. Open a Pull Request describing your changes.
