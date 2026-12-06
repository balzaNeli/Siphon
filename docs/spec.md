# Siphon — Especificação v0.1

- **Status:** aprovado (2026-12-06)
- **Data:** 2026-12-06
- **Design System:** `DESIGN.md` (obrigatório para toda a UI)
- **Processo:** `AGENTS.md` (Brainstorming → Spec → Plan → TDD → Verificação)

---

## 1. Intenção e por quê

Siphon é um gerenciador de downloads desktop para **Windows e Linux**, construído para superar Free Download Manager e JDownloader em **velocidade, estabilidade e clareza visual**.

As dores que motivam o produto:

1. **Interface datada, pesada e confusa** — JDownloader parece um app Java de 2005; FDM engasga com muitos downloads simultâneos. Siphon deve permanecer fluido com dezenas de conexões ativas.
2. **Gargalo no último 1%** — conexões ficam ociosas esperando um chunk lento terminar. O motor precisa de **work-stealing**: conexões livres ajudam a dividir e baixar o restante dos chunks mais lentos.
3. **Links expiram e o progresso se perde** — em downloads diretos com tokens temporários, o Siphon deve permitir **atualizar a URL de origem mantendo os chunks já baixados**, além de retomar conexões caídas com backoff inteligente.
4. **Captura e organização caótica** — nomes criptografados, pastas bagunçadas, streams modernos não capturados. Na v0.1: clipboard monitorado, nomes legíveis e categorização por extensão.

## 2. Objetivos da v0.1

- Motor HTTP/HTTPS multi-conexão com chunks dinâmicos e work-stealing.
- Pausa, retomada (inclusive após crash) e atualização de URL sem perder progresso.
- Retry com backoff exponencial + jitter e classificação de erros.
- Verificação **opcional** de hash (SHA-256/MD5) ao finalizar → estado "Verified Emerald" do `DESIGN.md`.
- Fila com limites de downloads ativos e conexões, limitador de velocidade global.
- Clipboard monitoring (http/https) com confirmação antes de baixar.
- Categorização por extensão e nomes de arquivo legíveis.
- UI completa do `DESIGN.md`: title bar, toolbar, sidebar, fila virtualizada, inspector drawer, status bar de telemetria.
- Persistência em SQLite (fila, histórico, chunks, configurações).
- Arquitetura desacoplada: `siphon-core` com trait `DownloadEngine`, sem dependência de fila ou SQLite.
- Bandeja do sistema: fechar a janela mantém o motor e o monitoramento de clipboard ativos.

## 3. Não-objetivos da v0.1

Torrents/magnet, captura de streams (yt-dlp/FFmpeg), renomeação por IA, extensão de navegador, macOS, FTP/SFTP, autenticação HTTP, proxy configurável, agendamento, reordenação manual da fila, limite por download, auto-update e i18n. Todos ficam para a v0.2+ (§16).

## 4. Anti-objetivos

O que faria o Siphon falhar mesmo funcionando:

- UI que engasga ou perde frames com muitos downloads.
- Perder progresso ao pausar, retomar, atualizar URL ou após crash.
- Recomeçar um download do zero sem aviso explícito.
- Depender de serviços externos para o básico funcionar.
- Virar bloatware com features irrelevantes ou abas escondidas.
- Vazar segredos, URLs assinadas ou dados do usuário em logs.
- Arquitetura monolítica que impeça a v0.2 (torrents/yt-dlp) sem refatoração.

## 5. Abordagem escolhida

Três caminhos foram considerados:

- **A) Tauri 2 + motor Rust + UI React/TypeScript** *(escolhido)*
- **B) Electron + React/TypeScript (motor em Node ou addon Rust)**
- **C) GUI nativa em Rust (egui, iced, Slint, Dioxus)**

**Decisão: A.** O bundle leve (~10 MB) e o baixo consumo de RAM atacam diretamente a dor nº 1; o motor em Rust é o lugar certo para IO paralelo e scheduling de chunks; e o `DESIGN.md` é um sistema de tokens CSS que se aplica quase diretamente na UI web. B foi descartado por peso/startup e por acabar exigindo Rust de qualquer forma; C foi descartado por descartar o design system, ter iteração de UI mais lenta e menor maturidade para telas densas.

Detalhes aprovados: `siphon-core` desacoplado com trait `DownloadEngine`; tokio + reqwest; rusqlite; React 19 + TypeScript + Vite; zustand; TanStack Virtual; telemetria em lote a 5–10 Hz.

## 6. Arquitetura

