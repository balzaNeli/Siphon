# Siphon v0.1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `subagent-driven-development` (recommended) or `executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Entregar o Siphon v0.1: gerenciador de downloads desktop (Windows/Linux) com motor HTTP multi-conexão, work-stealing, retomada, troca de URL e UI fluida do `DESIGN.md`.

**Architecture:** Workspace Rust com `siphon-core` (motor e trait `DownloadEngine`), `siphon-store` (SQLite), `siphon-queue` (fila e telemetria) e `siphon-app` (shell Tauri 2), mais frontend React 19/TS/Vite consumindo comandos e eventos em lote.

**Tech Stack:** Rust (tokio, reqwest/rustls, rusqlite bundled, uuid, url, sha2, md-5, async-trait, thiserror), Tauri 2, React 19, TypeScript strict, Vite, zustand, TanStack Virtual, Vitest + RTL, `@fontsource-variable/inter`.

**Spec:** `docs/spec.md`

## Global Constraints

- Plataformas: Windows 10+ (WebView2) e Linux (WebKitGTK 4.1, Ubuntu 22.04+).
- Stack fixa: Tauri 2, Rust stable, React 19, TypeScript `strict`, Vite, rusqlite (bundled, WAL), zustand, TanStack Virtual, `@fontsource-variable/inter`.
- Defaults: 3 downloads ativos, 8 conexões/download (teto global 24), chunk mínimo 1 MiB, 10 retries, backoff 0,5 s → 60 s com jitter, buffer 256 KiB/conexão.
- Telemetria em lote a 5–10 Hz (tick de 200 ms); clipboard a cada 500 ms.
- Pré-alocação com `File::set_len` (sem zerar); escrita por offset; bitmap persistido ≤ 1×/s; `fsync` ao concluir.
- UI em pt-BR, tokens do `DESIGN.md`, Inter local com `tnum`/`cv05`.
- Fechar a janela esconde para a bandeja; o motor e o clipboard continuam.
- Somente `http`/`https`; nomes sanitizados; nenhum segredo no código.
- TDD (Red → Green → Refactor) e Conventional Commits em todas as tarefas.

## Review Focus

- Servidor ignora `Range` e responde `200` → deve cair para conexão única e concluir o arquivo (Task 10).
- Recurso muda entre sessões (ETag/tamanho) → retomada falha com `ResourceChanged` em vez de corromper (Task 12).
- Disco cheio ou permissão negada → falha com mensagem clara e arquivo parcial preservado (Tasks 8 e 17).
- Pausa/crash no meio de um chunk → bitmap persistido permite retomar sem buracos nem sobrescrita fora de ordem (Tasks 15 e 17).
- URL no clipboard com pontuação no final ou várias URLs → extrai a primeira URL http(s) válida e deduplica (Task 19).

---

### Task 1: Workspace bootstrap (Rust + frontend)

**Files:**
- Create: `Cargo.toml`, `rustfmt.toml`, `.gitignore`, `crates/siphon-core/Cargo.toml`, `crates/siphon-core/src/lib.rs`, `crates/siphon-store/Cargo.toml`, `crates/siphon-store/src/lib.rs`, `crates/siphon-queue/Cargo.toml`, `crates/siphon-queue/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `package.json`, `vite.config.ts`, `tsconfig.json`, `tsconfig.node.json`, `index.html`, `eslint.config.js`, `src/main.tsx`, `src/App.tsx`, `src/test/setup.ts`
- Test: `src/App.test.tsx`

**Interfaces:**
- Produces: workspace com membros `crates/siphon-core`, `crates/siphon-store`, `crates/siphon-queue`, `src-tauri`; scripts npm `dev`, `build`, `test`, `typecheck`, `lint`, `tauri`; componente raiz `App`.

- [ ] **Step 1: Inicializar o repositório**

```powershell
git init
```
Criar `.gitignore` com `node_modules/`, `dist/`, `target/`, `*.db`, `.env`, `src-tauri/target/`.

- [ ] **Step 2: Criar o workspace Rust**

Workspace com `resolver = "2"`, `[workspace.package]` (version `0.1.0`, edition `2021`) e `[workspace.dependencies]` para tokio (full), reqwest (rustls-tls), rusqlite (bundled), uuid (v4, serde), url (serde), serde (derive), serde_json, thiserror, async-trait, sha2, md-5. Os crates são stubs (`lib.rs` vazio) por enquanto.
`src-tauri` usa Tauri 2 com `build.rs` (`tauri_build::build()`), `tauri.conf.json` mínimo (productName `Siphon`, identifier `com.siphon.app`, janela 1200×800 mínimo 900×600, `decorations: false`, `frontendDist: "../dist"`, `devUrl: "http://localhost:1420"`).

- [ ] **Step 3: Scaffold do frontend**

Dependências: `react`, `react-dom`, `zustand`, `@tanstack/react-virtual`, `@fontsource-variable/inter`, `@tauri-apps/api`, `@tauri-apps/plugin-opener`, `@tauri-apps/plugin-dialog`. Dev: `vite`, `@vitejs/plugin-react`, `typescript`, `vitest`, `jsdom`, `@testing-library/react`, `@testing-library/jest-dom`, `@testing-library/user-event`, `@types/react`, `@types/react-dom`, `eslint`, `@eslint/js`, `typescript-eslint`, `@tauri-apps/cli`.
`tsconfig.json` com `strict`, `noUncheckedIndexedAccess`, `jsx: react-jsx`. `vite.config.ts` com porta 1420 `strictPort`, `envPrefix: ["VITE_", "TAURI_"]`, alvo de teste `jsdom` e `setupFiles: ["src/test/setup.ts"]`. `src/test/setup.ts` importa `@testing-library/jest-dom/vitest`.

- [ ] **Step 4: Escrever o teste que falha**

```tsx
// src/App.test.tsx
import { render, screen } from "@testing-library/react";
import { App } from "./App";

it("renders the Siphon brand", () => {
  render(<App />);
  expect(screen.getByText("Siphon")).toBeInTheDocument();
});
```

- [ ] **Step 5: Rodar e confirmar a falha**

Run: `npm test -- src/App.test.tsx`
Expected: FAIL porque `App` ainda não existe.

- [ ] **Step 6: Implementar o mínimo**

`src/App.tsx` exporta `App` renderizando `<main>Siphon</main>`; `src/main.tsx` monta em `#root`; `index.html` com `<div id="root">`.

- [ ] **Step 7: Verificar tudo**

Run: `cargo test --workspace` → PASS (0 testes, compila)
Run: `cargo clippy --workspace -- -D warnings` → PASS
Run: `npm run typecheck` → PASS
Run: `npm test` → PASS (1 teste)
Run: `npm run build` → PASS

- [ ] **Step 8: Commit**

```powershell
git add -A
git commit -m "chore: bootstrap workspace and frontend"
```

---

### Task 2: Tipos de domínio e máquina de estados

**Files:**
- Create: `crates/siphon-core/src/types.rs`, `crates/siphon-core/src/state.rs`
- Modify: `crates/siphon-core/src/lib.rs` (`pub mod types; pub mod state;`), `crates/siphon-core/Cargo.toml` (uuid, url, serde, thiserror)

**Interfaces:**
- Produces (em `types.rs`): `DownloadId = uuid::Uuid`; `DownloadSpec { id, url: Url, destination_dir: PathBuf, filename: String, connections: u16 }`; `Probe { final_url: Url, filename: Option<String>, total_bytes: Option<u64>, supports_ranges: bool, etag: Option<String>, last_modified: Option<String> }`; `Chunk { index: u32, start: u64, end: u64, downloaded: u64 }` (`[start, end)`); `ResumeState { total_bytes: u64, etag: Option<String>, last_modified: Option<String>, chunks: Vec<Chunk> }`; `DownloadTask { spec: DownloadSpec, resume: Option<ResumeState> }`; `EngineStats { steals: u32, retries: u32 }` (Default).
- Produces (em `state.rs`): `DownloadState { Queued, Probing, Downloading, Paused, Retrying, AwaitingUrl, Verifying, Completed, Failed, Cancelled }` com `can_transition_to`, `is_terminal`, `as_str`, `FromStr`; `StateMachine::new(initial)`, `transition(next) -> Result<(), InvalidTransition>`, `state()`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn queued_only_starts_or_cancels() {
    assert!(DownloadState::Queued.can_transition_to(DownloadState::Probing));
    assert!(DownloadState::Queued.can_transition_to(DownloadState::Cancelled));
    assert!(!DownloadState::Queued.can_transition_to(DownloadState::Completed));
}

#[test]
fn terminal_states_never_transition() {
    for s in [DownloadState::Completed, DownloadState::Failed, DownloadState::Cancelled] {
        assert!(s.is_terminal());
        assert!(!s.can_transition_to(DownloadState::Downloading));
    }
}

