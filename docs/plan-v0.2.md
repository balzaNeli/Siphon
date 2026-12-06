# Siphon v0.2 — Plano de implementação

Especificação: `docs/spec-v0.2.md`. Cada tarefa segue Red → Green → Refactor.

| # | Tarefa | Arquivos | Verificação |
|---|--------|----------|-------------|
| 1 | `Protocol`, `Probe.protocol/content_type`, `DownloadSpec.protocol`, `ErrorKind::Unsupported`, `EngineEvent::Metadata`, `uploaded_bytes` | `siphon-core/src/{types,engine,retry}.rs`, `http/probe.rs` | testes unitários de `Protocol`; testes HTTP existentes |
| 2 | `EngineRouter` (detecção, fallback HTML → mídia, despacho por protocolo) | `siphon-core/src/router.rs` | `tests/router.rs` com engines falsas |
| 3 | Migração V2 (`protocol`) e configurações `ytDlpPath`/`ffmpegPath` | `siphon-store/src/{migrations,models,downloads}.rs` | `tests/store.rs`: migração de banco v1, ida e volta |
| 4 | Fila multi-protocolo: roteador, metadados, upload na telemetria, pasta de trabalho, finalização de pasta, hash só HTTP | `siphon-queue/src/manager/*`, `telemetry.rs` | `tests/queue.rs` com engine falsa de pasta |
| 5 | `TorrentEngine`: probe (magnet, `.torrent`), start/pause/cancel, limite | `crates/siphon-torrent` | `tests/torrent.rs` seeder → leecher local |
| 6 | `MediaEngine`: ferramentas, probe JSON, progresso, pausa, erros | `crates/siphon-media` | `tests/media.rs` com yt-dlp simulado |
| 7 | Tauri: roteador, `tools_status`, `.torrent` local, clipboard magnet, DTO `protocol` | `src-tauri/src/*` | testes de `clipboard`/`dto`; `cargo test` |
| 8 | UI: modal (magnet, .torrent, tipo), badge, categorias, configurações das ferramentas | `src/**` | vitest |
| 9 | Docs: README, CHANGELOG | `README*.md`, `CHANGELOG.md` | revisão |
