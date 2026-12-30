# Auditoria 1 — Segurança e Qualidade do Código

**Projeto:** Siphon

**Versão revisada:** v0.3.1 (HEAD `b52179b`)

**Escopo:** todo o workspace — crates Rust (`siphon-core`, `siphon-store`, `siphon-queue`, `siphon-torrent`, `siphon-media`, `src-tauri`), frontend React/TS, CSS, configurações e testes.

**Histórico** — A primeira revisão foi somente leitura. A [revisão complementar](#revisão-complementar-da-base-b52179bc) registra os novos achados. As [correções e verificações](#correções-e-verificações) descrevem o estado atual.

---

## Verificação inicial

| Checagem | Resultado |
|---|---|
| `npm test` | 24 arquivos, 106 testes passando |
| `npm run lint` | sem erros |
| `npm run build` | `tsc` + Vite OK (2794 módulos) |
| `cargo test --workspace` | todos os testes passando |
| `cargo clippy --workspace --all-targets` | concluído sem warnings (exit code 0) |
| `git status --short` | limpo antes e depois |

---

## Resumo inicial

**Nenhum achado crítico.** Não foi encontrada vulnerabilidade explorável remotamente, perda de dados irreversível ou crash garantido. A base é bem organizada (separação core/store/queue/engines/UI, tipagem estrita, CSP configurada, sem segredos no repositório, sem `dangerouslySetInnerHTML`/`eval`). Os problemas abaixo são majoritariamente de robustez, tratamento de erro, acessibilidade e consistência.

---

## Achados obrigatórios da revisão inicial (corrigidos)

### 1. `read_text_file`: checagem de extensão antes do `canonicalize` permite ler symlink `.txt` de outro arquivo; token consumido cedo demais

**Arquivos:** `src-tauri/src/commands.rs:199-228`, `src-tauri/src/lib.rs:88-108`

- `is_txt` é validado no caminho cru (`commands.rs:205-211`) antes de `canonicalize` (`commands.rs:212`). No `lib.rs`, o handler de `DragDrop` canonicaliza o caminho arrastado (`lib.rs:101-103`); um symlink `nota.txt` apontando para outro arquivo passa pela checagem de extensão, o alvo canônico entra na allowlist e `read_to_string` lê o alvo — furando a garantia de "apenas listas `.txt`".
- O `remove(&canonical)` (`commands.rs:217`) consome a permissão **antes** de checar tamanho e ler o arquivo (`commands.rs:224-228`). Se o arquivo tiver > 8 MB ou não for UTF-8, o usuário recebe erro e não consegue tentar de novo (a segunda tentativa falha com "leitura negada").
- `allowed_drop_paths` é um `HashSet` global sem TTL nem limite: todo `.txt` arrastado e nunca lido permanece na memória até reiniciar.

**Correção:** canonicalizar primeiro, validar extensão no caminho canônico, checar metadados/tamanho antes de remover o token e consumir a permissão só quando a leitura for bem-sucedida (ou permitir re-tentativa dentro de uma janela curta); expirar/limpar entradas antigas.

### 2. Probe de mídia engole o erro e baixa a página HTML como se fosse o arquivo

**Arquivo:** `crates/siphon-core/src/router.rs:51-65`

Em modo `Auto`, quando o probe HTTP retorna HTML, a tentativa no engine de mídia usa `if let Ok(media) = ...` (`router.rs:60`). Se o `yt-dlp` estiver ausente, der timeout ou falhar por rede, o erro é descartado e o fluxo segue com `Ok(probe)` — baixando a página HTML. O usuário recebe um `.html` em vez de um erro explicando que o `yt-dlp` falta ou que o probe falhou. O arquivo não tem módulo de testes próprio.

**Correção:** distinguir "URL não suportada pela mídia" (fallback legítimo para HTML) de falhas de ferramenta/rede (`Unsupported` por binário ausente, `Timeout`, `Network`), propagando estas últimas; adicionar testes ao `router.rs` cobrindo cada ramo.

### 3. `Mutex` com `.expect("... poisoned")` em runtime async derruba todo o app

**Arquivos (representativos):** `crates/siphon-core/src/limiter.rs:61,104`; `crates/siphon-queue/src/manager/runner.rs:49,70,86,92,109` e demais `siphon-queue/src/manager/{mod.rs:242,264-266, commands.rs:205,213, progress.rs, admission.rs}`; `crates/siphon-store/src/db.rs:64,72`; `crates/siphon-core/src/http/{worker.rs,multi.rs,scheduler.rs}`; `crates/siphon-media/src/engine.rs:45,49,54`; `src-tauri/src/commands.rs:101,128,205,213`

Qualquer panic enquanto um desses locks está adquirido envenena o mutex; a partir daí **todas** as chamadas subsequentes (limiter, estado ativo da fila, agregador de telemetria, banco, workers HTTP) entram em panic em cascata, derrubando tasks de downloads não relacionados. Em `limiter.rs` isso acontece no caminho quente de todos os downloads.

**Correção:** usar `parking_lot::Mutex` (sem poisoning) ou `lock().unwrap_or_else(PoisonError::into_inner)` com log, garantindo que o estado seja recuperado em vez de propagar o panic. Idealmente centralizar em um helper.

### 4. Classificação de erro do `yt-dlp`: 429 e processos mortos sem `ERROR:` viram `Unsupported` e não retentam

**Arquivo:** `crates/siphon-media/src/failure.rs:29-60`

- `classify` só reconhece `http error 5xx`; um `HTTP Error 429` (rate limit) ou `408` cai no `else` → `ErrorKind::Unsupported`, que não é retentável (perde o backoff da fila).
- `into_error` sem linha `ERROR:` (processo morto, sinal, crash) também classifica como `Unsupported` e não retenta, quando a maioria desses casos é transitória.
- Os testes cobrem 404, 403, 503, connection reset e URL não suportada, mas não 429/408 nem saída sem `ERROR:`.

**Correção:** mapear 429/408 e falhas transitórias para `Network`/`Server`; tratar ausência de `ERROR:` como erro de processo transitório (ou inspecionar exit code/sinal); adicionar testes para esses casos.

### 5. Toda a suíte de integração do engine de mídia está desligada no Windows

**Arquivo:** `crates/siphon-media/tests/media.rs:2`

`#![cfg(unix)]` elimina a suíte inteira no Windows — plataforma principal do app desktop — porque o fixture `tests/fixtures/fake-yt-dlp` é um script bash. Regressões no `MediaEngine` (formatos MP3/MP4, probe, cancelamento, limiter) não são detectadas em CI/Windows.

**Correção:** substituir o fixture por um stub multiplataforma (por exemplo, um pequeno binário Rust compilado no teste, um `.cmd` no Windows ou um ponto de injeção que não dependa de shell) e habilitar os testes em todos os alvos.

### 6. `enqueueSources`: URLs do YouTube se sobrescrevem e um `.txt` grande dispara rajada de `addDownload`

**Arquivo:** `src/App.tsx:139-157`

Para cada source, o loop chama `setAddUrl(source)` quando é YouTube; com duas URLs de vídeo na mesma lista/arraste, apenas a **última** abre o modal e as demais são silenciosamente descartadas. Para os demais sources, todos os `addDownload` disparam em paralelo sem limite — um `.txt` com centenas de links gera centenas de chamadas IPC/probes simultâneas e potencialmente centenas de toasts de erro.

**Correção:** acumular as URLs de YouTube em uma fila de pendências (ou abrir o modal para a primeira e enfileirar o restante com aviso) e limitar a concorrência do enfileiramento em lote.

### 7. Importação em lote: falha em um `.txt` descarta o lote inteiro; leitura de arquivo na Command Palette sem `.catch`

**Arquivos:** `src/components/DropOverlay.tsx:30-41`, `src/lib/drop.ts:25-43`, `src/components/CommandPalette.tsx:74-79`

- `sourcesFromPaths` faz `await ipc.readTextFile(path)` sem tratar erro por item; se um `.txt` falhar (permissão, > 8 MB, não UTF-8), a promise rejeita e o lote inteiro é perdido, incluindo `.torrent` e outros `.txt` já processados. O mesmo vale para `collectDropSources` no fallback DOM (`await file.text()`).
- Na `CommandPalette`, `file.text().then(...)` não tem `.catch`: falha de leitura gera rejeição não tratada sem feedback ao usuário.

**Correção:** capturar erro por arquivo, reportar com o nome do arquivo e continuar processando os demais; adicionar `.catch` com `reportError` na paleta.

### 8. Idioma inconsistente: UI em PT-BR exibe status e erros crus em inglês

**Arquivos:** `src/components/inspector/InspectorDrawer.tsx:98,138`, `src/components/ui/AttentionBadge.tsx:14,20`, `crates/siphon-queue/src/manager/completion.rs:83`, `src-tauri/src/commands.rs:32,52` (e outras mensagens de erro misturando PT/EN)

- O badge de atenção mostra `"Verifying SHA-256"` / `"Awaiting URL"`.
- O inspetor renderiza `download.hashStatus` (`verified`/`mismatch`) e `chunk.status` (`pending`/`active`/`done`) crus, e a linha 98 pode exibir `"sha256 · "` vazio quando ainda não há hash.
- `completion.rs:83` grava `"hash doesn't match the expected value"`, exibido direto no toast de falha e no inspetor; várias mensagens de `src-tauri` (`"download not found"`, `"invalid download id"`) contrastam com as mensagens em português.
- Testes (`AttentionBadge.test.tsx`, `InspectorDrawer.test.tsx:140`) fixam os rótulos em inglês, dificultando a correção.

**Correção:** mapear enums para rótulos PT-BR na UI (como já é feito em `STATE_LABELS`) e padronizar as mensagens de erro do backend em PT-BR (ou usar códigos + tradução na UI), atualizando os testes.

### 9. Acessibilidade de modais e toasts

**Arquivos:** `src/components/ui/Modal.tsx:16-60`, `src/components/ui/SonnerViewport.tsx:18`

- `role="dialog"` / `aria-modal="true"` estão no overlay (`Modal.tsx:58-59`), não no card; leitores de tela ainda enxergam o app ao fundo (não há `inert`/`aria-hidden` no `.app-shell`).
- O trap de foco só funciona quando o foco está no primeiro ou no último elemento do card; se o foco escapar para o fundo, `Tab` não é interceptado.
- O efeito depende de `[onClose]` (`Modal.tsx:53`), mas `App.tsx:187,190` passa arrows inline: a cada re-render do `App`, o cleanup restaura o foco ao elemento anterior e o efeito re-executa, roubando o foco de volta para o primeiro campo do modal.
- `SonnerViewport.tsx:18` usa `role="status"` para **todos** os toasts, inclusive `kind="error"`; erros deveriam usar `role="alert"`/`aria-live="assertive"`.

**Correção:** mover `role`/`aria-modal`/`aria-label` para o card, aplicar `inert` no app enquanto o modal estiver aberto, manter `onClose` em ref (ou dep estável), interceptar `Tab` quando o foco estiver fora do card, e usar `role="alert"` para toasts de erro.

### 10. Texto não selecionável e menu de contexto bloqueado globalmente

**Arquivos:** `src/styles/base.css:20`, `src/App.tsx:125-129`

`body { user-select: none }` (só `input` restaura seleção) somado ao `preventDefault` global de `contextmenu` impede o usuário de selecionar/copiar mensagens de erro, caminhos, URLs e o checksum exibido no inspetor (fora dos botões de cópia dedicados).

**Correção:** restringir `user-select: none` a elementos de chrome (botões, ícones, chrome da janela) e permitir seleção em textos/conteúdo; remover o bloqueio global de `contextmenu` ou aplicá-lo apenas fora de áreas de texto.

### 11. Shutdown silencioso e erros descartados com `let _ =`

**Arquivos:** `crates/siphon-queue/src/manager/commands.rs:201-217`, `src-tauri/src/tray.rs:52-60,28-29,77`, `src-tauri/src/events.rs:26,34,45,59`, `src-tauri/src/clipboard.rs:76`

- `shutdown` retorna `()` e apenas espera até o deadline; se os downloads não pausarem em 3 s, `tray.rs:57-59` chama `app.exit(0)` sem qualquer aviso/log, podendo perder progresso ainda não persistido.
- `events.rs:26` ignora o resultado de `open_path` do "abrir pasta ao concluir": se falhar, o usuário não recebe feedback algum.
- `window.show()`/`set_focus()`/`handle.hide()` e `app.emit(...)` descartam erros sem log.

**Correção:** fazer `shutdown` retornar `bool`/`Result` e registrar/decidir o que fazer no timeout; logar (ou reportar à UI) falhas de `open_path` e dos comandos de janela; para `emit`, ao menos `eprintln!` em falha inesperada.

---

## Nits, Optional, Consider e FYI

- **Nit:** testes de frontend (`Sidebar.test.tsx`, `Toolbar.test.tsx`, `StatusBar.test.tsx`, `BandwidthSparkline.test.tsx`) alteram o store Zustand sem `afterEach` de reset; os testes passam na ordem atual, mas ficam dependentes de ordem/estado residual. Adicionar um helper de reset compartilhado.
- **Nit revisado:** `src/lib/utils.ts`, `cn` e `class-variance-authority` estavam sem uso. A indicação inicial de que `BlurText`, `CountUp` e `SpotlightCard` também estavam sem uso era incorreta. `src/components/queue/EmptyState.tsx` importa os três.
- **Nit:** `InspectorDrawer.tsx:98` exibe `"sha256 · "` quando `computedHash` e `hashStatus` são nulos; usar `"—"` como fallback.
- **Nit:** `useChunks.ts:28-31` só faz `console.warn` em falha; em download não ativo a seção de chunks fica vazia permanentemente sem indicar erro.
- **Optional:** `SonnerViewport.tsx:58-85` captura `item` no closure no momento da criação; o `Set` `live` ignora atualizações de um mesmo `id`. Hoje os ids são sempre novos, então não há bug, mas a estrutura é frágil se um dia houver update de toast.
- **Consider:** `src/styles/tailwind.css` mantém dois sistemas de tokens em paralelo (tema shadcn em `:root`/`.dark` — `index.html` tem `class="dark"` — e `tokens.css` usado pelo app), com utilidades Tailwind restritas a quatro componentes de template. Vale consolidar ou documentar o escopo para evitar drift visual.
- **Consider:** `torrent_port_forwarding` só é lido no startup (`src-tauri/src/lib.rs:43`); `settings_set` salva mas não aplica em runtime. A UI já avisa "(requer reinício)" (`SettingsModal.tsx:209`), então é comportamento documentado, mas vale considerar recriar o `TorrentEngine` ou deixar explícito no modelo de settings.
- **FYI:** `shadcn` em devDependencies é usado via `@import "shadcn/tailwind.css"`; `radix-ui`, `@tanstack/react-virtual`, `cmdk` e `tw-animate-css` têm uso real. `useTaskbarProgress.ts:56` ignora o erro intencionalmente como fallback documentado de capability ausente.
- **FYI:** CSP e `devCsp` estão configuradas em `tauri.conf.json`; `.env*`, `*.db` e `*.part` estão no `.gitignore`; não há segredos hardcoded.

---

## Pontos fortes

- Fronteiras de módulo claras e tipagem forte em todo o backend e frontend.
- Bom uso de `thiserror`/enums de estado e máquina de transições em `DownloadState`, com testes cobrindo transições e estados terminais.
- Persistência SQLite com testes de integração por crate; fila com backoff, retry, verificação de hash e limpeza de chunks no mismatch.
- Testes de componentes e hooks cobrindo fluxos principais (106 testes) e lint/build/clippy limpos.

## Revisão complementar da base b52179bc

A seção anterior preserva o diagnóstico inicial. A árvore inicial continha apenas este relatório fora do controle de versão. Os itens a seguir são defeitos preexistentes e de correção obrigatória.

| Impacto | Arquivo | Comportamento e regressão a verificar |
|---|---|---|
| Alto | siphon-queue/manager/runner.rs | Ao liberar uma vaga durante o encerramento, o dispatcher pode iniciar outro download. Bloquear novas admissões à execução e testar uma fila com espera. |
| Alto | src-tauri/src/commands.rs | O arquivo pode crescer entre metadata e a leitura sem limite. Ler no máximo 8 MiB mais um byte e rejeitar excesso e arquivos não regulares. |
| Médio | siphon-media/src/info.rs e progress.rs | Totais de streams podem exceder u64. Testar valores extremos sem panic ou retorno modular. |
| Médio | src/lib/drop.ts, DropOverlay e CommandPalette | Listas extensas excedem o limite de argumentos do spread. O DOM e a paleta também precisam respeitar 8 MiB. Testar listas grandes e rejeição antes da leitura. |
| Médio | src/App.tsx | Registro IPC tardio pode cancelar a mesma inscrição duas vezes e falhas de registro ficam sem tratamento. Testar desmontagem e rejeição. |
| Médio | SonnerViewport e useChunks | Avisos expirados retêm callbacks e consultas sobrepostas podem regredir o progresso. Testar expiração e IPC lento. |
| Médio | useKeyboardShortcuts e AttentionBadge | Atalhos da fila permanecem ativos no diálogo de URL e MD5 aparece como SHA-256. Testar isolamento e algoritmo exibido. |
| Baixo | siphon-media/tests/media.rs | O log global compartilhado torna o resultado dependente da ordem dos testes. Isolar por diretório temporário. |
| Médio | src/components/queue/EmptyState.tsx | O importador da lista vazia interrompe o lote no primeiro erro e ignora a escolha de formato e o limite de tamanho. Usar o fluxo comum e testar a importação. |
| Médio | package-lock.json | npm audit sinalizou GHSA-p9q2-3w37-w9wr no minimatch 11.0.10, dependência transitiva de desenvolvimento. Atualizar apenas a cadeia afetada e repetir auditoria, lint e testes. |
| Baixo | InspectorDrawer.tsx | Um arquivo de zero bytes aparece com tamanho desconhecido. Distinguir zero de ausência de valor e testar a apresentação. |
| Baixo | useDocumentVisible.test.tsx e DownloadList.test.tsx | Eventos e atualizações fora de act geram avisos. Limpar os mocks e verificar a suíte sem avisos do React. |
| Baixo | vite.config.ts | O build gerou um único JS de 653.061 bytes. Separar o runtime React em arquivo cacheável e verificar os tamanhos sem elevar o limite do Vite. |

## Correções e verificações

Os 11 itens obrigatórios foram corrigidos. A tabela complementar agrupa os defeitos adicionais por fluxo. Todos os grupos receberam correções.

| Itens | Resultado |
|---|---|
| 1 | O módulo `drops.rs` vincula o caminho arrastado ao destino canônico, exige duas extensões .txt e arquivo regular, limita a leitura a 8 MiB mais o byte de detecção e consome a permissão depois de validar UTF-8. A janela é de 120 segundos com até 512 permissões. |
| 2, 4 e 5 | O roteador distingue URL sem suporte de falha da ferramenta. O motor classifica 408, 429 e encerramento sem diagnóstico como transitórios. A integração usa um executável Rust com logs isolados. Totais de mídia têm proteção contra estouro. |
| 3 | Os locks de produção afetados usam recuperação compartilhada com diagnóstico sem conteúdo do estado. O teste do limitador confirma que uma atualização posterior ao panic funciona. A recuperação do lock não desfaz mutações anteriores ao panic. |
| 6 e 7 | Arraste, paleta e tela vazia usam leitura por arquivo com limite comum. A fila mantém as escolhas de formato e limita a quatro chamadas simultâneas por fluxo de importação. Testes cobrem listas extensas, falhas parciais, inscrições tardias e resposta de um diálogo já fechado. |
| 8 a 10 | Rótulos e mensagens apontados estão em português. O inspetor diferencia valor ausente de zero, mostra falhas na consulta de blocos e respeita o algoritmo. O diálogo isola o fundo e mantém o foco. Alertas de erro, seleção de texto e menu contextual foram corrigidos. |
| 11 | A fila fecha o semáforo antes das pausas. A regressão antes da correção mostrou `[Paused, Downloading]`. Agora o segundo item permanece na fila. Ao exceder três segundos, o app registra o risco de progresso pendente e encerra com código 1. Falhas de janela, emissão e abertura de pasta geram diagnóstico. |
| Demais observações | Reset compartilhado do Zustand, limpeza e atualização de toasts, consultas sem sobreposição, atalhos suspensos em diálogos, escopo dos tokens e reinício do UPnP documentados. Removidos o utilitário e as duas dependências sem uso confirmado. Preservados os três componentes ativos e os itens informativos. |

A [correção de minimatch](https://github.com/advisories/GHSA-p9q2-3w37-w9wr) entrou no lockfile via npm. A revisão do diff confirmou minimatch 11.0.31, @isaacs/nonrecursive-glob-match 1.1.14 e brace-expansion 5.1.6. A remoção das dependências sem uso também eliminou clsx transitivo. Consulte o [histórico das alterações](https://github.com/isaacs/minimatch/compare/v11.0.10...v11.0.31).

### Evidências no Windows

| Comando | Saída ou resultado |
|---|---|
| `npm test -- --reporter=dot` | `Test Files 28 passed (28)` · `Tests 124 passed (124)`, sem avisos de act |
| `npm run lint` | ESLint saiu com código 0 |
| `npm run build` | TypeScript e Vite concluídos, 2795 módulos, JS principal de 433,55 kB e React de 218,23 kB. A verificação de 500.000 bytes por JS passou. |
| `npm audit` | `found 0 vulnerabilities` |
| `cargo fmt --all --check` | Código 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Código 0 |
| `cargo test --workspace --quiet` | 184 testes aprovados, zero falhas, incluindo 9 de integração de mídia |
| `git diff --check` | Código 0 |

Inverter a condição de fallback do roteador derrubou dois testes. Inverter o limite de tamanho no frontend derrubou três. Ambas as condições foram restauradas antes das suítes finais.

A verificação foi automatizada no Windows. Não houve execução manual da janela e da bandeja, teste no Linux, empacotamento do instalador nem captura com yt-dlp real. O ambiente não tinha cargo-audit instalado. O resultado de npm audit cobre apenas a árvore npm.
