# dinner

A **generic local proving companion**. You run it on your own machine; you hand
it an opaque payload; it generates the proof **on-device** and hands it back —
whatever the payload means. The payload (and any secret inside it) never leaves
your machine.

```
any web app ──(payload, over localhost)──► dinner ──prove on-device──► proof
```

dinner is **not** tied to any one application. SNIP-36 / Hexposed is just one
consumer: its web app would point its prover at `localhost` instead of a remote
gateway, so the user's secret stays on their device. Any other app that needs
local, private proving can use the same API.

## Why

Remote proving means sending your payload — often including a secret — to a
third party. dinner keeps proving **local**: the payload is POSTed to
`127.0.0.1`, proven by a bundled backend, and only the proof comes back. It's
meant to ship as a small, **self-contained, installable app** (no Docker, no
separate runtime) with a tray + window UI.

## API

| Route | Purpose |
|---|---|
| `GET /health` | backend kind + readiness + version + docs link |
| `GET /openapi.json` | machine-readable API spec (OpenAPI 3.1) for agents |
| `POST /v1/prove` | enqueue a payload → `{job_id, status, status_url}` |
| `POST /v1/prove/jobs` | alias of the above (gateway-compatible clients) |
| `GET /v1/prove/jobs/:id` | poll a job → `{status, result?, error?}` |
| `GET /v1/activity` | recent proof activity (UI feed) |

Request body for `POST /v1/prove`: `{ "payload": <any>, "network"?: "mainnet" |
"testnet", "label"?: "…" }`, or any object (treated as the payload itself,
network `mainnet`). The proof in `result` is opaque.

**Self-describing:** `GET /openapi.json` returns a full OpenAPI 3.1 document so
agents/codegen can use dinner without bespoke parsing.

## Networks, settings & storage

dinner proves for **mainnet** and **testnet**. Each network has its own config —
RPC URL, remote prover URL, and API key — set in the desktop app's **Settings**
view and persisted to `<data_dir>/settings.json`. When a network has a remote
prover configured, dinner proves through it; otherwise it returns a mock proof.
Settings carry secrets, so they are managed over the desktop's trusted IPC only
and are **never** exposed over the HTTP API.

Every job is recorded to local **storage** (`<data_dir>/storage/`): the received
payload, the generated proof, and metadata (timestamp, proof-generation time,
network, status). Storage can be cleared from the Settings view.

## The proving seam — build now, plug a real backend later

Everything (routes, jobs, UI) is payload-agnostic and sits above one trait,
[`prover::Prover`]. Today the default backend is `MockProver` (a proving delay +
a deterministic fake proof), so the whole companion is exercisable end-to-end.
A real on-device backend swaps in at a single point in `main.rs` (keyed off
`DINNER_PROVER`) with **no route or UI changes**.

The first real backend will be the **x86_64 SNIP-36 / stwo** prover, bundled and
run on-device. (It must be x86_64 — the arm64 stwo 2.2.0 build produces
mainnet-invalid proofs; see the prover-toolchain notes.)

## Status — spike

| Piece | State |
|---|---|
| generic `/v1/prove` + job poll + `/v1/activity` | ✅ working |
| `Prover` seam — remote when configured per-network, else mock | ✅ |
| network-aware (mainnet/testnet) + editable per-network settings | ✅ |
| local storage of payloads/proofs/metadata + clear | ✅ |
| self-describing API (`GET /openapi.json`, OpenAPI 3.1) | ✅ |
| Tauri desktop app — tray + Status/Activity/Settings (`desktop/`) | ✅ scaffolded |
| real x86_64 on-device backend behind the seam | ⛔ later |
| localhost HTTPS (Plex-style cert), signed installers | ⛔ later |

## Run

```sh
cargo run
curl -s localhost:9909/health | jq
curl -s -X POST localhost:9909/v1/prove -d '{"label":"demo","payload":{"x":1}}' | jq
```

## Layout

- `src/config.rs` — env config (core + inert backend settings)
- `src/state.rs` — shared `AppState`
- `src/prover.rs` — the `Prover` seam + `MockProver`
- `src/jobs.rs` — generic job store + activity feed
- `src/main.rs` — router + the generic prove API
