# Siphon

[Leia em Português](README.pt-BR.md)

Siphon is a desktop download manager for Windows and Linux built around a Rust transfer engine and a low-latency React interface. It targets the failure modes of traditional managers: stalled connections at the tail of a file, expiring signed URLs, lost progress and interfaces that degrade under concurrency.

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri 2](https://img.shields.io/badge/tauri-2-24C8DB.svg)](https://tauri.app/)
[![React 19](https://img.shields.io/badge/react-19-61DAFB.svg)](https://react.dev/)

## Overview & Key Capabilities

- **Multi-connection HTTP/HTTPS engine** written in Rust with dynamic chunk work-stealing: idle connections split and take over the slowest remaining ranges instead of waiting for a straggler.
- **Resilient resume** validated with `ETag` / `Last-Modified` and `If-Range`, so a changed resource is rejected instead of being stitched into a corrupted file.
- **Expired URL recovery**: replace the source URL and keep every downloaded chunk.
- **Integrity verification** with SHA-256 / MD5 on completion.
- **BitTorrent and magnet links** through an embedded [librqbit](https://github.com/ikatson/rqbit) session, driven by the same queue, pause/resume and speed limit as HTTP downloads.
- **Video and stream capture** with [yt-dlp](https://github.com/yt-dlp/yt-dlp) (and FFmpeg to merge separate video/audio tracks): paste a page URL and Siphon captures the media it finds. For YouTube links you choose **MP4 (video)** or **MP3 (audio only, needs FFmpeg)**.
- **Clipboard monitoring** that offers the detected URL instead of downloading it silently.
- **System tray**: closing the window keeps the engine and the clipboard watcher running.
- **Low-latency dark interface** with batched telemetry (5-10 Hz), virtualized queue, per-connection chunk map and an inspector drawer.

## Architecture

```
+------------------------------------------------------------------+
|  React 19 + TypeScript + Vite (src/)                              |
|  zustand stores - TanStack Virtual - DESIGN.md tokens             |
+--------------------------------+---------------------------------+
                                 | Tauri commands + batched events
+--------------------------------v---------------------------------+
|  src-tauri: Tauri 2 shell, IPC, system tray, clipboard watcher    |
+--------------------------------+---------------------------------+
+--------------------------------v---------------------------------+
|  siphon-queue: scheduling, concurrency, telemetry, hashing        |
+--------------------------------+---------------------------------+
+--------------------------------v---------------------------------+
|  siphon-core: DownloadEngine trait, EngineRouter, HTTP engine     |
+--------------------------------+---------------------------------+
|  siphon-torrent: librqbit      |  siphon-media: yt-dlp / FFmpeg  |
+--------------------------------+---------------------------------+
+--------------------------------v---------------------------------+
|  siphon-store: SQLite (WAL), downloads, chunks, settings          |
+------------------------------------------------------------------+
```

`siphon-core` knows nothing about Tauri, SQLite or the queue. It exposes the `DownloadEngine` contract and an `EngineRouter` that dispatches each download by protocol (HTTP, BitTorrent or media capture); `siphon-torrent` and `siphon-media` implement that same contract. `siphon-queue` owns orchestration and persistence, `siphon-store` owns the SQLite schema, and `src-tauri` is a thin shell over them.

## Prerequisites & Getting Started

### Prerequisites

- Rust stable toolchain (MSVC target on Windows)
- Node.js 22+
- Windows 10+: WebView2 and MSVC Build Tools
- Linux (Ubuntu 22.04+): `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, `build-essential`
- Optional, for video capture: `yt-dlp` and `ffmpeg` on the `PATH` (or point to them in Settings). Without FFmpeg, Siphon downloads the best single file that already holds video and audio.

The BitTorrent tests need IPv6 sockets (librqbit always opens an IPv6 tracker socket); on a host booted with IPv6 disabled they are skipped.

### Install and run

```bash
npm install
npm run tauri dev
```

### Tests

```bash
cargo test --workspace
npm test
```

### Production build

```bash
npm run tauri build
```

Artifacts: NSIS installer on Windows, AppImage and `.deb` on Linux.

## Roadmap

### v0.1

- Multi-connection HTTP/HTTPS engine with work-stealing
- Resume, retries and expired URL replacement
- Hash verification, queue persistence and system tray
- React interface with inspector and batched telemetry

### v0.2 (current)

- BitTorrent / Magnet support on the same engine contract
- Stream and video capture through yt-dlp / FFmpeg

Known limitations: torrents stop seeding once complete, playlists are not captured (only the single video), pausing a live stream resumes it as a new segment, and a local `.torrent` file must stay on disk until its download finishes.

### Next

- AI-assisted categorization and filename cleanup

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, architecture rules and the pull request flow. This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

Do not open public issues for vulnerabilities. See [SECURITY.md](SECURITY.md) for private reporting channels and scope.

## License

[Apache-2.0](LICENSE). Copyright 2026 Cauã Balzaneli.
