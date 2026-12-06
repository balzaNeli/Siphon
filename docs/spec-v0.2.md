# Siphon v0.2 — Especificação: BitTorrent/Magnet e captura de mídia

Complementa `docs/spec.md` (v0.1). Fora do escopo desta versão: categorização e renomeação por IA (§16 da v0.1), que continuam para depois.

## 1. Objetivo

Baixar torrents (magnet, arquivo `.torrent` local ou remoto) e capturar vídeo/áudio de páginas suportadas pelo yt-dlp, **pelo mesmo contrato de engine** da v0.1: a fila, a persistência, a telemetria e a UI tratam os três protocolos da mesma forma (pausar, retomar, cancelar, remover, reiniciar, progresso e erros).

## 2. Contrato de engine

- `Protocol = http | torrent | media`, gravado em cada download (`downloads.protocol`, migração V2, padrão `http`).
- `DownloadSpec.protocol` diz qual engine roda a tarefa; `Probe.protocol` diz qual engine reconheceu a URL; `Probe.content_type` expõe o tipo devolvido pelo servidor HTTP.
- `EngineEvent::Progress` ganha `uploaded_bytes` (torrents). Novo `EngineEvent::Metadata { total_bytes }` informa o tamanho quando ele só é conhecido depois de iniciar (magnet, mídia).
- `EngineRouter` (siphon-core) registra uma engine por protocolo, escolhe a engine no probe e despacha `start` pelo protocolo da tarefa. Engines ausentes geram erro claro (`ErrorKind::Unsupported`).
- Novo `ErrorKind::Unsupported`: URL ou recurso que nenhuma engine disponível consegue baixar (não é repetido).

### 2.1 Detecção (modo `auto`)

1. `magnet:` → torrent.
2. `file://…/*.torrent` ou `http(s)://…/*.torrent` → torrent.
3. Demais `http(s)`: probe HTTP. Se o servidor responder `text/html` e a engine de mídia estiver disponível, tenta o probe de mídia; se ele reconhecer a página, o download vira `media`, senão segue como HTTP.

O modo `media` (escolha explícita do usuário) usa só a engine de mídia.

## 3. Saída em disco

Torrent e mídia gravam numa **pasta de trabalho** `<destino>/<nome>.part/`. Ao concluir:
- um único arquivo na pasta → movido para `<destino>/<nome do arquivo>` (nome único), e o nome do download é atualizado;
- vários arquivos → a pasta é renomeada para `<destino>/<nome>` (nome único).

Cancelar, reiniciar ou remover apagam a pasta de trabalho. A verificação de hash continua exclusiva do HTTP (torrents já verificam cada peça; mídia não tem hash de referência).

## 4. BitTorrent (crate `siphon-torrent`, librqbit 9)

- Entradas: magnet (nome por `dn`, ou `torrent-<hash>`), `.torrent` local (`file://`) ou remoto (baixado pelo cliente HTTP do Siphon).
- Uma sessão librqbit por app, criada sob demanda; DHT, trackers e LSD ligados no app, com persistência do DHT na pasta de dados do app.
- Retomada: a pasta de trabalho é reaproveitada; a librqbit confere as peças existentes ao reabrir (`overwrite = true`).
- Pausar/cancelar removem o torrent da sessão sem apagar arquivos; a fila decide o que apagar.
- Telemetria: bytes baixados e enviados, peers conectados como "conexões". O ↑ da barra de status passa a refletir upload.
- Limite global de velocidade aplicado à sessão (download).
- Ao concluir, o torrent sai da sessão (sem seeding na v0.2).
- Limitação conhecida: a librqbit 9 exige suporte a sockets IPv6 no sistema; sem ele, downloads de torrent falham com mensagem clara.

## 5. Captura de mídia (crate `siphon-media`, yt-dlp + FFmpeg)

- Ferramentas externas, não empacotadas: caminhos configuráveis em Configurações (`ytDlpPath`, `ffmpegPath`); vazio = procurar no `PATH`. A UI mostra se cada uma foi encontrada e a versão.
- Probe: `yt-dlp --dump-single-json --no-playlist` (timeout de 90 s) → título, extensão, tamanho estimado, live. Playlists não são suportadas na v0.2.
- Formato: com FFmpeg, `bv*+ba/b` (melhor vídeo + melhor áudio, unidos); sem FFmpeg, `b` (melhor arquivo único).
- Download: processo yt-dlp com `--newline` e `--progress-template` próprio; progresso somado entre os fluxos (vídeo e áudio); `--limit-rate` com o limite global; `--continue` para retomar.
- Pausar/cancelar encerram o processo; retomar reinicia o yt-dlp na mesma pasta e ele continua os `.part`.
- Erros: rede/5xx/timeout → repetíveis; 404 → `NotFound`; 403 → `Permission`; resto → `Unsupported` com a última linha `ERROR:` do yt-dlp.
- Lives: gravadas até o fim da transmissão; pausar encerra o trecho atual e retomar grava um novo trecho na mesma pasta.

## 6. UI

- Modal de adicionar: aceita `magnet:`; botão "Abrir .torrent…"; seletor de tipo (Automático / Capturar vídeo).
- Badge de protocolo (`HTTP`, `BT`, `MÍDIA`); categorias `Torrents` e `Streams` na sidebar.
- "Atualizar URL" e checksum apenas para HTTP; mapa de chunks apenas para HTTP.
- Clipboard reconhece links magnet.
- Configurações: caminhos do yt-dlp e FFmpeg e o status de cada ferramenta.

## 7. Critérios de aceite

1. Teste automatizado baixa um torrent multi-arquivo entre duas sessões locais (seeder → leecher), com pausa e retomada.
2. Magnet resolve metadados a partir de um peer e conclui.
3. Teste automatizado com yt-dlp simulado cobre probe, progresso de dois fluxos, pausa/retomada, cancelamento e classificação de erros.
4. Detecção automática: página HTML suportada vira `media`; arquivo direto continua `http`; magnet/.torrent viram `torrent`.
5. Migração V2 preserva downloads existentes como `http`.
6. `cargo fmt/clippy/test`, `npm run lint/typecheck/test/build` verdes.