#[test]
fn state_strings_roundtrip_and_serialize_camel_case() {
    for s in DownloadState::ALL {
        assert_eq!(DownloadState::from_str(s.as_str()).unwrap(), s);
    }
    assert_eq!(serde_json::to_string(&DownloadState::AwaitingUrl).unwrap(), "\"awaitingUrl\"");
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core state`
Expected: FAIL (não compila: `DownloadState` não existe).

- [ ] **Step 3: Implementar**

Enum com `#[derive(Serialize, Deserialize)]` e `#[serde(rename_all = "camelCase")]`; `as_str`/`FromStr` com valores estáveis em snake_case (`awaiting_url` etc.); tabela de transições: `Queued→{Probing,Cancelled}`, `Probing→{Downloading,Retrying,AwaitingUrl,Failed,Cancelled}`, `Downloading→{Paused,Retrying,AwaitingUrl,Verifying,Completed,Failed,Cancelled}`, `Paused→{Downloading,Cancelled}`, `Retrying→{Downloading,AwaitingUrl,Failed,Cancelled}`, `AwaitingUrl→{Downloading,Cancelled}`, `Verifying→{Completed,Failed}`, terminais `→{}`. `StateMachine` guarda o estado atual e retorna `InvalidTransition { from, to }`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core state`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): domain types and download state machine"
```

---

### Task 3: Nome de arquivo (derivação, sanitização, colisão)

**Files:**
- Create: `crates/siphon-core/src/filename.rs`
- Modify: `crates/siphon-core/src/lib.rs`, `crates/siphon-core/Cargo.toml` (dev: tempfile)

**Interfaces:**
- Produces: `derive_filename(content_disposition: Option<&str>, url: &Url) -> String`; `sanitize_filename(raw: &str) -> String`; `unique_filename(dir: &Path, filename: &str) -> String`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn prefers_rfc5987_content_disposition() {
    let url = Url::parse("https://example.com/a8f92b_final_v2.zip").unwrap();
    let cd = "attachment; filename*=UTF-8''Relat%C3%B3rio%20final.pdf";
    assert_eq!(derive_filename(Some(cd), &url), "Relatório final.pdf");
}

#[test]
fn strips_traversal_and_windows_reserved_names() {
    assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
    assert_eq!(sanitize_filename("CON.txt"), "_CON.txt");
    assert_eq!(sanitize_filename("nome. "), "nome");
}

#[test]
fn disambiguates_existing_names() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("arquivo.zip"), b"x").unwrap();
    assert_eq!(unique_filename(dir.path(), "arquivo.zip"), "arquivo (1).zip");
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core filename`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

`derive_filename`: tenta `filename*=` (RFC 5987, URL-decode), depois `filename=`, depois o último segmento do path da URL, senão `"download"`; sempre passa por `sanitize_filename`.
`sanitize_filename`: usa só o último componente (separa em `/` e `\`), remove caracteres de controle e `<>:"|?*`, apara pontos/espaços finais, prefixa `_` se o stem for reservado do Windows (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`, case-insensitive), limita a 200 chars preservando a extensão.
`unique_filename`: se existir, insere ` (n)` antes da extensão até não colidir.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core filename`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): filename derivation and sanitization"
```

---

### Task 4: Classificação de erros e backoff

**Files:**
- Create: `crates/siphon-core/src/retry.rs`
- Modify: `crates/siphon-core/src/lib.rs`

**Interfaces:**
- Produces: `ErrorKind { Network, Timeout, Server, AuthExpired, NotFound, DiskFull, Permission, InvalidUrl, ResourceChanged, Cancelled }`; `EngineError { kind: ErrorKind, message: String }` com `new(kind, msg)` e `is_retryable()`; `classify_status(status: u16) -> ErrorKind`; `Backoff::new(base: Duration, cap: Duration)` e `next_delay(&mut self, jitter: f64) -> Duration` (jitter `[0,1]`, full jitter: `min(cap, base·2^attempt) · jitter`).

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn retries_only_transient_errors() {
    assert!(EngineError::new(ErrorKind::Timeout, "t").is_retryable());
    assert!(EngineError::new(ErrorKind::Server, "500").is_retryable());
    assert!(!EngineError::new(ErrorKind::AuthExpired, "403").is_retryable());
    assert!(!EngineError::new(ErrorKind::DiskFull, "x").is_retryable());
}

#[test]
fn maps_http_status_to_error_kind() {
    assert_eq!(classify_status(410), ErrorKind::AuthExpired);
    assert_eq!(classify_status(404), ErrorKind::NotFound);
    assert_eq!(classify_status(503), ErrorKind::Server);
}

#[test]
fn backs_off_exponentially_up_to_cap() {
    let mut b = Backoff::new(Duration::from_millis(500), Duration::from_secs(60));
    assert_eq!(b.next_delay(1.0), Duration::from_millis(500));
    assert_eq!(b.next_delay(1.0), Duration::from_secs(1));
    assert_eq!(b.next_delay(0.5), Duration::from_secs(1)); // 2s * 0.5
    for _ in 0..20 { b.next_delay(1.0); }
    assert_eq!(b.next_delay(1.0), Duration::from_secs(60));
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core retry`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

`is_retryable` verdadeiro só para `Network`, `Timeout`, `Server`. `classify_status`: 401/403/410 → `AuthExpired`, 404 → `NotFound`, 408 → `Timeout`, 5xx → `Server`, resto → `Network`. `Backoff` mantém `attempt`, satura em `cap` com shift seguro.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core retry`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): error classification and exponential backoff"
```

---

### Task 5: Planejador de chunks

**Files:**
- Create: `crates/siphon-core/src/chunk.rs`
- Modify: `crates/siphon-core/src/lib.rs`

**Interfaces:**
- Produces: `ChunkRange { start: u64, end: u64 }` (`[start, end)`); `plan_initial(total_bytes: u64, connections: u16, min_chunk: u64) -> Vec<ChunkRange>`; `split_remaining(range: &ChunkRange, current_pos: u64, min_chunk: u64) -> Option<(ChunkRange, ChunkRange)>` → `(kept, stolen)`, `kept.start == range.start`, `stolen.end == range.end`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn initial_plan_covers_total_without_gaps() {
    let ranges = plan_initial(10_000, 4, 1024);
    assert_eq!(ranges.len(), 4);
    assert_eq!(ranges.first().unwrap().start, 0);
    assert_eq!(ranges.last().unwrap().end, 10_000);
    for pair in ranges.windows(2) { assert_eq!(pair[0].end, pair[1].start); }
}

#[test]
fn reduces_connections_when_total_is_small() {
    assert_eq!(plan_initial(1500, 8, 1024).len(), 1);
    assert_eq!(plan_initial(5000, 8, 1024).len(), 4);
}

#[test]
fn splits_only_when_remaining_fits_two_minimums() {
    let r = ChunkRange { start: 0, end: 4096 };
    assert_eq!(split_remaining(&r, 0, 1024), Some((ChunkRange { start: 0, end: 2048 }, ChunkRange { start: 2048, end: 4096 })));
    assert_eq!(split_remaining(&r, 3072, 1024), None);
}

#[test]
fn handles_sizes_above_4_gib() {
    let total = 12 * 1024 * 1024 * 1024u64;
    let ranges = plan_initial(total, 8, 1024 * 1024);
    assert_eq!(ranges.iter().map(|r| r.end - r.start).sum::<u64>(), total);
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core chunk`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

`effective_connections = min(connections, max(1, total / min_chunk))`; divide em partes iguais com a última absorvendo o resto (nunca cria chunk menor que `min_chunk` além do caso `total < min_chunk`). `split_remaining`: `remaining = end - pos`; se `remaining < 2·min_chunk` → `None`; senão `mid = pos + remaining / 2`; retorna `(ChunkRange { start, end: mid }, ChunkRange { start: mid, end })`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core chunk`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): chunk planner with minimum chunk size"
```

---

### Task 6: Scheduler de chunks com work-stealing

**Files:**
- Create: `crates/siphon-core/src/scheduler.rs`
- Modify: `crates/siphon-core/src/lib.rs`

**Interfaces:**
- Produces: `WorkerId(pub u16)`; `SchedulerConfig { min_chunk: u64, ewma_alpha: f64 }` (Default: `1 MiB`, `0.3`); `Assignment { index: u32, start: u64, end: Arc<AtomicU64>, position: Arc<AtomicU64> }`; `SchedulerAction { Assign(Assignment), Steal(Assignment), Idle }`; `ChunkScheduler::new(ranges: Vec<ChunkRange>, config)`; `next(worker, now: Instant) -> SchedulerAction`; `report(worker, position: u64, now: Instant)`; `finish(worker) -> Option<Chunk>`; `snapshot() -> Vec<Chunk>`; `is_done() -> bool`.
- Semântica de roubo: ao roubar, o `end` do chunk da vítima é reduzido no ponto médio (a vítima para ao alcançar esse `end` e descarta bytes além), e a metade `[mid, old_end)` vira um novo chunk para o worker ocioso.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn steals_half_of_the_slowest_remaining_chunk() {
    let t0 = Instant::now();
    let mut s = ChunkScheduler::new(vec![ChunkRange { start: 0, end: 8 << 20 }], SchedulerConfig::default());
    let SchedulerAction::Assign(a) = s.next(WorkerId(0), t0) else { panic!() };
    assert_eq!(a.end.load(Ordering::SeqCst), 8 << 20);
    assert!(matches!(s.next(WorkerId(1), t0), SchedulerAction::Idle));
    s.report(WorkerId(0), 1 << 20, t0 + Duration::from_secs(1));
    let SchedulerAction::Steal(stolen) = s.next(WorkerId(1), t0 + Duration::from_secs(1)) else { panic!() };
    assert_eq!(stolen.start, 4_718_592); // 1 MiB baixado + metade dos 7 MiB restantes
    assert_eq!(stolen.end.load(Ordering::SeqCst), 8 << 20);
    assert_eq!(a.end.load(Ordering::SeqCst), 4_718_592);
}

#[test]
fn refuses_to_steal_below_two_minimum_chunks() {
    let t0 = Instant::now();
    let mut s = ChunkScheduler::new(vec![ChunkRange { start: 0, end: 2_500_000 }], SchedulerConfig::default());
    let _ = s.next(WorkerId(0), t0);
    s.report(WorkerId(0), 1_000_000, t0 + Duration::from_secs(1));
    assert!(matches!(s.next(WorkerId(1), t0 + Duration::from_secs(1)), SchedulerAction::Idle));
}

#[test]
fn snapshot_reflects_completed_bytes_and_merges_nothing() {
    // dois chunks iniciais; conclui o primeiro; snapshot tem 2 entradas, downloaded soma o que foi baixado
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core scheduler`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

Fila de pendentes (`VecDeque<ChunkRange>` com índice novo por chunk), mapa `WorkerId → ActiveWorker { assignment, last_pos, last_at, speed_ewma }`, `next`: pendente primeiro; se não, escolhe a vítima ativa com menor velocidade EWMA e `remaining >= 2·min_chunk`, reduz `end.store(mid)`, cria `Assignment` nova; senão `Idle`. `report` atualiza EWMA (`alpha·instantânea + (1-alpha)·anterior`) e `position`. `finish` remove o worker, marca o chunk como concluído e retorna `Chunk { downloaded: end - start }`. `snapshot` clona os chunks ativos com `downloaded = min(position, end) - start` e os concluídos.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core scheduler`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): work-stealing chunk scheduler"
```

---

### Task 7: Limitador de velocidade (token bucket)

**Files:**
- Create: `crates/siphon-core/src/limiter.rs`
- Modify: `crates/siphon-core/src/lib.rs`, `crates/siphon-core/Cargo.toml` (tokio sync/time)

**Interfaces:**
- Produces: `SpeedLimiter::new(limit: Option<u64>)`; `acquire(&self, bytes: u64).await`; `set_limit(&self, limit: Option<u64>)`. Bucket com capacidade = limite (burst de 1 s), começa cheio; `None` não bloqueia.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[tokio::test(start_paused = true)]
async fn waits_proportionally_to_limit() {
    let limiter = SpeedLimiter::new(Some(1000));
    limiter.acquire(1000).await; // burst inicial: imediato
    let start = tokio::time::Instant::now();
    limiter.acquire(500).await;
    assert_eq!(start.elapsed(), Duration::from_millis(500));
}

#[tokio::test(start_paused = true)]
async fn removing_the_limit_releases_waiters() {
    let limiter = SpeedLimiter::new(Some(1000));
    limiter.acquire(1000).await;
    let l = limiter.clone();
    let waiter = tokio::spawn(async move { l.acquire(1000).await; });
    limiter.set_limit(None);
    waiter.await.unwrap(); // sem avançar o tempo
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core limiter`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

`Arc<Inner>` com `Mutex<Bucket { tokens: f64, limit: Option<u64>, last_refill: tokio::time::Instant }>` e `Notify`. `acquire`: loop refill por tempo decorrido, consome `min(tokens, bytes)`, dorme o que falta via `Notify::notified()`; `set_limit` atualiza e chama `notify_waiters`. Clone é barato (`Arc`).

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core limiter`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): token-bucket speed limiter"
```

---

### Task 8: Escritor de arquivo com pré-alocação e escrita por offset

**Files:**
- Create: `crates/siphon-core/src/writer.rs`
- Modify: `crates/siphon-core/src/lib.rs`

**Interfaces:**
- Produces: `FileWriter::create(path: &Path, total_size: Option<u64>) -> Result<Self, EngineError>` (usa `File::set_len`, nunca escreve zeros); `write_at(&self, offset: u64, data: &[u8]) -> Result<(), EngineError>` (Sync, uso concorrente); `finish(self) -> Result<(), EngineError>` (`sync_all`); `map_io_error(err: &std::io::Error) -> EngineError` (público para teste).

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn preallocates_with_set_len_without_zero_filling() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.bin");
    let writer = FileWriter::create(&path, Some(10 * 1024 * 1024 * 1024)).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 10 * 1024 * 1024 * 1024);
    writer.write_at(9 * 1024 * 1024 * 1024, b"tail").unwrap();
    writer.finish().unwrap();
}

