# Architecture

> Purpose: the system-level picture — components, the proving seam, request
> lifecycle, the two interfaces, and the security model.
> Status: current as of 2026-06-04 (commit `bb69635`).

## What dinner is

A generic, local **proving companion**. A user runs it on their own machine; any
app hands it an opaque payload (+ a network), and dinner generates the proof
**on-device** and returns it. The payload — and any secret inside it — never
leaves the machine. dinner is not tied to any one application; SNIP-36/Hexposed
is just one consumer.

## Components

```
┌──────────────────── dinner.app (one process) ─────────────────────┐
│                                                                     │
│  webview UI ──IPC(invoke)──► Tauri commands ─┐                      │
│  (Status/Activity/Settings)                  │  read/write          │
│                                              ▼                      │
│                                      ┌──────────────┐               │
│   external web apps ──HTTP──────────►│  dinner core │◄── settings   │
│   POST /v1/prove                     │ (lib crate)  │    storage    │
│                                      └──────┬───────┘               │
│                                             │ Prover seam           │
│                                  ┌──────────┴──────────┐            │
│                                  ▼                     ▼            │
│                          remote prover           mock proof        │
│                          (if configured)         (fallback)        │
└─────────────────────────────────────────────────────────────────────┘
```

- **Core** (`dinner` library crate, `src/`) — the HTTP server, job store, prover
  seam, settings, and storage. Reused by both front ends.
- **Headless binary** (`src/main.rs`) — runs the core with no UI.
- **Desktop app** (`desktop/`, Tauri 2) — wraps the core: starts its HTTP server
  in the background *and* drives a window/tray over IPC.

## The proving seam

Everything is payload-agnostic and sits above one trait, `prover::Prover`
(`prove(request) -> proof`). Today the default backend is `CompanionProver`,
which is **network-aware**: if the requested network has a remote prover
configured (in settings), it forwards there; otherwise it returns a mock proof.
The future on-device x86_64 backend slots in as another arm of the same seam —
routes, UI, and storage are unaffected.

## Request lifecycle (prove)

1. Client `POST /v1/prove` with `{ payload, network?, label? }` → a job id
   (`queued`), returned immediately.
2. A background task moves the job `proving`, calls `Prover::prove`, and times it.
3. On completion the job becomes `succeeded`/`failed`, and a full record
   (payload + proof + metadata) is written to local storage.
4. Client polls `GET /v1/prove/jobs/:id` until terminal.

## Two interfaces, on purpose

- **HTTP** (`http://127.0.0.1:9909`) — for external apps. Permissive CORS so any
  web app can reach it. Exposes proving + reads only. **No secrets.**
- **IPC** (Tauri `invoke`) — for the companion's own trusted UI. Exposes settings
  and storage management.

This split is a security boundary: **settings carry API keys, so they are
reachable only over IPC**, never over the permissive HTTP server (otherwise any
visited webpage could read the user's keys off `localhost`).

## Data & storage layout

Under `<data_dir>` (default `~/.dinner`):

- `settings.json` — per-network config (RPC, remote prover URL, API key).
- `storage/<job_id>.json` — one record per job: payload + proof + metadata
  (`created_at_ms`, `prove_ms`, `network`, `status`).

## Security model

- **dinner never handles a Starknet private key.** It receives **already-signed**
  transactions and proves them; signing happens in the caller. The prover only
  validates the signature against on-chain account state (via RPC) and executes.
  Backends must never accept, store, or pass a real signing key (the Docker
  backend passes `0x1` dummies only to satisfy an upstream config check, and
  rejects unsigned transactions).
- Payloads/secrets stay on-device; only proofs (and, for remote proving, what
  the remote gateway returns) leave the process.
- API keys (remote-prover auth, not signing keys) live in `settings.json` and are
  managed via IPC only.
- The HTTP server binds `127.0.0.1` (localhost) by default.