```
┌──────────────────── UI (React 19 + TS + Vite) ────────────────────┐
│ zustand stores · TanStack Virtual · tokens do DESIGN.md em CSS     │
└──────────────────────────────┬───────────────────────────────────┘
                IPC: Tauri commands + eventos em lote (5–10 Hz)
┌──────────────────────────────┴───────────────────────────────────┐
│ siphon-app (shell Tauri 2)                                        │
│ comandos, janela, clipboard, notificações, wiring                │
├──────────────────────────────────────────────────────────────────┤
│ siphon-queue (fila e orquestração)                                │
│ concorrência global, estados, agendamento, agregador de telemetria│
├──────────────────────────────────────────────────────────────────┤
│ siphon-core (motor desacoplado)                                   │
│ trait DownloadEngine · chunk scheduler com work-stealing ·        │
│ retry/backoff · tipos e eventos                                   │
├──────────────────────────────────────────────────────────────────┤
│ siphon-store (persistência)                                       │
│ SQLite via rusqlite (WAL) · repositórios · bitmap de chunks       │
└──────────────────────────────────────────────────────────────────┘
```

**Regras de dependência:**

- `siphon-core` não conhece Tauri, SQLite nem a fila. Expõe tipos, o trait `DownloadEngine` e eventos de progresso/estado via listener.
- `siphon-queue` depende de `siphon-core` e `siphon-store`: orquestra, persiste e agrega telemetria.
- `siphon-app` depende de todos: expõe comandos/eventos Tauri.
- O frontend não fala com o motor diretamente; só com comandos/eventos.

**Forma do trait (pseudo-assinatura):**

```
trait DownloadEngine {
    fn capabilities(&self) -> EngineCapabilities; // ranges, resume, hash, p2p...
    async fn probe(&self, url: &Url) -> Result<Probe, EngineError>;
    async fn start(&self, task: DownloadTask, listener: ProgressListener)
        -> Result<DownloadHandle, EngineError>;
}

struct DownloadHandle { /* pause, resume, cancel, update_url, await */ }
```

`DownloadTask` carrega URL, destino, chunk map já existente e limites. `ProgressListener` recebe deltas de bytes, mudanças de estado e erros classificados. A v0.2 pluga `TorrentEngine` e `MediaEngine` (yt-dlp) atrás do mesmo contrato, com capabilities próprias.

## 7. Requisitos funcionais

### Fila e ciclo de vida

- **FR-01 Adicionar download:** aceita URL `http(s)` (colada, via clipboard ou digite). Valida esquema; nome do arquivo vem de `Content-Disposition` (RFC 5987) → path da URL → fallback. Colisão de nome gera sufixo ` (n)`. Destino é a pasta configurada.
- **FR-02 Sondagem:** `HEAD`; fallback `GET` com `Range: bytes=0-0`. Obtém tamanho, `Accept-Ranges`, `ETag`, `Last-Modified`, nome e tipo. Redirects seguidos (máx. 10).
- **FR-03 Concorrência:** padrão de 3 downloads ativos e 8 conexões por download (máx. global = 24), configuráveis. Múltiplas conexões só quando o servidor suporta Range e o tamanho é conhecido.
- **FR-06 Pausa/retomada:** pausar persiste o bitmap de chunks; retomar valida tamanho/ETag (`If-Range`). Se o recurso mudou, invalida o progresso e pede confirmação para reiniciar.
- **FR-07 Retomada após crash:** estado vem do SQLite; arquivo parcial é validado; download continua de onde parou.
- **FR-08 URL expirada:** resposta 401/403/410 → estado `Aguardando URL`. O usuário cola uma nova URL; o app valida tamanho/ETag compatíveis, mantém os chunks e retoma.
- **FR-09 Retry/backoff:** erros transientes (5xx, timeout, reset) → backoff exponencial com jitter (0,5 s → 60 s, máx. configurável, padrão 10 tentativas). Erros permanentes (404, disco cheio, permissão) → falha imediata com mensagem clara.
- **FR-10 Hash:** opcional na conclusão (SHA-256 ou MD5), com hash esperado opcional. Estado `Verifying`; sucesso → badge verificado (Emerald); divergência → aviso com opções manter/rebaixar. Cálculo fora da thread da UI.
- **FR-11 Limitador global:** token bucket; padrão ilimitado. Quando ativo, UI mostra estado de throttle (âmbar).

### Motor

- **FR-04 Work-stealing:** chunks são unidades da fila de trabalho. Ao terminar, a conexão pega o próximo chunk pendente; se não houver, rouba metade do chunk ativo com pior throughput estimado (EWMA), desde que o restante comporte ≥ 2 × tamanho mínimo (1 MiB). Sem starvation; divisão persistida.
- **FR-05 Escrita segura:** pré-alocação via `File::set_len` (metadados do sistema de arquivos), **sem preencher zeros manualmente**, para que arquivos de 10+ GiB iniciem instantaneamente; escrita por offset (`pwrite`) sem lock global; bitmap persistido no máximo 1×/s; `fsync` na conclusão.