#[test]
fn concurrent_writes_land_at_their_offsets() {
    // 4 threads escrevem padrões distintos em offsets distintos; reler cada região e comparar
}

#[test]
fn maps_disk_full_and_permission_errors() {
    assert_eq!(map_io_error(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)).kind, ErrorKind::Permission);
    #[cfg(unix)]
    assert_eq!(map_io_error(&std::io::Error::from_raw_os_error(28)).kind, ErrorKind::DiskFull); // ENOSPC
    #[cfg(windows)]
    assert_eq!(map_io_error(&std::io::Error::from_raw_os_error(112)).kind, ErrorKind::DiskFull); // ERROR_DISK_FULL
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core writer`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

`std::fs::File` compartilhado; `write_at` usa `FileExt::write_at` (`std::os::windows::fs::FileExt` no Windows, `std::os::unix::fs::FileExt` no Linux). `create` abre com `create(true).truncate(true).write(true).read(true)` e, se `Some(size)`, chama `set_len(size)`. `map_io_error`: `PermissionDenied` → `Permission`; `ENOSPC` (28) / `ERROR_DISK_FULL` (112) via `raw_os_error` → `DiskFull`; resto → `Network` com a mensagem original.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core writer`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): preallocated offset file writer"
```

---

### Task 9: Sondagem HTTP + servidor de teste

**Files:**
- Create: `crates/siphon-core/src/http/mod.rs`, `crates/siphon-core/src/http/probe.rs`, `crates/siphon-core/tests/support/mod.rs`, `crates/siphon-core/tests/probe.rs`
- Modify: `crates/siphon-core/src/lib.rs` (`pub mod http;`), `crates/siphon-core/Cargo.toml` (reqwest; dev: axum, tempfile)

**Interfaces:**
- Produces: `http::probe::probe(client: &reqwest::Client, url: &Url) -> Result<Probe, EngineError>`.
- Produces (test support): `TestServer::spawn() -> TestServer`; `TestServer { base: Url, requests: Arc<Mutex<Vec<LoggedRequest>>> }`; `LoggedRequest { method: String, path: String, range: Option<(u64, u64)> }`; `TestServer::url(&self, path: &str) -> Url`; `FILE: &[u8]` (2 MiB determinístico).
- Rotas iniciais do suporte: `/file.bin` (HEAD + Range), `/no-head` (HEAD 405, Range ok), `/no-range` (ignora Range, 200), `/redirect` (302 → `/file.bin`), `/disposition` (`filename*=UTF-8''...`).

- [ ] **Step 1: Escrever o teste que falha**

```rust
#[tokio::test]
async fn probes_size_ranges_and_final_url() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/file.bin")).await.unwrap();
    assert_eq!(probe.total_bytes, Some(FILE.len() as u64));
    assert!(probe.supports_ranges);
    assert_eq!(probe.final_url, server.url("/file.bin"));
}

#[tokio::test]
async fn falls_back_to_range_get_when_head_is_unsupported() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/no-head")).await.unwrap();
    assert_eq!(probe.total_bytes, Some(FILE.len() as u64));
}

#[tokio::test]
async fn follows_redirects() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/redirect")).await.unwrap();
    assert_eq!(probe.final_url, server.url("/file.bin"));
}

#[tokio::test]
async fn reads_disposition_filename() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/disposition")).await.unwrap();
    assert_eq!(probe.filename.as_deref(), Some("Relatório final.pdf"));
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core --test probe`
Expected: FAIL (módulos não existem).

- [ ] **Step 3: Implementar**

`probe`: `HEAD`; se falhar/sem `Content-Length`, `GET` com `Range: bytes=0-0` e lê `Content-Range` para o total. `supports_ranges = Accept-Ranges: bytes || status == 206`. `final_url = response.url().clone()`, `etag`/`last_modified` dos headers, `filename` via `derive_filename` (Task 3). Cliente com timeout de 10 s e redirect limit 10. O `TestServer` sobe axum em `127.0.0.1:0`, registra cada request e serve `FILE`, respeitando `Range` quando a rota suporta.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core --test probe`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): http probe with test server"
```

---

### Task 10: Trait `DownloadEngine` + motor HTTP de conexão única

**Files:**
- Create: `crates/siphon-core/src/engine.rs`, `crates/siphon-core/src/http/engine.rs`
- Modify: `crates/siphon-core/src/lib.rs`, `crates/siphon-core/src/http/mod.rs`, `crates/siphon-core/tests/support/mod.rs`, `crates/siphon-core/tests/http_engine.rs`

**Interfaces:**
- Produces (em `engine.rs`): `EngineCapabilities { ranges: bool, resume: bool, hash: bool, p2p: bool }`; `EngineEvent { Progress { downloaded_bytes: u64, active_connections: u16 }, State(DownloadState), Error(EngineError) }`; `ProgressListener = Arc<dyn Fn(EngineEvent) + Send + Sync>`; `DownloadControl { Pause, Cancel, UpdateUrl(Url) }`; `DownloadHandle { pause(), cancel(), update_url(url), wait(self) -> Result<DownloadOutcome, EngineError> }`; `DownloadOutcome { downloaded_bytes: u64, state: DownloadState, resume: Option<ResumeState>, stats: EngineStats }`; `#[async_trait] pub trait DownloadEngine: Send + Sync { fn capabilities(&self) -> EngineCapabilities; async fn probe(&self, url: &Url) -> Result<Probe, EngineError>; async fn start(&self, task: DownloadTask, listener: ProgressListener) -> Result<DownloadHandle, EngineError>; }`.
- Produces (em `http/engine.rs`): `HttpDownloadEngine::new(client: reqwest::Client)`.
- Rotas novas do suporte: `/slow` (envia em blocos de 64 KiB com atraso configurável por query).

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[tokio::test]
async fn downloads_a_file_without_range_support() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::new(reqwest::Client::new());
    let spec = DownloadSpec {
        id: Uuid::new_v4(), url: server.url("/no-range"),
        destination_dir: dir.path().to_path_buf(), filename: "file.bin".into(), connections: 4,
    };
    let events = Arc::new(Mutex::new(Vec::new()));
    let listener = { let events = events.clone(); Arc::new(move |e| events.lock().unwrap().push(e)) };
    let handle = engine.start(DownloadTask { spec, resume: None }, listener).await.unwrap();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(std::fs::read(dir.path().join("file.bin")).unwrap(), FILE);
    assert!(events.lock().unwrap().iter().any(|e| matches!(e, EngineEvent::Progress { .. })));
}

