# Siphon — Auditoria Técnica e Plano de Correção

> **Escopo:** leitura e análise read-only de todo o projeto — nenhum arquivo de código foi alterado. Comandos de verificação executados: `tsc --noEmit`, `eslint .`, `cargo clippy --workspace --all-targets` (exit 0), `vitest run` (25 arquivos / 105 testes, todos passam). `cargo test --workspace` NÃO foi executado nesta rodada. `cargo audit` e `npm audit` NÃO foram executados (requerem rede).
> **Data:** 2026-12-22 · **Versão auditada:** 0.3.0 (tag `v0.3.0` + alterações não commitadas na árvore de trabalho: command palette, batch actions, taskbar progress, toasts sonner, drop-overlay — ~1.300 linhas).

## 1. Resumo Executivo

Siphon é um gerenciador de downloads desktop (Tauri 2 + React 19 + Rust workspace) v0.3.0, com motor HTTP multi-conexão + work-stealing, torrents (librqbit), captura via yt-dlp/FFmpeg, SQLite (WAL) e UI dark no estilo DESIGN.md. O repositório está em estado **verde**: `tsc --noEmit`, `eslint .`, `cargo clippy --workspace --all-targets` (exit 0), `vitest run` (25 arquivos / 105 testes, todos passam). CI (Windows + Ubuntu) roda lint/typecheck/test/build/fmt/clippy/test.

O projeto é saudável em engenharia (arquitetura desacoplada siphon-core/store/queue/shell, IPC tipado, capabilities mínimas, CSP restritiva, sem segredos commitados), mas **não está pronto para produção**: há duas brechas reais de fronteira de IPC (leitura arbitrária de `.txt`, escrita em pasta arbitrária), um problema de segurança padrão no torrent (UPnP port-forwarding ativo por padrão), uma rota silenciosa de corrupção de arquivo no caminho de rede single-stream mais curto, e vários vazamentos/races de UI e de estado.

---

## 2. Problemas Encontrados

### [CRÍTICO]

**C1. `read_text_file`: primitiva de leitura de arquivo arbitrário na IPC**
`src-tauri/src/commands.rs:182-200` — accepts qualquer caminho absoluto que termine em `.txt` (≤ 8 MB), sem nenhuma restrição de diretório. Um XSS no webview (ou uma chamada maliciosa de qualquer origem) lê qualquer `.txt` visível pelo processo: `~/Documents/senha.txt`, `/etc/passwd` com extensão `.txt`, etc. O webview é confiável hoje, mas a fronteira IPC não é fronteira de segurança — e esse canal existe exatamente para arquivos descartados pelo usuário, que já deveriam vir do evento nativo de drop (não de um string do webview).

**C2. `download_add`: `destinationDir` não validado → escrita arbitrária**
`src-tauri/src/commands.rs:36-53` — `options.destination_dir` vem do webview e vai direto para `state.queue.add(url, options)`. Nada verifica se o diretório existe, é sistema de arquivos, está dentro da pasta configurada ou é gravável. A UI restringe via picker de pasta, mas o backend não re-checa — webview adulterado faz o motor gravar em `C:\Windows\System32\foo.txt` ou equivalente.

**C3. Torrent: UPnP port-forwarding ligado por padrão**
`crates/siphon-torrent/src/config.rs:30-41` (`TorrentConfig::desktop`) — `port_forwarding: true` padrão. Um gerenciador de downloads não deveria, por padrão, pedir ao roteador que redirecione uma porta recebida (tráfego de peers entrando em um porto randomizado). Deveria default `false` ou ser opt-in explícito do usuário.

**C4. Torrent: `overwrite: true` na retomada**
`crates/siphon-torrent/src/transfer.rs:48-54` — `AddTorrentOptions { overwrite: true, … }` com o comentário "Resuming means reopening files already in the working folder". Se librqbit usar `overwrite` para truncar/re-criar arquivos existentes (que é o nome do campo), a retomada de um torrent pausado **descarta pedaços já baixados**. Precisa ser verificado contra a documentação/código de `librqbit`; se for verdade, é perda de dados silenciosa — bloqueia release.

