# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