#[tokio::test]
async fn pause_stops_the_stream_and_returns_resume_state() {
    // /slow?delay_ms=20; pause após o primeiro Progress; outcome.state == Paused; outcome.resume.unwrap().chunks não vazio; downloaded_bytes < FILE.len(); prefixo escrito == FILE[..downloaded]
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core --test http_engine`
Expected: FAIL (trait/engine não existem).

- [ ] **Step 3: Implementar**

`HttpDownloadEngine::start`: `probe`; cria `FileWriter`; spawna uma task que faz `GET` (com `Range` se houver resume) e lê o stream em buffers de 64 KiB, escrevendo por offset e emitindo `Progress` (com throttle de ~100 ms) e `State`. Loop de controle via `tokio::sync::watch<DownloadControl>`; em `Pause`, para de ler, emite o snapshot (`ResumeState` com um chunk `[0, bytes)`), `State(Paused)` e retorna `DownloadOutcome`; em `Cancel`, idem com `Cancelled`. `active_connections` é 1 nesta tarefa. `handle.wait()` dá join no `JoinHandle`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core --test http_engine`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): download engine trait and single-connection http engine"
```

---

### Task 11: Motor multi-conexão com work-stealing

**Files:**
- Modify: `crates/siphon-core/src/http/engine.rs`, `crates/siphon-core/src/engine.rs` (variante `EngineEvent::Chunks(Vec<Chunk>)`), `crates/siphon-core/tests/support/mod.rs` (rota `/slow-range`), `crates/siphon-core/tests/http_engine.rs`

**Interfaces:**
- Consumes: `ChunkScheduler` (Task 6), `FileWriter` (Task 8), `plan_initial` (Task 5).
- Produces: `HttpDownloadEngine::with_config(connections: u16, min_chunk: u64)` (além de `new`); `EngineEvent::Chunks(Vec<Chunk>)` emitido no máximo 1×/s e ao pausar; `stats.steals` incrementado a cada roubo.

- [ ] **Step 1: Escrever o teste que falha**

```rust
#[tokio::test]
async fn steals_from_a_slow_connection() {
    let server = TestServer::spawn().await; // /slow-range?slow_ms=50 atrasa cada bloco do range que começa em 0
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::with_config(2, 256 * 1024);
    let spec = /* url /slow-range, filename file.bin, connections 2 */;
    let handle = engine.start(DownloadTask { spec, resume: None }, Arc::new(|_| {})).await.unwrap();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(std::fs::read(dir.path().join("file.bin")).unwrap(), FILE);
    assert!(outcome.stats.steals >= 1, "nenhum roubo de chunk aconteceu");
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core --test http_engine steals_from_a_slow_connection`
Expected: FAIL (`with_config` não existe / sem roubo).

- [ ] **Step 3: Implementar**

`start` cria o scheduler com `plan_initial`; spawna `connections` workers; cada worker: `next(worker, now)` → `Assign`/`Steal` → faz `GET Range` do range, lê até `end.load()` (para ao alcançar), `report` a cada bloco, `finish` ao terminar; `Idle` com `is_done()` encerra, senão aguarda `Notify`. O scheduler em `Mutex`; snapshot periódico (1×/s) emitido como `Chunks`. Bytes lidos além de `end` são descartados. `stats.steals` deriva dos `Steal` recebidos.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core --test http_engine`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): multi-connection engine with work stealing"
```

---

### Task 12: Retomada com `If-Range`, retries e quedas de conexão

**Files:**
- Modify: `crates/siphon-core/src/http/engine.rs`, `crates/siphon-core/tests/support/mod.rs` (rotas `/changed`, `/flaky`), `crates/siphon-core/tests/http_engine.rs`

**Interfaces:**
- Consumes: `ResumeState` (Task 2), `Backoff` (Task 4), `EngineStats.retries` (Task 2).
- Produces: comportamento de `start` com `task.resume = Some(..)`: valida tamanho/ETag/Last-Modified com `If-Range`; se o servidor responder `200` ou o tamanho divergir → `Err(EngineError { kind: ResourceChanged, .. })`. Erros transientes durante um chunk são re-tentados com backoff, incrementando `stats.retries`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[tokio::test]
async fn resumes_from_saved_chunks() {
    // /slow: start, pause após progresso, guardar outcome.resume;
    // novo start com resume; aguardar; arquivo final == FILE
}

#[tokio::test]
async fn rejects_resume_when_resource_changed() {
    // /changed: primeira sessão pausa; servidor passa a responder 200 com outro conteúdo/tamanho;
    // segundo start com resume → Err com kind ResourceChanged; arquivo original não é truncado
}

#[tokio::test]
async fn retries_transient_connection_drops() {
    // /flaky derruba a conexão duas vezes; outcome Completed e stats.retries >= 2
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core --test http_engine resume`
Expected: FAIL.

- [ ] **Step 3: Implementar**

Antes de baixar, com resume: `GET` com `Range` a partir do primeiro byte faltante e `If-Range: <etag ou last-modified>`; resposta `200` (ou tamanho diferente do salvo) → `ResourceChanged`; `206` → carregar chunks salvos no scheduler. Em erro transiente de leitura, `Backoff::next_delay(rand)` e reabre o range do chunk a partir da posição atual; após `max_retries` (10) → `Failed`. `rand` via `fastrand` (adicionar dependência) para o jitter.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core --test http_engine`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): resume with if-range validation and retries"
```

---

### Task 13: Troca de URL expirada sem perder chunks

**Files:**
- Modify: `crates/siphon-core/src/http/engine.rs`, `crates/siphon-core/tests/support/mod.rs` (rota `/token`), `crates/siphon-core/tests/http_engine.rs`

**Interfaces:**
- Consumes: `DownloadControl::UpdateUrl` (Task 10), `ErrorKind::AuthExpired` (Task 4).
- Produces: em `401/403/410`, emite `State(AwaitingUrl)` e mantém a task viva aguardando `UpdateUrl(Url)` ou `Cancel`; ao receber nova URL, re-sonda (tamanho precisa bater) e retoma do bitmap atual.

- [ ] **Step 1: Escrever o teste que falha**

```rust
#[tokio::test]
async fn updates_expired_url_without_restarting() {
    let server = TestServer::spawn().await; // /token: só aceita a query token=novo
    // início com token=velho → AwaitingUrl; handle.update_url(server.url("/token?token=novo"));
    // outcome Completed; arquivo == FILE; e o log do servidor tem request com range.start > 0 na URL nova
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core --test http_engine updates_expired_url`
Expected: FAIL.

- [ ] **Step 3: Implementar**

No loop de leitura, se o status for `AuthExpired`: pausa os workers, emite `State(AwaitingUrl)`, faz `select!` entre `control.changed()` (`UpdateUrl` → valida via probe e prossegue; `Cancel` → termina) e mantém o bitmap. Em `update_url` com tamanho divergente → `ResourceChanged`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core --test http_engine`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): refresh expired source url keeping chunks"
```

---

### Task 14: Verificação de hash (SHA-256 / MD5)

**Files:**
- Create: `crates/siphon-core/src/hash.rs`
- Modify: `crates/siphon-core/src/lib.rs`, `crates/siphon-core/Cargo.toml` (sha2, md-5)