**C5. `single.rs`: refetch de servidor curto deixa cauda stale**
`crates/siphon-core/src/http/single.rs:55-66` (reset path) — quando `!probed.supports_ranges && downloaded > 0`, o código zera `downloaded = 0` mas mantém o writer em modo `resume` (sem truncar, `writer.rs:25` truncaria só em `create`). Se o novo stream for **mais curto** que o arquivo parcial anterior, os bytes antigos além do novo EOF lingeram no arquivo — um download "completo" com cauda de lixo silenciosa. Combinado com `writer.rs:37-50` (resume estende o arquivo com zeros sem verificar conteúdo), é um caminho de corrupção real.

---

### [MÉDIO]

**M1. `src-tauri/src/lib.rs:72-73, 66-71` — `queue.recover()` chamado DEPOIS de `queue.start()`**. A `dispatch_loop` dispara `spawn_ready` antes de `recover()` flippar `Probing → Queued`, aplicando um registro interrompido duas vezes (mesmo que na prática o filtro `Queued` mitiga). Ordem deve ser `recover()` → `start()`.

**M2. `src/App.tsx:33-113` — listener unlisten-registration race**. Todos os `ipc.onX(...).then(unlisten => unlisteners.push(unlisten))` registram o cleanup em race: na primeira montagem (StrictMode dev / remounts), os unlisten não são nunca chamados → listeners Tauri duplicados, toasts duplicados ("Download concluído"), callbacks IPC duplicados. O padrão correto é armazenar `Promise<unlisten>` e aguardar no cleanup.

**M3. `src/stores/downloads.ts:208-223` + `177-190` — `chunksById` vazamento**. `removeDownload` e `replaceDownloads` nunca removem `chunksById[id]` — cada reload acumula entradas órfãs para downloads inexistentes, para sempre.

**M4. `src/components/layout/Sidebar.tsx` — re-render a cada tick de telemetria**. `useDownloadsStore((state) => state.items)` + re-filtragem (~11 passes `.filter()` por tick: status de 4 filtros + ~7 categorias) roda 5-10x/s. VIOLA o próprio comentário de `useTaskbarProgress.ts` que afirma que telemetria não pode re-renderizar a app.

**M5. `crates/siphon-queue/src/manager/completion.rs:47-79` — falha de verificação de hash deixa `.part` órfão**. Em mismatch: chunks limpos, progresso zerado, `hash_status="mismatch"`, mas o arquivo `.part` fica no disco inconsistente; retry reinicia do 0 — precisa truncar/remover.

**M6. `crates/siphon-queue/src/manager/runner.rs:318-343` — `.part` ausente com chunks presentes → re-download silencioso de tudo**. Sem tentativa de preservar o progresso ou confirmar com o usuário; o download "recomeça de zero" sem aviso (viola anti-objetivo da spec: "Recomeçar um download do zero sem aviso explícito").

**M7. `crates/siphon-torrent/src/source.rs:126-140` — cap de tamanho não é aplicado durante a leitura**. O body inteiro é bufferizado em memória antes do `.len()` check — servidor hostil envia corpo sem limite. (`is_oversized` só olha `content_length` antes.)

**M8. `crates/siphon-core/src/filename.rs:172` — `unreachable!` em espaço de sufixo esgotado**. O loop `1u32..` passa o limite e panicam numa rota influenciada por input hostil (nome de arquivo vindo do `Content-Disposition` do servidor + diretório cheio). Deve retornar `Err`/fallback aleatório. MESMO padrão `expect(...)` em hot paths (`scheduler.rs:103`, `worker.rs:34,75,89,114,294`, `limiter.rs:61,104`, `manager/mod.rs:135,215-234`, `media/engine.rs:53-55`) — latentes, mas devem virar erros propagados ou graceful degradation.

