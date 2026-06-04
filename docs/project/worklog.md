# Worklog

> Append-only. Newest at the bottom. One entry per work session. Never edit past
> entries — correct course with a new entry. Template + rules in
> [`README.md`](README.md).

---

## 2026-06-03 — Scaffold the companion daemon

- **Did:** Created the `dinner` repo and a localhost axum daemon: `/health`,
  a reverse proxy, and a stubbed proving route.
- **Why:** Stand up the on-device proving companion idea as a real service.
- **Commits:** `34c745b`
- **Verified:** Built + smoke-tested `/health` and the proxy.
- **Next:** Decouple proving behind a seam so the app is buildable end-to-end.

## 2026-06-04 — Prover seam + generic reframe

- **Did:** Added a `Prover` trait with a mock backend so the whole flow works
  without a real prover. Then **generalized** dinner from a Hexposed-specific
  tool to a generic proving companion: dropped join/disclose/player_id/SNIP-9 and
  the read-proxy; generic `POST /v1/prove` → job → poll; opaque payloads.
- **Why:** dinner should prove any payload, not just Hexposed's. Secret stays in
  the browser (sent in the payload), per the custody decision.
- **Commits:** `d86b5c7`, `38c427c`
- **Verified:** Smoke-tested arbitrary payloads `queued → proving → succeeded`.
- **Next:** Give it a UI (Tauri).

## 2026-06-04 — Tauri desktop scaffold + lib refactor

- **Did:** Refactored the core into a library + thin binary; built a Tauri 2 app
  under `desktop/` (tray + Status/Activity/Settings, IPC commands) reusing the
  core. Dropped the heavy `hexposed-sdk` dep (core builds < 1s).
- **Why:** Ship a self-contained, installable companion (no Docker).
- **Commits:** `33fff45`
- **Verified:** Core builds; `desktop/` excluded from the root workspace.
  Tauri app **not** built (no Node/webview in the sandbox).
- **Next:** Network-awareness, settings, storage, API docs.

## 2026-06-04 — Networks, settings, storage, self-describing API

- **Did:** Made proving network-aware (mainnet/testnet); added editable
  per-network settings (RPC + remote prover + API key) persisted to
  `settings.json`, managed via IPC only; added local storage of every job
  (payload + proof + metadata) with stats/clear; added `GET /openapi.json`
  (OpenAPI 3.1). Built the real Settings UI.
- **Why:** Direct feature requests; enable real proving on both networks and make
  the API agent-consumable.
- **Commits:** `bb69635`
- **Verified:** Core builds; smoke-tested `/openapi.json`, testnet prove, and the
  on-disk storage record (`prove_ms` recorded). UI not compiled.
- **Next:** Build the desktop app locally; adapt the remote prover to the async
  job protocol.

## 2026-06-04 — Documentation

- **Did:** Created the `docs/` tree (architecture, code reference, project
  management) and wired it into the README.
- **Why:** Make the project navigable and resumable.
- **Commits:** _(this change)_
- **Verified:** N/A (docs).
- **Next:** First real desktop build (Backlog #1).