**Interfaces:**
- Produces: `HashAlgorithm { Sha256, Md5 }` (serde camelCase); `hash_file(path: &Path, algo: HashAlgorithm) -> Result<String, EngineError>` (hex minúsculo, leitura em blocos de 1 MiB).

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn hashes_known_vectors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("abc.txt");
    std::fs::write(&path, b"abc").unwrap();
    assert_eq!(hash_file(&path, HashAlgorithm::Sha256).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(hash_file(&path, HashAlgorithm::Md5).unwrap(),
        "900150983cd24fb0d6963f7d28e17f72");
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-core hash`
Expected: FAIL (módulo não existe).

- [ ] **Step 3: Implementar**

`hash_file` abre o arquivo, lê em buffer de 1 MiB usando `sha2::Sha256` ou `md5::Md5` (trait `Digest`), retorna `format!("{:x}", hasher.finalize())`; erro de IO → `map_io_error` (Task 8). Exposta também `verify_hash(computed: &str, expected: &str) -> bool` case-insensitive.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-core hash`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-core
git commit -m "feat(core): sha256 and md5 file verification"
```

---

### Task 15: Persistência SQLite

**Files:**
- Create: `crates/siphon-store/src/db.rs`, `migrations.rs`, `models.rs`, `downloads.rs`, `chunks.rs`, `settings.rs`
- Modify: `crates/siphon-store/src/lib.rs`, `crates/siphon-store/Cargo.toml` (rusqlite bundled, siphon-core, thiserror, serde)

**Interfaces:**
- Consumes: `DownloadId`, `DownloadState`, `EngineError`, `Chunk` (siphon-core).
- Produces: `Database::open(path: &Path) -> Result<Self, StoreError>`; `Database::open_in_memory()`; `migrate()`; `insert_download(&DownloadRecord)`, `get_download(id) -> Option<DownloadRecord>`, `list_downloads() -> Vec<DownloadRecord>`, `update_download_state(id, state, error: Option<&EngineError>)`, `update_download_progress(id, downloaded: u64, updated_at: i64)`, `set_download_metadata(id, etag, last_modified, size_bytes, supports_ranges)`, `set_hash_result(id, computed: Option<&str>, status: &str)`, `delete_download(id)`, `replace_chunks(id, &[ChunkRecord])`, `list_chunks(id) -> Vec<ChunkRecord>`, `get_settings() -> Settings`, `save_settings(&Settings)`.
- `DownloadRecord` espelha a tabela da spec §9; `ChunkRecord { index: u32, start: u64, end: u64, downloaded: u64, status: ChunkStatus }` com `ChunkStatus { Pending, Active, Done }`; `Settings { download_dir: PathBuf, max_active_downloads: u8, connections_per_download: u16, global_speed_limit: Option<u64>, clipboard_monitoring: bool, verify_hash_by_default: bool, open_folder_on_complete: bool }` (Default: 3, 8, `None`, `true`, `false`, `true`).

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn migrates_idempotently_and_sets_user_version() {
    let db = Database::open_in_memory().unwrap();
    db.migrate().unwrap();
    db.migrate().unwrap();
    assert_eq!(db.schema_version().unwrap(), 1);
}

#[test]
fn download_roundtrip_and_chunk_cascade() {
    // insere DownloadRecord, atualiza estado/progresso, lista;
    // replace_chunks com 3 chunks, list_chunks == 3; delete_download → list_chunks vazio
}

#[test]
fn settings_have_defaults_and_persist() {
    let db = Database::open_in_memory().unwrap();
    db.migrate().unwrap();
    let mut s = db.get_settings().unwrap();
    assert_eq!(s.max_active_downloads, 3);
    s.global_speed_limit = Some(1_000_000);
    db.save_settings(&s).unwrap();
    assert_eq!(db.get_settings().unwrap().global_speed_limit, Some(1_000_000));
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-store`
Expected: FAIL (não compila).

- [ ] **Step 3: Implementar**

`Database { conn: Mutex<Connection> }`; `open` cria diretório pai, abre e aplica `PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;`. Migração v1 com as três tabelas e índices da spec §9, versionada por `PRAGMA user_version`. `Settings` guarda cada campo como linha chave/valor JSON em `settings`. Conversões `DownloadState` ↔ TEXT via `as_str`/`FromStr` (Task 2).

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-store`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-store
git commit -m "feat(store): sqlite persistence for downloads, chunks and settings"
```

---

### Task 16: Agregador de telemetria

**Files:**
- Create: `crates/siphon-queue/src/telemetry.rs`
- Modify: `crates/siphon-queue/src/lib.rs`, `crates/siphon-queue/Cargo.toml` (siphon-core, serde)

**Interfaces:**
- Produces: `DownloadTelemetry { id, state, downloaded_bytes, total_bytes: Option<u64>, speed_bps, eta_seconds: Option<u64>, active_connections }`; `TelemetryTotals { down_bps, up_bps, active_connections }`; `TelemetryBatch { downloads: Vec<DownloadTelemetry>, totals: TelemetryTotals }` (todos `Serialize`, `rename_all = "camelCase"`); `TelemetryAggregator::new()`, `update(id, state, downloaded, total, connections, now: Instant)`, `remove(id)`, `snapshot(now: Instant) -> TelemetryBatch`.
- Regra: velocidade = EWMA (alpha 0.3) de `Δbytes/Δt`; `eta = remaining / speed` arredondado para cima; totais somam só downloads em `Downloading`; `up_bps` é 0 na v0.1.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn computes_speed_eta_and_totals() {
    let t0 = Instant::now();
    let mut agg = TelemetryAggregator::new();
    let id = Uuid::new_v4();
    agg.update(id, DownloadState::Downloading, 0, Some(1000), 2, t0);
    agg.update(id, DownloadState::Downloading, 500, Some(1000), 2, t0 + Duration::from_secs(1));
    let batch = agg.snapshot(t0 + Duration::from_secs(1));
    assert_eq!(batch.downloads[0].speed_bps, 500);
    assert_eq!(batch.downloads[0].eta_seconds, Some(1));
    assert_eq!(batch.totals.down_bps, 500);
    assert_eq!(batch.totals.active_connections, 2);
}

#[test]
fn excludes_non_downloading_states_from_totals() {
    let t0 = Instant::now();
    let mut agg = TelemetryAggregator::new();
    let id = Uuid::new_v4();
    agg.update(id, DownloadState::Paused, 100, Some(1000), 0, t0);
    agg.update(id, DownloadState::Paused, 100, Some(1000), 0, t0 + Duration::from_secs(1));
    let batch = agg.snapshot(t0 + Duration::from_secs(1));
    assert_eq!(batch.totals.down_bps, 0);
    assert_eq!(batch.downloads[0].eta_seconds, None);
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-queue telemetry`
Expected: FAIL (não compila).

- [ ] **Step 3: Implementar**

`HashMap<DownloadId, Sample>` com `last_bytes`, `last_at`, `ewma`, `state`, `total`, `connections`; `snapshot` calcula a velocidade instantânea desde a última amostra e atualiza o EWMA, sem remover entradas; `remove` limpa ao remover download.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-queue telemetry`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-queue
git commit -m "feat(queue): telemetry aggregator"
```

---

### Task 17: Gerenciador de fila

**Files:**
- Create: `crates/siphon-queue/src/manager.rs`, `crates/siphon-queue/tests/support/mod.rs` (FakeEngine), `crates/siphon-queue/tests/queue.rs`
- Modify: `crates/siphon-queue/src/lib.rs`, `crates/siphon-queue/Cargo.toml` (tokio, siphon-store, thiserror, uuid, url)

**Interfaces:**
- Consumes: `DownloadEngine`/`DownloadOutcome` (Tasks 10–13), `Database`/`Settings` (Task 15), `TelemetryAggregator` (Task 16), `hash_file` (Task 14).
- Produces: `QueueConfig { max_active_downloads: u8, connections_per_download: u16, min_chunk_bytes: u64, max_retries: u32, verify_hash_by_default: bool }`; `AddOptions { destination_dir: PathBuf, expected_hash: Option<String>, hash_algo: Option<HashAlgorithm> }`; `QueueError`; `QueueEvent { StateChanged { id: DownloadId, state: DownloadState, error: Option<EngineError> } }`; `QueueManager::new(engine: Arc<dyn DownloadEngine>, db: Arc<Database>, config)`; `start(self: &Arc<Self>)`; `add(url: Url, options: AddOptions) -> Result<DownloadId, QueueError>`; `pause/resume/cancel/retry/update_url/remove(id, delete_file)`; `pause_all/resume_all`; `recover()`; `subscribe_telemetry() -> broadcast::Receiver<TelemetryBatch>`; `subscribe_events() -> broadcast::Receiver<QueueEvent>`; `list()`, `chunks(id)`, `settings()`, `save_settings(patch)`.
- Comportamento: no máximo `max_active_downloads` ativos; hash opcional ao concluir (estado `Verifying`, compara com `expected_hash` quando informado e grava `hash_status`); falha fatal persiste estado e mensagem; ticker de 200 ms publica `TelemetryBatch`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[tokio::test(start_paused = true)]
async fn never_exceeds_max_active_downloads() {
    // FakeEngine dorme 100ms por download e registra concorrência máxima;
    // 5 downloads adicionados, advance(5s) + yield; max_concurrent == 3; todos Completed no DB
}

#[tokio::test(start_paused = true)]
async fn persists_chunk_snapshot_on_pause() {
    // FakeEngine emite EngineEvent::Chunks; pause(id); DB tem chunks > 0 e estado Paused
}

#[tokio::test(start_paused = true)]
async fn persists_fatal_engine_error_as_failed() {
    // FakeEngine retorna Err(EngineError { kind: DiskFull, .. }); DB estado Failed com mensagem
}

#[tokio::test(start_paused = true)]
async fn verifies_hash_on_completion_when_enabled() {
    // FakeEngine escreve b"abc" no destino; settings.verify_hash_by_default = true;
    // ao concluir, hash_status == "verified" e computed_hash == sha256 de "abc"
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-queue --test queue`
Expected: FAIL (não compila).

- [ ] **Step 3: Implementar**

`QueueManager` com `Semaphore` (ativo), `Mutex<HashMap<DownloadId, Running>>`, `Notify` de despacho e `broadcast` de telemetria/eventos. `add`: probe → `derive_filename` → `insert_download(Queued)` → notifica. Dispatcher: pega o `Queued` mais antigo, adquire permit, `start` no engine, drena eventos para o agregador e para o DB (chunks throttle já vem do engine), no fim atualiza estado/outcome e libera. `pause`: `handle.pause()` e aguarda outcome `Paused`, persiste `ResumeState`. `recover`: estados não-terminais viram `Queued` no startup. Hash: ao completar, se habilitado e ainda não verificado, `spawn_blocking(hash_file)` e grava. Ticker 200 ms: `aggregator.snapshot(now)` → broadcast.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-queue`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/siphon-queue
git commit -m "feat(queue): queue lifecycle with persistence and telemetry"
```

---

### Task 18: Shell Tauri — comandos, eventos e capabilities

**Files:**
- Create: `src-tauri/src/state.rs`, `dto.rs`, `commands.rs`, `events.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (siphon-queue, siphon-store, siphon-core, serde, serde_json, tokio, tauri plugins opener/dialog), `src-tauri/capabilities/default.json`

**Interfaces:**
- Consumes: `QueueManager` (Task 17), `Database`/`Settings` (Task 15).
- Produces (DTOs `Serialize`/`Deserialize`, `rename_all = "camelCase"`): `DownloadView { id: String, filename, url, host, category, state: DownloadState, total_bytes: Option<u64>, downloaded_bytes, speed_bps, eta_seconds: Option<u64>, active_connections, hash_status, created_at }`, `ChunkView { index, start, end, downloaded, status }`, `SettingsPatch { download_dir: Option<String>, max_active_downloads: Option<u8>, connections_per_download: Option<u16>, global_speed_limit: Option<Option<u64>>, clipboard_monitoring: Option<bool>, verify_hash_by_default: Option<bool>, open_folder_on_complete: Option<bool> }`, `AddOptions { destination_dir: Option<String>, expected_hash: Option<String>, hash_algo: Option<HashAlgorithm> }`.
- Comandos: `download_add(url, options: Option<AddOptions>)`, `download_pause(id)`, `download_resume(id)`, `download_cancel(id)`, `download_retry(id)`, `download_update_url(id, url)`, `download_remove(id, delete_file)`, `download_open_file(id)`, `download_reveal(id)`, `downloads_list()`, `download_chunks(id)`, `download_pause_all()`, `download_resume_all()`, `settings_get()`, `settings_set(patch)`.
- Eventos emitidos: `telemetry:batch`, `download:state` (payload `{ id, state, error }`), `clipboard:url` (Task 19).
- Capabilities mínimas: `core:default`, `core:window:allow-hide`, `core:window:allow-minimize`, `core:window:allow-toggle-maximize`, `core:window:allow-start-dragging`, `core:window:allow-start-resize-dragging`, `opener:default`, `dialog:default`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn serializes_download_view_in_camel_case() {
    let view = DownloadView::fixture();
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["totalBytes"], 1024);
    assert_eq!(json["downloadedBytes"], 512);
    assert_eq!(json["state"], "downloading");
    assert!(json.get("total_bytes").is_none());
}

#[test]
fn serializes_add_options_in_camel_case() {
    let opts = AddOptions {
        destination_dir: Some("C:/dl".into()),
        expected_hash: Some("abc".into()),
        hash_algo: Some(HashAlgorithm::Sha256),
    };
    let json = serde_json::to_value(&opts).unwrap();
    assert_eq!(json["destinationDir"], "C:/dl");
    assert_eq!(json["expectedHash"], "abc");
    assert_eq!(json["hashAlgo"], "sha256");
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-app dto`
Expected: FAIL (não compila).

- [ ] **Step 3: Implementar**

`AppState { queue: Arc<QueueManager>, db: Arc<Database> }`. `setup`: abre DB em `app.path().app_data_dir()`, migra, cria `HttpDownloadEngine`, `QueueManager` com settings do DB, `start()`, `recover()`, spawna forwarding dos `broadcast` para `app.emit("telemetry:batch", ..)` e `app.emit("download:state", ..)`. Cada comando converte `String → Uuid`, chama a fila e mapeia erro para `String`. `download_open_file`/`reveal` usam `tauri-plugin-opener`. Registrar todos no `invoke_handler`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-app` → PASS
Run: `npm run tauri dev` → janela abre; adicionar `https://example.com/` cria uma linha (verificação manual).

- [ ] **Step 5: Commit**

```powershell
git add src-tauri
git commit -m "feat(app): tauri commands, events and capabilities"
```

---

### Task 19: Bandeja do sistema e monitor de clipboard

**Files:**
- Create: `src-tauri/src/tray.rs`, `src-tauri/src/clipboard.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (arboard), `src-tauri/capabilities/default.json` (se necessário)

**Interfaces:**
- Produces: `extract_first_http_url(text: &str) -> Option<Url>`; `ClipboardWatcher { last_seen: Option<String> }` com `poll(&mut self, text: &str) -> Option<Url>`; `spawn_clipboard_watcher(app: AppHandle)` (thread a cada 500 ms usando `arboard`, emite `clipboard:url`); `build_tray(app: &AppHandle) -> tauri::Result<TrayIcon>` com menu Mostrar / Pausar todos / Retomar todos / Sair; handler de `CloseRequested` que chama `api.prevent_close()` + `window.hide()`.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test]
fn extracts_first_url_stripping_trailing_punctuation() {
    assert_eq!(extract_first_http_url("Veja https://example.com/file.zip.").unwrap().as_str(),
        "https://example.com/file.zip");
    assert_eq!(extract_first_http_url("https://a.com/x https://b.com/y").unwrap().as_str(),
        "https://a.com/x");
    assert!(extract_first_http_url("sem link aqui").is_none());
}

#[test]
fn deduplicates_same_url() {
    let mut w = ClipboardWatcher::default();
    assert!(w.poll("https://example.com/a.zip").is_some());
    assert!(w.poll("https://example.com/a.zip").is_none());
    assert!(w.poll("https://example.com/b.zip").is_some());
}
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `cargo test -p siphon-app clipboard`
Expected: FAIL (não compila).

- [ ] **Step 3: Implementar**

Extração com regex simples (`https?://\S+`), aparando `.,;:!?)]}"'` do final e validando com `Url::parse` (só http/https). `ClipboardWatcher` guarda o último texto. `spawn_clipboard_watcher`: loop com `arboard::Clipboard::get_text`, compara e emite evento no app. `tray.rs`: `TrayIconBuilder` com `Menu` e itens por id; handlers chamam a fila (`pause_all`, `resume_all`), mostram a janela ou `app.exit(0)`. No `setup`, registrar `on_window_event` para esconder ao fechar.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `cargo test -p siphon-app` → PASS
Run: `npm run tauri dev` → fechar no X esconde; copiar URL gera toast/evento; sair pela bandeja encerra (manual).

- [ ] **Step 5: Commit**

```powershell
git add src-tauri
git commit -m "feat(app): system tray and clipboard watcher"
```

---

### Task 20: Fundação do frontend (tokens, shell, stores, IPC)

**Files:**
- Create: `src/styles/tokens.css`, `src/styles/global.css`, `src/types.ts`, `src/lib/ipc.ts`, `src/stores/downloads.ts`, `src/stores/settings.ts`, `src/stores/toasts.ts`, `src/components/layout/TitleBar.tsx`, `Toolbar.tsx`, `Sidebar.tsx`, `StatusBar.tsx`, `src/components/ui/Button.tsx`, `src/test/ipc-mock.ts`
- Modify: `src/App.tsx`, `src/App.test.tsx`, `src/test/setup.ts`, `package.json` (deps já instaladas na Task 1)

**Interfaces:**
- Produces (`src/types.ts`): `DownloadView`, `ChunkView`, `TelemetryBatch`, `DownloadTelemetry`, `TelemetryTotals`, `Settings`, `SettingsPatch`, `AddOptions`, `DownloadState` (union camelCase igual ao serde do backend).
- Produces (`src/lib/ipc.ts`): objeto `ipc` com `listDownloads()`, `addDownload(url, options?: AddOptions)`, `pause(id)`, `resume(id)`, `cancel(id)`, `retry(id)`, `updateUrl(id, url)`, `remove(id, deleteFile)`, `openFile(id)`, `reveal(id)`, `chunks(id)`, `pauseAll()`, `resumeAll()`, `getSettings()`, `saveSettings(patch)`, `onTelemetry(cb)`, `onStateChange(cb)`, `onClipboardUrl(cb)`.
- Produces (`src/stores/downloads.ts`): `useDownloadsStore` com `items: Record<string, DownloadView>`, `order: string[]`, `statusFilter`, `categoryFilter`, `search`, `selectedId`, `applyTelemetry(batch)`, `applyStateChange(ev)`, `setStatusFilter`, `setCategoryFilter`, `setSearch`, `select`.
- Produces (tokens): todas as cores/tipografia/espaçamento/raios do `DESIGN.md` como custom properties (`--color-primary`, `--color-canvas`, `--font-body`, `--space-lg`, `--radius-md`, ...), Inter via `@fontsource-variable/inter` e `font-feature-settings: "tnum" 1, "cv05" 1` na classe `.telemetry`.

- [ ] **Step 1: Escrever os testes que falham**

```tsx
it("renders the four shell regions", () => {
  render(<App />);
  for (const id of ["title-bar", "toolbar", "sidebar", "queue-canvas", "status-bar"]) {
    expect(screen.getByTestId(id)).toBeInTheDocument();
  }
});

it("merges telemetry into the downloads store", () => {
  const batch: TelemetryBatch = { downloads: [{ id: "d1", state: "downloading", downloadedBytes: 500, totalBytes: 1000, speedBps: 250, etaSeconds: 2, activeConnections: 2 }], totals: { downBps: 250, upBps: 0, activeConnections: 2 } };
  useDownloadsStore.getState().applyTelemetry(batch);
  expect(useDownloadsStore.getState().items["d1"].downloadedBytes).toBe(500);
});
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `npm test -- src/App.test.tsx`
Expected: FAIL (regiões e store não existem).

- [ ] **Step 3: Implementar**

`tokens.css` traduzindo o frontmatter do `DESIGN.md`; `global.css` com reset, fundo `canvas`, `Inter` e tipografia do design. Shell em grid: title bar 38 px (com `data-tauri-drag-region`, botões minimize/maximize/close usando `getCurrentWindow()`), toolbar 48 px, corpo com sidebar 220 px + canvas, status bar 28 px. `TitleBar` com zonas de resize invisíveis chamando `startResizeDragging` nas 8 bordas. Stores zustand com `create`. IPC tipado com `invoke`/`listen` de `@tauri-apps/api/core` e `@tauri-apps/api/event`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `npm test -- src/App.test.tsx` → PASS
Run: `npm run typecheck` → PASS

- [ ] **Step 5: Commit**

```powershell
git add src
git commit -m "feat(ui): design tokens, app shell and state stores"
```

---

### Task 21: Fila de downloads virtualizada

**Files:**
- Create: `src/lib/format.ts`, `src/components/queue/DownloadList.tsx`, `DownloadRow.tsx`, `DownloadActions.tsx`, `EmptyState.tsx`
- Modify: `src/App.tsx`, `src/test/setup.ts` (ResizeObserver e `offsetHeight` mock), `src/stores/downloads.ts` (seletor `visibleDownloads`)

**Interfaces:**
- Consumes: `DownloadView`, `useDownloadsStore`, `ipc` (Task 20).
- Produces: `formatBytes(n: number): string` (1024, 1 decimal), `formatSpeed(bps: number): string` (`"1.5 MB/s"`), `formatEta(seconds: number): string` (`"45s"`, `"2m 05s"`, `"1h 02m"`); `visibleDownloads(state) -> DownloadView[]` aplicando status, categoria e busca, ordenados por `createdAt` desc; `selectNext()`/`selectPrevious()` no store para navegação por teclado.

- [ ] **Step 1: Escrever os testes que falham**

```tsx
it("formats bytes, speed and eta", () => {
  expect(formatBytes(1536)).toBe("1.5 KB");
  expect(formatSpeed(1_500_000)).toBe("1.5 MB/s");
  expect(formatEta(125)).toBe("2m 05s");
});

it("renders only the virtualized window for 100 downloads", () => {
  seedDownloads(100);
  render(<DownloadList />);
  const rows = screen.getAllByTestId("download-row");
  expect(rows.length).toBeGreaterThan(0);
  expect(rows.length).toBeLessThan(100);
});

it("filters by status and search", () => {
  // 3 itens (2 downloading, 1 paused); setStatusFilter("downloading") → 2; setSearch("foo") → 1
});

it("navigates selection with next and previous", () => {
  seedDownloads(3);
  useDownloadsStore.getState().selectNext();
  expect(useDownloadsStore.getState().selectedId).toBe(useDownloadsStore.getState().order[0]);
  useDownloadsStore.getState().selectNext();
  expect(useDownloadsStore.getState().selectedId).toBe(useDownloadsStore.getState().order[1]);
  useDownloadsStore.getState().selectPrevious();
  expect(useDownloadsStore.getState().selectedId).toBe(useDownloadsStore.getState().order[0]);
});
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `npm test -- src/components/queue`
Expected: FAIL.

- [ ] **Step 3: Implementar**

`DownloadList` usa `useVirtualizer` (altura estimada 72 px, overscan 8) sobre um container com altura fixa; `DownloadRow` mostra nome, host, badge de protocolo, tamanho, barra de progresso, velocidade, ETA e ações (pausar/retomar, cancelar, abrir pasta na conclusão). Linhas em `awaitingUrl` exibem badge âmbar e o botão "Atualizar URL" (o modal é ligado na Task 23). Ações chamam `ipc` e otimisticamente atualizam o store; erros viram toast (Task 23). `EmptyState` quando a lista filtrada é vazia.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `npm test -- src/components/queue`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add src
git commit -m "feat(ui): virtualized download queue"
```

---

### Task 22: Inspector drawer e mapa de chunks

**Files:**
- Create: `src/components/inspector/InspectorDrawer.tsx`, `src/components/queue/ChunkMap.tsx`
- Modify: `src/App.tsx`, `src/stores/downloads.ts` (chunks do selecionado)

**Interfaces:**
- Consumes: `ipc.chunks(id)`, `ChunkView`, `DownloadView`.
- Produces: `ChunkMap({ chunks }: { chunks: ChunkView[] })` renderiza uma barra com segmentos proporcionais (`(end-start)/total`) e classes `segment-done` / `segment-active` / `segment-pending`; `InspectorDrawer` aberto quando `selectedId != null`, carrega chunks via IPC e exibe URL, destino, tamanho, conexões, velocidade, ETA, hash e ações (abrir arquivo, revelar, copiar link, remover).

- [ ] **Step 1: Escrever os testes que falham**

```tsx
it("draws proportional chunk segments with status classes", () => {
  render(<ChunkMap chunks={[
    { index: 0, start: 0, end: 25, downloaded: 25, status: "done" },
    { index: 1, start: 25, end: 100, downloaded: 10, status: "active" },
  ]} />);
  const segments = screen.getAllByTestId("chunk-segment");
  expect(segments).toHaveLength(2);
  expect(segments[0]).toHaveStyle({ width: "25%" });
  expect(segments[0]).toHaveClass("segment-done");
  expect(segments[1]).toHaveClass("segment-active");
});

it("loads chunks when a download is selected", async () => {
  // select("d1"); expect(ipc.chunks).toHaveBeenCalledWith("d1"); drawer mostra filename
});
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `npm test -- src/components/inspector`
Expected: FAIL.

- [ ] **Step 3: Implementar**

`InspectorDrawer` em coluna de 320 px à direita do canvas, fundo `canvas-soft`, borda hairline; `useEffect` busca chunks quando `selectedId` muda e guarda em `chunksById` no store. `ChunkMap` calcula o total como `max(end)` e largura percentual por segmento; tooltip com `downloaded/end-start`.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `npm test -- src/components/inspector`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add src
git commit -m "feat(ui): inspector drawer and chunk map"
```

---

### Task 23: Toolbar, modais (Add URL / Settings) e toasts

**Files:**
- Create: `src/components/modals/AddUrlModal.tsx`, `UpdateUrlModal.tsx`, `SettingsModal.tsx`, `ConfirmDialog.tsx`, `src/components/ui/Toast.tsx`, `Modal.tsx`, `src/hooks/useKeyboardShortcuts.ts`
- Modify: `src/components/layout/Toolbar.tsx`, `src/components/queue/DownloadActions.tsx`, `src/App.tsx`, `src/stores/toasts.ts`, `src/stores/settings.ts`, `src/types.ts`

**Interfaces:**
- Consumes: `ipc.addDownload`, `ipc.updateUrl`, `ipc.pauseAll`, `ipc.resumeAll`, `ipc.getSettings`, `ipc.saveSettings`.
- Produces: `useToastsStore { toasts: Toast[], push(toast), dismiss(id) }`; `Toast { id: string, kind: "info" | "success" | "error", title: string, message?: string, action?: { label: string, run: () => void } }`; `AddUrlModal` valida `http(s)`, aceita campos opcionais de destino (`@tauri-apps/plugin-dialog`) e hash esperado + algoritmo, e chama `ipc.addDownload(url, options?)`; `UpdateUrlModal({ downloadId, onClose })` chama `ipc.updateUrl(id, url)`; `SettingsModal` edita `Settings` e salva via `saveSettings`; `useKeyboardShortcuts()` registra o handler global.
- Atalhos (ignorados quando o foco está em input/textarea/select/contenteditable): `Ctrl+V` abre Add URL; `Space` pausa/retoma o selecionado; `Delete` abre confirmação de remoção (com opção de apagar o arquivo); `↑`/`↓` chamam `selectNext`/`selectPrevious`.

- [ ] **Step 1: Escrever os testes que falham**

```tsx
it("rejects invalid urls and adds valid ones", async () => {
  render(<AddUrlModal open onClose={() => {}} />);
  await userEvent.type(screen.getByLabelText("URL"), "ftp://example.com/x");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(screen.getByText("Use uma URL http ou https")).toBeInTheDocument();
  expect(ipc.addDownload).not.toHaveBeenCalled();
  await userEvent.clear(screen.getByLabelText("URL"));
  await userEvent.type(screen.getByLabelText("URL"), "https://example.com/x.zip");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(ipc.addDownload).toHaveBeenCalledWith("https://example.com/x.zip");
});

it("shows a toast with an action", async () => {
  // push toast com action; clique executa action e remove o toast
});

it("adds a download with optional destination and expected hash", async () => {
  render(<AddUrlModal open onClose={() => {}} />);
  await userEvent.type(screen.getByLabelText("URL"), "https://example.com/x.zip");
  await userEvent.click(screen.getByText("Opções"));
  await userEvent.type(screen.getByLabelText("Pasta de destino"), "C:/dl");
  await userEvent.type(screen.getByLabelText("Hash esperado"), "abc");
  await userEvent.selectOptions(screen.getByLabelText("Algoritmo"), "md5");
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(ipc.addDownload).toHaveBeenCalledWith("https://example.com/x.zip", {
    destinationDir: "C:/dl", expectedHash: "abc", hashAlgo: "md5",
  });
});

it("updates the source url of an expired download", async () => {
  render(<UpdateUrlModal downloadId="d1" onClose={() => {}} />);
  await userEvent.type(screen.getByLabelText("Nova URL"), "https://example.com/fresh?sig=1");
  await userEvent.click(screen.getByRole("button", { name: "Atualizar" }));
  expect(ipc.updateUrl).toHaveBeenCalledWith("d1", "https://example.com/fresh?sig=1");
});

it("handles queue shortcuts outside inputs", () => {
  const mocks = mockIpc();
  seedDownloads(3); // d1, d2, d3; seleciona d1
  render(<App />);
  fireEvent.keyDown(window, { key: " " });
  expect(mocks.pause).toHaveBeenCalledWith("d1");
  fireEvent.keyDown(window, { key: "ArrowDown" });
  expect(useDownloadsStore.getState().selectedId).toBe("d2");
  fireEvent.keyDown(window, { key: "Delete" });
  expect(screen.getByText("Remover download?")).toBeInTheDocument();
});

it("opens add url with ctrl+v and suspends shortcuts while the modal is open", () => {
  const mocks = mockIpc();
  seedDownloads(3);
  render(<App />);
  fireEvent.keyDown(window, { key: "v", ctrlKey: true });
  expect(screen.getByLabelText("URL")).toBeInTheDocument();
  fireEvent.keyDown(window, { key: " " });
  expect(mocks.pause).not.toHaveBeenCalled();
});
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `npm test -- src/components/modals`
Expected: FAIL.

- [ ] **Step 3: Implementar**

Toolbar: botão `+ Add URL`, pausar/retomar todos, input de colagem rápida (Enter adiciona), campo de busca ligado ao store. Modais com foco preso, `Esc` fecha, overlay `surface-overlay` e card `surface` com borda `hairline-strong` (conforme `DESIGN.md`). AddUrlModal: seção "Opções" colapsável com pasta de destino (picker do plugin-dialog) e hash esperado + algoritmo (SHA-256 padrão). UpdateUrlModal: input "Nova URL" com validação http(s) e aviso de que o progresso será mantido; `DownloadActions` abre o modal quando o estado é `awaitingUrl`. `useKeyboardShortcuts` é montado uma vez no App, com guarda `isEditableTarget(event.target)`. Toasts no canto inferior direito com auto-dismiss de 5 s. Settings carrega no mount e salva patch.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `npm test -- src/components/modals`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add src
git commit -m "feat(ui): toolbar, add-url and settings modals, toasts"
```

---

### Task 24: Status bar de telemetria e toast de clipboard

**Files:**
- Modify: `src/components/layout/StatusBar.tsx`, `src/App.tsx`, `src/stores/downloads.ts` (`totals`), `src/stores/settings.ts`, `src/test/ipc-mock.ts`

**Interfaces:**
- Consumes: `onTelemetry`, `onClipboardUrl`, `ipc.saveSettings`.
- Produces: `StatusBar` exibindo `↓ {formatSpeed(totals.downBps)}`, `↑ {formatSpeed(totals.upBps)}`, `{totals.activeConnections} conexões` e botão de limitador (alterna `globalSpeedLimit` entre `null` e o último valor usado); listener de `clipboard:url` cria toast com ação "Adicionar" que chama `ipc.addDownload(url)`.

- [ ] **Step 1: Escrever os testes que falham**

```tsx
it("shows totals from telemetry and toggles the limiter", async () => {
  seedTotals({ downBps: 1_500_000, upBps: 0, activeConnections: 6 });
  render(<StatusBar />);
  expect(screen.getByText("↓ 1.5 MB/s")).toBeInTheDocument();
  expect(screen.getByText("6 conexões")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: /limitador/i }));
  expect(ipc.saveSettings).toHaveBeenCalledWith({ globalSpeedLimit: 1_000_000 });
});

