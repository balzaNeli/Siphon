<p align="center">
  <img src="icons/siphon_symbol.png" width="120" alt="Siphon">
</p>

<h1 align="center">Siphon</h1>

<p align="center">
  <b>Every connection. Every byte.</b><br>
  The fast, resilient, open-source download manager for Windows and Linux.
</p>

<p align="center">
  <a href="https://github.com/balzaNeli/Siphon/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/balzaNeli/Siphon?style=flat-square"></a>
  <a href="https://github.com/balzaNeli/Siphon/actions"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/balzaNeli/Siphon/ci.yml?style=flat-square"></a>
  <a href="LICENSE"><img alt="Apache-2.0 License" src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/Windows%20·%20Linux-555?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/rust-stable-orange?style=flat-square">
  <img alt="Tauri 2" src="https://img.shields.io/badge/tauri-2-24C8DB?style=flat-square">
  <img alt="React 19" src="https://img.shields.io/badge/react-19-61DAFB?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/balzaNeli/Siphon/releases/latest"><b>Download</b></a> ·
  <a href="#build-from-source"><b>Build&nbsp;from&nbsp;source</b></a> ·
  <a href="#architecture"><b>Architecture</b></a> ·
  <a href="#roadmap"><b>Roadmap</b></a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="README.pt-BR.md">Português&nbsp;(BR)</a> ·
  <a href="#license"><b>License</b></a>
</p>

---

Siphon is a desktop download manager for Windows and Linux built around a Rust transfer
engine and a low-latency React interface. It targets the failure modes of traditional
managers: stalled connections at the tail of a file, expiring signed URLs, lost progress and
interfaces that degrade under concurrency.

Free, open source, no ads, no accounts, no telemetry.

## Why Siphon

| | |
|---|---|
| **Never wait on a straggler** | Idle connections split and take over the slowest remaining ranges instead of waiting for one slow socket. |
| **Resilient resume** | Progress is validated with `ETag` / `Last-Modified` and `If-Range`, so a changed resource is rejected instead of being stitched into a corrupted file. |
| **Expired URL recovery** | Replace the source URL and keep every chunk already downloaded. |
| **Integrity checks** | SHA-256 / MD5 verification on completion. |
| **Torrents too** | BitTorrent and magnet links through an embedded [librqbit](https://github.com/ikatson/rqbit) session, sharing the same queue, pause/resume and speed limit as HTTP downloads. |
| **Video & streams** | Capture media with [yt-dlp](https://github.com/yt-dlp/yt-dlp) (and FFmpeg to merge separate video/audio tracks). For YouTube, pick **MP4 (video)** or **MP3 (audio only)**. |
| **Clipboard monitor** | Offers the detected URL instead of downloading it silently. |
| **System tray** | Closing the window keeps the engine and the clipboard watcher running. |
| **Low-latency UI** | Batched telemetry (5–10 Hz), a virtualized queue, a per-connection chunk map and an inspector drawer, all in a calm dark interface. |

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

`siphon-core` knows nothing about Tauri, SQLite or the queue. It exposes the
`DownloadEngine` contract and an `EngineRouter` that dispatches each download by protocol
(HTTP, BitTorrent or media capture); `siphon-torrent` and `siphon-media` implement that same
contract. `siphon-queue` owns orchestration and persistence, `siphon-store` owns the SQLite
schema, and `src-tauri` is a thin shell over them.

## Build from source

### Prerequisites

- Rust stable toolchain (MSVC target on Windows)
- Node.js 22+
- Windows 10+: WebView2 and MSVC Build Tools
- Linux (Ubuntu 22.04+): `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, `build-essential`
- Optional, for video capture: `yt-dlp` and `ffmpeg` on the `PATH` (or point to them in Settings). Without FFmpeg, Siphon downloads the best single file that already holds video and audio.

The BitTorrent tests need IPv6 sockets (librqbit always opens an IPv6 tracker socket); on a
host booted with IPv6 disabled they are skipped.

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

### v0.2

- BitTorrent / Magnet support on the same engine contract
- Stream and video capture through yt-dlp / FFmpeg

### v0.3.1

- Command palette, multi-selection batch actions, context menu, and taskbar progress
- Sonner toasts and native OS drag-and-drop support
- Security hardening (drop-scoped `.txt` reading, validated destination dirs, UPnP opt-in)

### [v0.3.2](https://github.com/balzaNeli/Siphon/releases/tag/v0.3.2) (current)

- Import lists up to 8 MiB. A failed file no longer stops the batch, and each YouTube link gets its own format choice.
- Media tool failures now surface in the app. Closing the app from the tray pauses active downloads and leaves waiting items queued.
- See the [audit and regression results](docs/security-and-quality/AUDITORIA_1.md).

Known limitations: torrents stop seeding once complete, playlists are not captured (only
the single video), pausing a live stream resumes it as a new segment, and a local `.torrent`
file must stay on disk until its download finishes.

### Next

- AI-assisted categorization and filename cleanup

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, architecture rules and the pull request
flow. This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).

If Siphon saves you time, **a star on this repo helps more people find it.**

## Security

Do not open public issues for vulnerabilities. See [SECURITY.md](SECURITY.md) for private
reporting channels and scope.

## License

[Apache-2.0](LICENSE). Copyright 2026 Cauã Balzaneli.
