# Siphon: escolha de formato MP3 / MP4 na captura de mídia

Complementa `docs/spec-v0.2.md` (§2 e captura de mídia).

## 1. Objetivo

Ao colar um link do YouTube, o usuário escolhe se quer o **vídeo em MP4** ou só o **áudio em MP3**. A escolha vale também para qualquer captura de mídia feita pelo yt-dlp (opção "Capturar vídeo").

## 2. Modelo

- `MediaFormat = mp4 | mp3` (siphon-core, `protocol.rs`), serializado em minúsculas.
- `DownloadSpec.media_format: Option<MediaFormat>`: `None` mantém o comportamento da v0.2 (melhor qualidade, extensão escolhida pelo yt-dlp).
- `downloads.media_format TEXT NULL` (migração V3), para que retomar ou reiniciar use o mesmo formato.
- `AddOptions.media_format`: quando presente, o download é sempre uma captura de mídia (probe em modo `media`). O nome reservado troca a extensão pela do formato (`Título.mp3`, `Título.mp4`).
- Com formato definido em uma URL que não vira captura de mídia, a fila recusa o download com um erro claro.

## 3. Linha de comando do yt-dlp

| Formato | Com FFmpeg | Sem FFmpeg |
|---|---|---|
| nenhum | `-f bv*+ba/b` (v0.2) | `-f b` (v0.2) |
| `mp4` | `-f bv*+ba/b -S vcodec:h264,lang,quality,res,fps,hdr:12,acodec:aac --merge-output-format mp4 --remux-video mp4` (o mesmo preset `-t mp4` do yt-dlp) | `-f b[ext=mp4]` (arquivo único já em MP4) |
| `mp3` | `-f ba[acodec^=mp3]/ba/b -x --audio-format mp3 --audio-quality 0` | erro antes de iniciar: "converter para MP3 precisa do FFmpeg" |

O probe continua sem formato: ele só descobre título e tamanho aproximado.

## 4. Interface

- `isYouTubeUrl(url)`: `youtube.com/watch`, `/shorts/`, `/live/`, `youtu.be/…`, `music.youtube.com`, `m.youtube.com`, sem diferenciar maiúsculas de minúsculas.
- Modal "Adicionar URL": quando a URL é do YouTube, ou quando o Tipo é "Capturar vídeo", aparece o campo **Formato** com três opções: "Vídeo (MP4)", "Áudio (MP3)" e "Melhor qualidade". Para links do YouTube o campo fica **fora** do painel de opções, sempre visível, já com "Vídeo (MP4)" selecionado.
- Sem FFmpeg (`toolsStatus().ffmpeg === null`), "Áudio (MP3)" fica desativado e aparece a dica "Instale o FFmpeg para baixar em MP3".
- Escolher um formato envia `{ kind: "media", mediaFormat }`.
- Campo rápido da barra e aviso do clipboard: um link do YouTube **abre o modal** já preenchido, para que o usuário escolha o formato, em vez de adicionar direto.

## 5. Testes

- siphon-media: argumentos de cada linha da tabela; MP3 sem FFmpeg falha com `Unsupported` sem iniciar o processo.
- siphon-store: migração V3 a partir de um banco V2; `media_format` grava e lê.
- siphon-queue: `media_format` força captura de mídia, troca a extensão do nome e chega ao `DownloadSpec`; uma URL HTTP comum com formato é recusada.
- UI: `isYouTubeUrl`; o modal mostra o Formato para o YouTube e envia `mediaFormat`; MP3 desativado sem FFmpeg; o campo rápido abre o modal para um link do YouTube.