**M9. `src/components/modals/SettingsModal.tsx:48-52` — draft sobrescrito por store updates**. `useEffect(...[settings])` recria `draft` a cada mudança do store enquanto o usuário digita (ex: `load()` resolve após o diálogo abrir) — edições perdidas silenciosamente.

**M10. `src/components/queue/BatchBar.tsx:29-50` — awaits sequenciais + falha parcial inconsistente**. `remove()` remove itens e chama `removeDownload` antes do primeiro `ipc.remove` falhar → backend/frontend ficam inconsistentes (linhas apagadas localmente, arquivos mantidos). Deve ser best-effort com contagem honesta de sucessos/falhas.

**M11. Toasts: `src/components/ui/Toast.tsx` é código morto**. App renderiza `SonnerViewport` (sonner); `Toast.tsx` só é importado por seu próprio teste. Dois sistemas de toast em paralelo — consolidar ou remover.

**M12. `src/components/ui/Modal.tsx` + `ConfirmDialog.tsx` — sem focus trap, sem restore de foco, sem Escape/backdrop**. `role="dialog" aria-modal="true"` mas teclado/leitor podem tabular para trás do overlay; ConfirmDialog (ações destrutivas) não fecha com Esc. `UpdateUrlModal`/`AddUrlModal` também não submetem com Enter.

**M13. `src/components/DropOverlay.tsx:99-103` + `src/lib/drop.ts:32-41` — rejeição não tratada no caminho DOM-drop**. `collectDropSources(...).then(...)` sem `.catch` — `await file.text()` pode rejeitar e vazar como erro não tratado (o caminho nativo tem `.catch` + `reportError`; o DOM não).

**M14. Estado da máquina: `crates/siphon-core/src/state.rs:42-52` — `Probing → Completed` é permitido**. O estado de `Probing` aceita ir direto para terminal `Completed` (que deve ser terminal). Um download nunca baixado pode ser marcado como completo. Callers não precisam emitir isso, mas a máquina não o rejeita — deve proibir.

**M15. `crates/siphon-core/src/http/single.rs:57` e `http/multi.rs:76-78` — validator reutilizado após troca de URL**. O validator (ETag/Last-Modified) é criado uma vez a partir do probe original; após `update_url`, o probe do novo URL é descartado — mesma ETag, conteúdo diferente = aceita retroativamente. Adicionar a novo validator após swap.

**M16. `src-tauri/src/tray.rs:52-61` — quit com downloads ativos**. Shutdown 3s → `app.exit(0)` mesmo com in-flight writes: chunks pendentes no canal unbounded são perdidos silenciosamente, `.part` files ficam inconsistentes. Não corrompe banco (WAL), mas perde progresso.

**M17. `crates/siphon-store/src/db.rs:42,62,70` — sem `busy_timeout`**. `PRAGMA journal_mode=WAL` e `foreign_keys=ON`, mas sem `busy_timeout` — escritores concorrentes (comandos IPC + persister) sofrem `SQLITE_BUSY` instantâneo.

**M18. `crates/siphon-store/src/models.rs:209-215` — fallback silencioso de `download_dir`**. `USERPROFILE`/`HOME` ausentes → `empty PathBuf` → `.join("Downloads")` → **relativo `"Downloads"`** que passa na validação (só checa não-vazio, linha 130-132) → downloads caem em `./Downloads` no CWD. Também `global_speed_limit: Some(0)` vira `None` (limite desligado) sem erro — typo = "ilimitado".

**M19. `crates/siphon-queue/src/manager/progress.rs:70-73` — canal de persistência unbounded**. Se o persister travar, o canal cresce sem limite. (`completion.rs:17-43` tem também race entre re-ler o record e o rename — o record pode sumir; arquivo fica `.part` órfão.)

**M20. `crates/siphon-core/src/http/multi.rs:90` + `http/worker.rs:136-138` — leak de `active` contador em abort**. `fetch_sub` pode não rodar (abort durante `stream_range`); `store(0)` em multi.rs mascar via race — progresso extra exibido incorretamente em algumas ordens.