### Captura e organização

- **FR-12 Clipboard:** monitor no processo Rust (arboard) a cada ~500 ms; detecta a primeira URL `http(s)`; ignora a última vista e URLs já na fila; emite evento; a UI oferece "Adicionar" em toast. Nunca inicia download sem ação do usuário.
- **FR-13 Categorização:** por extensão em Archives, Media, Software, Documents e Other. As categorias Torrents e Streams aparecem vazias na v0.1; badge de protocolo exibe HTTP.

### Interface

- **FR-14 Shell:** conforme `DESIGN.md` — title bar 38 px, toolbar 48 px, sidebar 220 px, status bar 28 px, canvas com cards de 8 px de espaçamento. A fonte Inter é empacotada localmente via `@fontsource-variable/inter` (arquivo variável com tabelas OpenType completas), garantindo `tnum`/`cv05` offline no WebView2 e no WebKitGTK; nada é carregado de CDN.
- **FR-15 Fila virtualizada:** TanStack Virtual; cada linha mostra nome, host, tamanho, progresso, velocidade, ETA, badge e ações.
- **FR-16 Inspector drawer:** detalhes do download (URL, destino, conexões, chunk map, métricas, hash) sob demanda.
- **FR-17 Modais e toasts:** Add URL, Settings e confirmações; toasts de clipboard, conclusão e erro.
- **FR-18 Configurações:** pasta padrão, conexões por download, downloads simultâneos, limite global, monitorar clipboard, verificar hash por padrão, abrir pasta ao concluir. Persistidas no SQLite.
- **FR-19 Teclado:** `Ctrl+V` abre Add URL, `Space` pausa/retoma selecionado, `Delete` remove, `Esc` fecha drawer/modal; foco visível com ring `signal`; navegação na lista por teclado.
- **FR-20 Telemetria:** status bar com total ↓, total ↑ (0 na v0.1, reservado para torrents), conexões ativas e toggle do limitador; atualização em lote a 5–10 Hz.
- **FR-21 Ações de conclusão:** abrir arquivo, revelar na pasta, copiar link, remover (com opção de apagar o arquivo).
- **FR-22 Bandeja do sistema:** fechar a janela (X) esconde para a bandeja sem encerrar o motor nem o clipboard. Menu da bandeja: Mostrar, Pausar todos, Retomar todos e Sair. Sair encerra o processo de forma limpa (bitmap persistido); downloads continuam em segundo plano enquanto a janela estiver oculta.

## 8. Máquina de estados

```
Queued → Probing → Downloading → Completed
                      │  ├─ Paused → Downloading
                      │  ├─ Retrying → Downloading
                      │  ├─ AwaitingUrl → Downloading (nova URL)
                      │  ├─ Verifying → Completed (verified)
                      │  └─ Failed / Cancelled
```

Todas as transições são persistidas; `Retrying` guarda a tentativa e o próximo horário; `AwaitingUrl` preserva o bitmap de chunks.

## 9. Modelo de dados (SQLite)

- `downloads` — `id` (UUID, PK), `url`, `final_url`, `dir`, `filename`, `category`, `size_bytes`, `downloaded_bytes`, `etag`, `last_modified`, `supports_ranges`, `connections`, `state`, `error_kind`, `error_message`, `expected_hash`, `hash_algo`, `computed_hash`, `hash_status`, `created_at`, `started_at`, `completed_at`, `updated_at`
- `chunks` — `download_id` (FK), `idx`, `start`, `end`, `downloaded`, `status`, `updated_at`; PK (`download_id`, `idx`)
- `settings` — `key` (PK), `value`

WAL habilitado; `PRAGMA user_version` para migrações; índices em `downloads(state)`, `downloads(created_at)` e `chunks(download_id, status)`. Banco em `%APPDATA%\Siphon\siphon.db` (Windows) ou `~/.config/siphon/siphon.db` (Linux, respeitando XDG).

## 10. Contrato IPC

**Comandos (UI → backend):** `download_add`, `download_pause`, `download_resume`, `download_cancel`, `download_retry`, `download_update_url`, `download_remove`, `download_open_file`, `download_reveal`, `downloads_list`, `settings_get`, `settings_set`.

**Eventos (backend → UI):**

- `telemetry:batch` — 5–10 Hz; por download ativo: bytes, velocidade, ETA, estado; totais globais e conexões.
- `download:state` — em cada transição de estado, com erro quando houver.
- `clipboard:url` — URL nova detectada.

A UI nunca recebe eventos por chunk; o agregador da fila transforma deltas em lotes.

## 11. Casos de borda