it("offers to add a clipboard url", async () => {
  render(<App />);
  act(() => emitClipboard("https://example.com/a.zip"));
  await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  expect(ipc.addDownload).toHaveBeenCalledWith("https://example.com/a.zip");
});
```

- [ ] **Step 2: Rodar e confirmar a falha**

Run: `npm test -- src/components/layout/StatusBar`
Expected: FAIL.

- [ ] **Step 3: Implementar**

O store de downloads guarda `totals` atualizado em `applyTelemetry`. O de settings guarda `globalSpeedLimit` e `lastSpeedLimit` (para reativar); o botão alterna e persiste via `ipc.saveSettings`. No `App`, `useEffect` registra `onClipboardUrl` uma vez e empurra toast com ação.

- [ ] **Step 4: Rodar e confirmar o verde**

Run: `npm test` → PASS (todos)
Run: `npm run typecheck && npm run lint` → PASS

- [ ] **Step 5: Commit**

```powershell
git add src
git commit -m "feat(ui): telemetry status bar and clipboard toast"
```

---

### Task 25: Empacotamento e CI

**Files:**
- Create: `src-tauri/icons/source.svg`, `.github/workflows/ci.yml`, `README.md`
- Modify: `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `package.json` (script `tauri:build`)

**Interfaces:**
- Produces: bundles configurados (NSIS + portátil no Windows; AppImage + deb no Linux), ícones gerados, pipeline de CI.