**M21. `vite` build config: `resolve.tsconfigPaths: true` in `vite.config.ts`** — verificar compatibilidade: no Vite 8 existe, mas é um caminho não usado (`@/*` alias nunca resolvido no código — não existe imports `@/`); não é bug, mas config misleading. Usar `optimizeDeps`/`build` explicito ou apagar.

**M22. `src/components/layout/StatusBar.tsx:33` — versão hardcoded `v0.2.0`** (package.json/tauri.conf.json/Cargo.toml estão todos em 0.3.0) — importar da fonte única de verdade.

**M23. `crates/siphon-store/src/download_fields.rs:37-49`** — `filename_reserved` considera downloads **failed** como reservando o nome — download falhado mantido na lista bloqueia novo download do mesmo arquivo até o usuário limpar. Excluir `Failed` dos reservados.

**M24. `package.json:31` — `shadcn` (CLI de componentes) está em `dependencies`**. É ferramenta de build dev; mover para `devDependencies`.

---

### [BAIXO]

- `src/lib/utils.ts` re-exporta `cn` do pacote `cn` — alias `@/*` morto em tsconfig/components.json (sem imports `@/`); `vite.config.ts` tem `resolve.tsconfigPaths` — config misleading mas inócuo.
- `src/hooks/useChunks.ts:7-13` + `src/lib/download-state.ts:13-19` + Sidebar — `ACTIVE_STATES` duplicado em 3 arquivos (drift risco); `isTauri()` duplicado em `DropOverlay.tsx:12-14` e `useTaskbarProgress.ts:9-11`.
- `src/hooks/useChunks.ts:40` + `InspectorDrawer.tsx:31` — polling duplo: Row e Inspector fazem polling de `download_chunks` a cada 2 s para o mesmo download, ambos escrevendo o mesmo `chunksById[id]`.
- `DownloadList`/`ChunkMap`/`AttentionBadge.tsx:12-25` — `aria-label` em `<span>` sem focusable; textos em inglês ("Verifying SHA-256"/"Awaiting URL") na UI pt-BR.
- `src/components/layout/StatusBar.tsx` — `formatSpeed` de bytes/s com base 1000 vs. 1024 — consistente mas divergente do padrão.
- `src/test/*` — `ipc-mock.ts:94-99` cast `as Settings` esconde drift futura entre `SettingsPatch` e `Settings`: usar tipo estreito em vez de cast.
- `README.md:130-133` — diz "v0.2 (current)" mas versão é 0.3.0; `docs/spec.md` (v0.1) e `docs/plan.md` (v0.1) já estão desatualizados; sem `.env.example` (não há segredos — mas ausência documenta nada sobre variáveis de ambiente; spec pedia `.env` documentado).
- Sincronização: `download_clear_finished`/`download_retry` só aceitam estados específicos — testado.

---

## 3. Plano de Correção Passo a Passo

Ordenado por dependência lógica: segurança de fronteira de IPC primeiro (protege tudo), depois integridade de dados (corrupção/perda de progresso), depois reliability/UX (UI previsível), depois docs/CI.

- [ ] **P0-1. Bloquear C1 — scope de `read_text_file`:** restrinja o comando a só aceitar caminhos vindos do evento de drop nativo (ou, no mínimo, nega caminhos fora da pasta de downloads/pasta de import; rejeitar `.txt` com mais de 8MB e com extensão diferente já é feito). Critério: webview não lê mais de um caminho arbitrário.
- [ ] **P0-2. Bloquear C2 — validar `destinationDir` em `download_add`:** verifica existência/dir/gravável antes do `queue.add` (reutilizar a validação de `models.rs` que já existe; acrescentar check de diretório). Critério: teste unitário aceita diretório válido e rejeita string vazia/relativo perigoso.
- [ ] **P0-3. Bloquear C3 — UPnP padrão desligado:** `TorrentConfig::desktop` → `port_forwarding: false`; opt-in via settings (adicionar `torrent_port_forwarding: bool` default false, UI toggle). Critério: por padrão não sobe port-forwarding; o toggle existe e persiste.
- [ ] **P0-4. Bloquear C4/C5 — verificar + corrigir corrupção de arquivo:**
  - [ ] Verificar `overwrite: true` contra librqbit (documentação + código); se recria, mudá para `overwrite: false` e testar resume de torrent pausado.
  - [ ] Corrigir `single.rs:57-63`: ao resetar para 0 com servidor sem ranges, truncar o writer para o novo total ou apagar o arquivo parcial — nunca deixar cauda stale. Critério: teste com servidor curto retorna EOF e arquivo com tamanho novo.