- Servidor sem `Accept-Ranges` → conexão única; retomada só se o servidor aceitar Range, senão aviso de reinício.
- `Content-Length` desconhecido / transfer-encoding chunked → conexão única até o tamanho ser conhecido.
- Servidor devolve `200` a uma requisição com Range → trata como sem suporte.
- Recurso mudou entre sessões (tamanho/ETag/Last-Modified) → invalida retomada e pede confirmação.
- URL assinada expirada (401/403/410) → `AwaitingUrl` sem apagar chunks.
- Queda de conexão no meio do chunk → retry do mesmo range com backoff.
- Disco cheio / permissão negada → `Failed` com mensagem; arquivo parcial preservado.
- Nome inválido ou reservado (`CON`, `PRN`, `AUX`, `NUL`, `COM1…`, pontos/espaços finais) → sanitizado.
- Arquivo > 4 GiB → todos os tamanhos em `u64`.
- 100+ downloads na lista → virtualização e índices no banco.
- Colisão de nome → sufixo automático.
- URL repetida na fila → aviso e opção de reutilizar.
- Pausa durante escrita → bitmap consistente.
- App morto durante download → recuperação pelo SQLite + arquivo parcial.

## 12. Segurança

- Apenas `http`/`https`; bloquear `file:`, `data:`, `javascript:` e similares.
- Sanitização rigorosa de nomes (separadores, nomes reservados do Windows, comprimento) e destino restrito à pasta escolhida.
- Tauri com capabilities mínimas e CSP restritiva; sem `unsafe` desnecessário.
- Sem segredos no código; logs redigem query strings assinadas e tokens.
- v0.2: chamadas de LLM somente no backend.

## 13. Performance e orçamentos

- UI a 60 fps com 100 downloads na lista e 50 ativos.
- IPC ≤ 10 eventos/s (sempre em lote).
- Startup até interativo < 1,5 s.
- RAM < 150 MB com 50 downloads ativos.
- Buffer por conexão limitado (256 KiB); nenhum lock global no caminho de escrita.
- CPU média < 10% durante download (sem hash).

## 14. Estratégia de testes (TDD)

- **Unitários (Rust):** planejador de chunks, work-stealing, backoff, aritmética de ranges, sanitização de nomes, máquina de estados.
- **Integração (Rust):** servidor HTTP local de teste simulando Range ok, sem Range, chunk lento, token expirado, queda de conexão e mudança de tamanho; SQLite temporário.
- **Frontend:** Vitest + React Testing Library com IPC mockado; testes de stores zustand.
- **E2E:** checklist manual por release; Playwright contra o dev server com IPC mockado quando viável.
- Todo comportamento novo começa por um teste que falha (Red → Green → Refactor).

## 15. Entrega e empacotamento

- **Windows 10+** (WebView2): instalador NSIS `.exe` + pacote portátil.
- **Linux** (WebKitGTK 4.1, Ubuntu 22.04+): AppImage + `.deb`.
- CI (GitHub Actions) com matriz `windows-latest` e `ubuntu-22.04`: lint, testes e build.
- Versão `0.1.0` (SemVer).
- UI em pt-BR na v0.1, com strings centralizadas para i18n futura.
- Fonte Inter empacotada no bundle via `@fontsource-variable/inter` (sem dependência de rede em runtime).

## 16. Fora do escopo (v0.2+)

Torrents/magnets (ex.: librqbit), captura de streams e vídeo via yt-dlp/FFmpeg, renomeação/categorização por IA, extensão de navegador, limite por download, proxy, autenticação, FTP/SFTP, agendamento, macOS, auto-update e i18n.

## 17. Decisões deixadas ao builder

- Allowlist exata de capabilities do Tauri.
- Matriz mínima de distros Linux suportadas além do baseline.
- Ícone e assets visuais além dos tokens do `DESIGN.md`.
- Estrutura interna exata do scheduler (threads vs tasks tokio) e tamanho inicial de chunk.

## 18. Critérios de aceite da v0.1

1. Baixar arquivo de 1 GiB+ de servidor com Range usando múltiplas conexões; pausar/retomar sem perda; matar o processo e retomar.
2. Work-stealing comprovado em teste: conexão ociosa rouba chunk lento e conclui antes do baseline.
3. URL expirada → troca de URL mantém o progresso e conclui.
4. UI a 60 fps com 100 itens (medido).
5. Hash SHA-256 opcional exibe o estado verificado.
6. Clipboard detecta URL e oferece adicionar.
7. Build e testes verdes em Windows e Linux; lint limpo; `npm run build` sem erros.
8. `DESIGN.md` aplicado: tema dark, Inter com `tnum`, shell 38/48/220/28.
9. Fechar a janela mantém downloads e clipboard ativos na bandeja; sair pela bandeja encerra limpo.
