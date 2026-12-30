# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.2] - 2026-12-30

### Fixed

- Keep valid items when a list fails to load and prompt for each YouTube format in order.
- Report media probe failures and retry temporary errors from yt-dlp.
- Prevent queued downloads from starting during shutdown and report timeouts.
- Restore text selection, improve keyboard focus and error announcements, and correct Portuguese status labels.

### Security

- Restrict dropped text files to one successful read of the validated target, with expiring permissions and an 8 MiB limit.
- Update the minimatch development dependency to address GHSA-p9q2-3w37-w9wr.

## [0.3.1] - 2026-12-22

### Added

- New interface layout with sidebar navigation, content header and refreshed queue styling.
- Command palette, multi-selection batch actions and download context menu.
- Sonner toasts, native OS drag-and-drop support and taskbar progress.

### Fixed

- Security hardening: drop-scoped `.txt` reading, validated destination directories and UPnP opt-in.
- Data integrity and reliability fixes from the audit plan, including resume, checksum cleanup, state transitions and graceful shutdown.

## [0.3.0] - 2026-12-07

### Added

- Animated UI micro-interactions from react-bits: `BlurText`, `CountUp`, `ShinyText` and `SpotlightCard`.
- Drag-and-drop overlay for adding downloads, with drop-path helpers, clipboard utilities and copy buttons.
- Attention badges and a document-visibility hook so the UI pauses work while the window is hidden.

### Changed

- Refreshed application icons, README and the site design reference.

### Fixed

- Queue tests no longer use the deprecated `fetch_update`.

## [0.2.0] - 2026-12-06

### Added

- BitTorrent support: magnet links, `.torrent` URLs and local `.torrent` files, downloaded through an embedded librqbit session behind the same `DownloadEngine` contract (pause/resume, cancel, speed limit, upload telemetry).
- Video and stream capture through yt-dlp, with FFmpeg merging separate tracks when available; HTML pages are routed to the capture engine automatically, or on demand with the "Capturar vídeo" option.
- `EngineRouter` dispatching downloads by protocol; downloads now record their protocol (database migration v2).
- Settings for the yt-dlp and FFmpeg paths, with the detected versions shown.
- UI: protocol badges, Torrents and Streams categories, a `.torrent` picker and magnet links in the add dialog, quick add and clipboard monitoring.
- MP4 or MP3 for media captures: a YouTube link (pasted, typed in quick add or copied) opens the add dialog with a "Formato" choice, "Vídeo (MP4)" by default. MP3 extracts the audio and needs FFmpeg; the choice is stored (migration v3) so a resumed capture produces the same file.
- "Limpar finalizados" toolbar button: removes completed and cancelled downloads from the list while keeping their files on disk (failed ones stay, so they can be retried).

### Fixed

- Resume no longer leaves holes when a multi-connection download is paused with ranges still pending, and a single-stream partial is resumed from its real offset.
- Range responses are validated (`Content-Range`, weak ETags ignored for `If-Range`); servers that drop ranges mid-download restart cleanly instead of corrupting the file.
- Probe falls back to `GET` when `HEAD` fails or omits `Accept-Ranges`; the filename is always derived and reserved, so concurrent adds never collide.
- Pause, cancel, restart and remove requested while a download is still probing are no longer lost.
- State transitions are checked in the database; checksum mismatches leave the download failed with its partial discarded.
- Settings are validated and the concurrency limit applies immediately; clipboard monitoring honours its setting.
- The app quits gracefully, flushing progress, and the HTTP client has connect/read timeouts.
- UI: failed actions now show an error toast, failure reasons are displayed, telemetry no longer overrides state, the list resyncs after dropped events, and inputs (URL, hash, settings) are validated.

## [0.1.0] - 2026-12-06

### Added

- Multi-connection HTTP/HTTPS download engine with a dynamic chunk scheduler and work stealing.
- Resilient resume with `ETag` / `Last-Modified` validation through `If-Range`.
- Expired source URL replacement without discarding downloaded chunks.
- Exponential backoff with jitter and error classification for transient failures.
- Optional SHA-256 / MD5 integrity verification.
- Global token-bucket speed limiter.
- SQLite (WAL) persistence for downloads, chunk bitmaps and settings.
- Queue orchestration with concurrency limits, pause/resume, retry and restart.
- Batched telemetry (5-10 Hz) and a virtualized React queue.
- Inspector drawer with per-connection chunk map.
- Clipboard monitoring and system tray.
- Add URL options for destination directory and expected hash.
- GitHub Actions CI for Windows and Linux.

### Known limitations

- BitTorrent and stream capture are not part of v0.1.
- Manual GUI smoke testing is still pending for some tray and clipboard interactions.
