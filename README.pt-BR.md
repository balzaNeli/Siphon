# Siphon

[Read in English](README.md)

Siphon é um gerenciador de downloads desktop para Windows e Linux, construído em torno de um motor de transferência em Rust e de uma interface React de baixa latência. Ele ataca os modos de falha dos gerenciadores tradicionais: conexões travadas no final do arquivo, URLs assinadas que expiram, progresso perdido e interfaces que degradam sob concorrência.

[![Licença: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri 2](https://img.shields.io/badge/tauri-2-24C8DB.svg)](https://tauri.app/)
[![React 19](https://img.shields.io/badge/react-19-61DAFB.svg)](https://react.dev/)

## Visão geral e principais recursos

- **Motor HTTP/HTTPS multi-conexão** em Rust com work-stealing dinâmico de chunks: conexões ociosas dividem e assumem os intervalos restantes mais lentos em vez de esperar por uma conexão atrasada.
- **Retomada resiliente** validada com `ETag` / `Last-Modified` e `If-Range`, de modo que um recurso alterado é rejeitado em vez de ser emendado em um arquivo corrompido.
- **Recuperação de URL expirada**: substitua a URL de origem e mantenha todos os chunks já baixados.
- **Verificação de integridade** com SHA-256 / MD5 ao concluir.
- **Monitoramento de clipboard** que oferece a URL detectada em vez de baixá-la silenciosamente.
- **Bandeja do sistema**: fechar a janela mantém o motor e o monitor de clipboard em execução.
- **Interface dark de baixa latência** com telemetria em lote (5-10 Hz), fila virtualizada, mapa de chunks por conexão e inspector drawer.

## Arquitetura

```
+------------------------------------------------------------------+
|  React 19 + TypeScript + Vite (src/)                              |
|  stores zustand - TanStack Virtual - tokens do DESIGN.md          |
+--------------------------------+---------------------------------+
                                 | Comandos Tauri + eventos em lote
+--------------------------------v---------------------------------+
|  src-tauri: shell Tauri 2, IPC, bandeja do sistema, clipboard     |
+--------------------------------+---------------------------------+
+--------------------------------v---------------------------------+
|  siphon-queue: agendamento, concorrência, telemetria, hash        |
+--------------------------------+---------------------------------+
+--------------------------------v---------------------------------+
|  siphon-core: trait DownloadEngine, motor HTTP, chunk scheduler  |
+--------------------------------+---------------------------------+
+--------------------------------v---------------------------------+
|  siphon-store: SQLite (WAL), downloads, chunks, configurações     |
+------------------------------------------------------------------+
```

O `siphon-core` não conhece Tauri, SQLite nem a fila. Ele expõe o contrato `DownloadEngine` para que um motor de torrents ou de mídia da v0.2 se plugue sem refatorar a pilha. O `siphon-queue` é dono da orquestração e da persistência, o `siphon-store` é dono do schema SQLite, e o `src-tauri` é uma casca fina sobre eles.

## Pré-requisitos e primeiros passos

### Pré-requisitos

- Toolchain Rust stable (alvo MSVC no Windows)
- Node.js 22+
- Windows 10+: WebView2 e MSVC Build Tools
- Linux (Ubuntu 22.04+): `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, `build-essential`

### Instalação e execução

```bash
npm install
npm run tauri dev
```

### Testes

```bash
cargo test --workspace
npm test
```

### Build de produção

```bash
npm run tauri build
```

Artefatos: instalador NSIS no Windows, AppImage e `.deb` no Linux.

## Roadmap

### v0.1 (atual)

- Motor HTTP/HTTPS multi-conexão com work-stealing
- Retomada, retries e substituição de URL expirada
- Verificação de hash, persistência da fila e bandeja do sistema
- Interface React com inspector e telemetria em lote

### v0.2+

- Suporte a BitTorrent / Magnet no mesmo contrato do motor
- Captura de streams e vídeo via yt-dlp / FFmpeg
- Categorização e limpeza de nomes assistidas por IA

## Contribuindo

Veja [CONTRIBUTING.md](CONTRIBUTING.md) para configuração, regras de arquitetura e o fluxo de pull request. Este projeto segue o [Código de Conduta](CODE_OF_CONDUCT.md).

## Segurança

Não abra issues públicas para vulnerabilidades. Veja [SECURITY.md](SECURITY.md) para canais privados de relato e escopo.

## Licença

[Apache-2.0](LICENSE). Copyright 2026 Cauã Balzaneli.
