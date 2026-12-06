# Siphon

Gerenciador de downloads desktop para Windows e Linux, focado em velocidade, estabilidade e uma interface fluida — com tema obsidiana, tipografia `Inter` e telemetria tabular.

## Recursos da v0.1

- Motor HTTP/HTTPS multi-conexão com chunks dinâmicos e **work-stealing**.
- Pausa/retomada (inclusive após crash), troca de URL expirada sem perder o progresso e retries com backoff exponencial.
- Fila com limites de downloads ativos e conexões, limitador de velocidade global.
- Verificação opcional de hash SHA-256/MD5 ao concluir.
- Clipboard monitorado, categorização por extensão e nomes de arquivo sanitizados.
- Bandeja do sistema: fechar a janela mantém downloads e captura ativos.
- Interface com fila virtualizada, inspector com mapa de chunks, atalhos de teclado e telemetria em tempo real.

Torrents, captura de streams (`yt-dlp`/FFmpeg) e renomeação por IA ficam para a v0.2.

## Stack

- **Backend:** Rust (tokio, reqwest/rustls, rusqlite) + Tauri 2.
- **Frontend:** React 19, TypeScript strict, Vite, zustand, TanStack Virtual.
- **Design system:** [`DESIGN.md`](DESIGN.md).

## Desenvolvimento

Pré-requisitos: Node 22+, Rust stable e, no Windows, WebView2 / MSVC Build Tools; no Linux, WebKitGTK 4.1.

```bash
npm install
npm run tauri dev
```

## Testes e verificação

```bash
npm test
npm run typecheck
npm run lint
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Build

```bash
npm run tauri:build
```

- Windows: instalador NSIS (`src-tauri/target/release/bundle/nsis/`).
- Linux: AppImage e `.deb` (`src-tauri/target/release/bundle/`).

## Documentação

- [`docs/spec.md`](docs/spec.md) — especificação aprovada da v0.1.
- [`docs/plan.md`](docs/plan.md) — plano de implementação task a task.