- [ ] **Step 1: Configurar o bundle**

`tauri.conf.json`: `bundle.targets: ["nsis", "appimage", "deb"]`, `bundle.icon` com os arquivos gerados. Criar `src-tauri/icons/source.svg` (1024×1024, fundo `#0a0b0d`, glifo cobalto `#3b82f6`) e rodar:

Run: `npx tauri icon src-tauri/icons/source.svg`
Expected: `src-tauri/icons/` com `32x32.png`, `128x128.png`, `icon.ico`, `icon.icns`, etc.

- [ ] **Step 2: Escrever o workflow que falha**

`.github/workflows/ci.yml` com matriz `os: [windows-latest, ubuntu-22.04]`, passos: checkout, Node 22 (`cache: npm`), `npm ci`, `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`; Rust stable, `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`; no Ubuntu, instalar `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, `build-essential`, `curl`, `wget`, `file`.

- [ ] **Step 3: Rodar e confirmar a falha**

Run: `npx actionlint .github/workflows/ci.yml` (ou push em branch e observar falha do job)
Expected: falha até o build local estar verde.

- [ ] **Step 4: Verificar o build de produção**

Run: `npm run tauri build`
Expected: PASS; instalador NSIS gerado em `src-tauri/target/release/bundle/nsis/`.
Run: `cargo fmt --check` → PASS
Run: `cargo clippy --workspace -- -D warnings` → PASS
Run: `cargo test --workspace` → PASS
Run: `npm run lint && npm run typecheck && npm test && npm run build` → PASS

- [ ] **Step 5: Commit**

```powershell
git add src-tauri .github README.md package.json
git commit -m "chore: packaging and ci"
```

---

## Self-review

- **Cobertura da spec:** FR-01..FR-22 → Tasks 3, 9, 10–13, 17–19, 20–24; §8 estados → Task 2/17; §9 dados → Task 15; §10 IPC → Task 18; §11 bordas → Tasks 8, 10, 12, 15, 17, 19; §12 segurança → Tasks 3, 9, 18, 25; §13 performance → Tasks 6, 11, 16, 21; §14 testes → TDD em todas; §15 entrega → Task 25; §18 aceite → Tasks 11, 12, 13, 17, 21, 25.
- **Tipos:** `DownloadOutcome`/`EngineEvent` (Task 10) são consumidos como definidos nas Tasks 12–17; `DownloadView`/`ChunkView` (Task 18) são espelhados em `src/types.ts` (Task 20); `TelemetryBatch` nasce na Task 16 e é serializado sem renomeação na Task 18.
- **Review Focus:** cada linha tem teste na task dona indicada acima.
- **Proporção:** tarefas pequenas com um ciclo TDD cada; nenhuma task implementa dois subsistemas.

## Manutenção v0.3.1 — AUDITORIA_1

Aplicar a especificação vigente e os critérios de [AUDITORIA_1](security-and-quality/AUDITORIA_1.md). Registrar achados adicionais confirmados no mesmo relatório antes da correção. Para cada passo, reproduzir a falha com teste, corrigir e repetir o teste.

1. Em `src-tauri/src/{lib,commands}.rs`, restringir permissões de leitura por caminho canônico, prazo, quantidade e tamanho. Testar repetição após erro e consumo após sucesso com Cargo.
2. Em `siphon-core/router` e `siphon-media`, distinguir HTML de falhas, testar classificação e rodar integração com fixture portátil via Cargo.
3. Nos módulos Rust com mutex, padronizar recuperação e testar acesso após panic. Na fila e shell, verificar encerramento com prazo e registro de erros por testes e Clippy.
4. Em `App`, `drop`, `DropOverlay` e `CommandPalette`, preservar itens e limitar chamadas. Verificar lotes mistos e falhas parciais no Vitest.
5. Em `components/ui`, inspetor, hooks, estilos e mensagens Rust, verificar tradução, foco, seleção, alertas e falhas com Vitest e Cargo.
6. Isolar stores nos testes, conferir dependências e templates sem uso, documentar tokens e reinício. Conferir referências, lockfile, lint e build.
7. Para cada defeito adicional, registrar arquivo, comportamento e regressão no relatório. Integrar com teste de mutação, suíte npm, build, lint, fmt, Clippy e testes do workspace.