- [ ] **P1-1. Corrigir M14 — proibir `Probing → Completed`** em `state.rs` + adicionar teste unitário.
- [ ] **P1-2. Corrigir M1 — `recover()` antes de `start()`** em `src-tauri/src/lib.rs:66-73` (trocar ordem; documentar).
- [ ] **P1-3. Corrigir M2 — cleanup de listeners em `src/App.tsx`**: armazenar `Promise<unlisten>` e aguardar no cleanup (padrão `cancelled` flag) — evita listeners duplicados em StrictMode.
- [ ] **P1-4. Corrigir M3 — `chunksById` leak** em `downloads.ts`: filtrar em `removeDownload` e `replaceDownloads`.
- [ ] **P1-5. Corrigir M17 — `busy_timeout` + `journal_mode`** em `db.rs` (`PRAGMA busy_timeout = 5000` + testar concorrência).
- [ ] **P1-6. Corrigir M18 — fallback de `download_dir`**: quando `USERPROFILE/HOME` ausente, falhar de forma clara (erro explícito) em vez de produzir `./Downloads`; validar `global_speed_limit > 0` em `normalized()` com erro ou clamp válido.
- [ ] **P1-7. Corrigir M6 — `runner.rs:318-343`**: caminho `.part` ausente + chunks presentes → pedir confirmação ao usuário (ou re-baixar com toast de aviso) em vez de reset silencioso. Critério: teste cobre o cenário.
- [ ] **P1-8. Corrigir M5 — falha de hash deixa `.part` órfão** em `completion.rs`: apagar ou truncar o `.part` após mismatch; confirmar que retry re-baixa do 0.
- [ ] **P1-9. Corrigir M15 — validator refresh após troca de URL** em `http/multi.rs:76-78`: reler e substituir o validator no fluxo `await_new_url`.
- [ ] **P1-10. Corrigir M10 — BatchBar best-effort honesto**: paralelo/Promise.allSettled, reportar quantos realmente falharam (ou remover entradas só das que confirmam sucesso).
- [ ] **P2-1. Corrigir M4 — Sidebar re-renders**: extrair atalhos (selector de `items`/`totals` mais seletores por seção, `React.memo` ou memoização manual de `categoryCounts`).
- [ ] **P2-2. Corrigir M11 — Toast.tsx morto**: remover `Toast.tsx` + `Toast.test.tsx` (manter só sonner); confirmar via grep que nada mais importa.
- [ ] **P2-3. Corrigir M12 — focus trap/restore** em `Modal.tsx` + `ConfirmDialog.tsx` (Escape, backdrop, restore focus, focus inicial); Enter-submit em `AddUrlModal`/`UpdateUrlModal`.
- [ ] **P2-4. Corrigir M13 — rejeição não tratada** em `DropOverlay.tsx:99-103` (adicionar `.catch` + `reportError`).
- [ ] **P2-5. Corrigir M13/M26 — `App.tsx enqueueSources`**: múltiplas URLs do mesmo drop não devem abrir múltiplas `AddUrlModal`s de uma vez (última vence); enfileirar todos e tratar conflito de opções de formato como estado único.
- [ ] **P2-6. Corrigir M16 — quit limpo**: `shutdown(timeout)` deve interromper persister/engines ativos (graceful drain antes de exit); documentar trade-off.
- [ ] **P2-7. Corrigir M7 — torrent source.rs**: enforce de cap incluindo a leitura (`take(n)` ou equivalente).
- [ ] **P2-8. Corrigir M19 — canal de persistência unbounded**: bounded/select com back-pressure ou drop com log; e `finish_completed` race (re-ler record → se sumir, sair com erro claro).
- [ ] **P2-9. Corrigir M23/M22/M24**:
  - `filename_reserved` exclui `Failed`.
  - StatusBar versão: importar de fonte única (ex: `import { version } from "../pkg-info"` gerado pelo Vite plugin ou `__APP_VERSION__` injected).
  - `shadcn` → `devDependencies`.
