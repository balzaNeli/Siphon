# Contributing to Siphon

Thanks for taking the time to contribute. This guide covers the local setup, the architecture rules this repository follows and the flow for issues and pull requests.

## Before you start

- Search existing issues and pull requests before opening a new one.
- For security problems, read [SECURITY.md](SECURITY.md) first. Never report a vulnerability in a public issue.
- By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Development setup

### Prerequisites

- Rust stable (MSVC target on Windows)
- Node.js 22+
- Windows 10+: WebView2 and MSVC Build Tools
- Linux (Ubuntu 22.04+):

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf build-essential
```

### Install and run

```bash
npm install
npm run tauri dev
```

## Verification

Run every command below before opening a pull request. CI runs the same set on Windows and Ubuntu.

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm test
npm run build
```

## Architecture and contribution rules

The repository follows `AGENTS.md` and `DESIGN.md`:

- **Keep `siphon-core` decoupled.** It must not depend on Tauri, SQLite or the queue. Protocol engines implement the `DownloadEngine` contract (`crates/siphon-core/src/engine.rs`).
- **Respect the layers.** `siphon-core` (engine) -> `siphon-queue` (orchestration) -> `siphon-store` (SQLite) -> `src-tauri` (shell). The frontend talks to the backend only through Tauri commands and events.
- **TDD.** Write the failing test first, watch it fail, implement the minimum, then refactor. A behavior change without a test is not ready.
- **Strict typing.** TypeScript runs with `strict` and `noUncheckedIndexedAccess`. No `any` without an explicit justification.
- **Design tokens.** UI work must use the tokens in `DESIGN.md` (surfaces, 1px hairline borders, Inter with `tnum`/`cv05`). Do not hardcode ad-hoc colors.
- **No secrets.** Never commit credentials, signed URLs or local database files.

## Branches and commits

Branch from `main` with a short, descriptive name:

```
feat/queue-filters
fix/resume-etag-validation
docs/contributing-guide
```

Commits follow [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(core): split slow chunks on idle connections
fix(queue): keep terminal state out of telemetry
refactor(store): extract migrations from database open
test(ui): cover clipboard toast action
docs: add security policy
chore: bump tauri dependencies
```

Rules:

- One logical change per commit; keep the subject in the imperative mood, under 72 characters.
- Reference an issue in the body when applicable (`Refs #42`, `Closes #42`).
- Rebase on `main` instead of merging it into your branch.

## Opening issues

Use the GitHub templates:

- **Bug report**: description, reproduction steps, expected vs actual behavior, OS and Siphon version, protocol/URL type, sanitized logs.
- **Feature request**: the problem, the proposed solution, the impact on architecture/UI and alternatives considered.

Blank issues are disabled. Questions go to Discussions; vulnerabilities go through the private channels in `SECURITY.md`.

## Submitting pull requests

1. Fork the repository and create your branch from `main`.
2. Make the change with tests and run the verification commands above.
3. Fill in the pull request template: description, related issue, type of change and the verification checklist.
4. Keep the PR focused. Large refactors should be split or discussed in an issue first.
5. A maintainer reviews the PR; expect requests for changes. Address review comments with new commits (they are squashed on merge).