- [ ] **P3-1. Corrigir M8 — panics `unreachable!`/`expect`**: remover/corrigir conforme o audit core (filename.rs L172 em primeiro — input hostil).
- [ ] **P3-2. Corrigir M20**: leak `active` contador (`worker.rs:136-138`) — propagar posição real antes de `fetch_add` em abort, ou armazenar `store(0)` no final do run; resolver por abort-and-store.
- [ ] **P3-3. Limpeza de duplicados**: `ACTIVE_STATES` e `isTauri` unificados em `lib/`; `ACTIVE_STATES` único consumido por `useTaskbarProgress`/`useChunks`/Sidebar; `chunk` poll único (Row ou Inspector, não ambos).
- [ ] **P3-4. A11y e consistência**: `ChunkMap` focusable ou sem aria-label em span; `AttentionBadge` strings pt-BR (`"Verificando SHA-256"`/`"Aguardando URL"`); etc.
- [ ] **P4-1. Docs + CI**:
  - Atualizar README (v0.2 → v0.3.0), spec/plan (v0.1 → v0.3.0) e adicionar `.env.example` (mesmo vazio com as chaves documentadas).
  - CI: adicionar `cargo audit` e `npm audit` (ou `npm audit --audit-level=moderate`) em `.github/workflows/ci.yml`; documentar release como draft com checksums.
  - Rodar `cargo test --workspace` e `cargo fmt --check` e `cargo clippy --workspace -- -D warnings` como verificação final.

---

## 4. Observações positivas (manter)

- **SQL**: toda query parametrizada; `format!` só sobre o constante `COLUMNS`; migrations transacionais com `user_version` gated e idempotentes.
- **Máquina de estados**: store impõe transições válidas sob o mesmo mutex da escrita; terminal states corretamente rejeitam tudo.
- **Range math**: `plan_initial`/`split_remaining`/`missing_ranges`/`covered_ranges` verificados — sem gaps, sem overflow > 4 GiB, touch ranges merge, teste 12 GiB verde.
- **Escrita posicional + pré-alocação**: `set_len` sem zero-fill; Windows `seek_write` re-tenta `Interrupted`; resume nunca trunca (pairing correto com `create`).
- **Contrato IPC**: commands.rs/events.rs/dto.rs/lib/ipc.ts concordam em nome/payload (`download:state`, `telemetry:batch` camelCase, `clipboard:url`, `downloads:resync`); capabilities mínimas; CSP restritiva; sem segredos commitados; sem `.env` no repo.
- **Estados**: uma única máquina de estado com transições persistentes; telemetry nunca sobrescreve estado de `download:state` (só números) — design sólido.

---

## 5. Limites desta auditoria

- `cargo test --workspace` **não foi executado** nesta rodada (vitest + typecheck + eslint rodaram; clippy passou).
- Não verifiquei a semântica exata do `overwrite: true` no código do `librqbit` (dado externo esperado no P0-4).
- `cargo audit` e `npm audit` **não foram executados** (precisariam de rede); dependências (541 pacotes npm) não foram auditadas por vulnerabilidade.
- O audit foi read-only; nenhuma linha de código foi alterada. Falhar nos testes de verificação após corrigir P0/P1 antes de promover qualquer correção para commit.
