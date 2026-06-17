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
`prover::Prover`. Today the backend is `CompanionProver`: it proves through a
network's configured remote prover, or returns a mock proof if none is set — so
the whole companion is exercisable end-to-end. A real on-device backend swaps in
at a single point (`build_state`) with **no route or UI changes**.

The first real on-device backend is the **SNIP-36 / stwo** prover, bundled and
run locally. It proves on the user's **own architecture, Apple Silicon (arm64)
included** — an earlier belief that it had to be x86_64 (that arm64 stwo proofs
were mainnet-invalid) was wrong: the cause was a stale prover-stack version, not
architecture. See [native prover](docs/reference/native-prover.md) and the
[decision log](docs/project/decisions.md) (2026-06-05).

## Documentation

Full docs live in [`docs/`](docs/) — start at the index, [`docs/README.md`](docs/README.md):

- **Reference** (how the code works): [architecture](docs/architecture.md),
  [core library](docs/reference/core.md), [HTTP API](docs/reference/http-api.md),
  [desktop app](docs/reference/desktop.md).
- **Project management** (how the work is run):
  [process](docs/project/README.md) · [status / what remains](docs/project/status.md) ·
  [worklog](docs/project/worklog.md) · [decisions](docs/project/decisions.md).

**Before contributing**, read the doc-contribution rules in
[`docs/README.md`](docs/README.md#how-to-contribute-to-the-docs-rules--follow-these),
and — for any code/work — the project process in
[`docs/project/README.md`](docs/project/README.md) (how to log progress and resume).

Current status and the remaining roadmap are tracked in
[`docs/project/status.md`](docs/project/status.md).

## Download

Grab a prebuilt installer from [**Releases**](https://github.com/starknet-innovation/dinner/releases) — no build required:

- **macOS (Apple Silicon):** `dinner_0.1.0_aarch64.dmg`. Unsigned, so on first launch
  right-click **dinner → Open** (or `xattr -dr com.apple.quarantine /Applications/dinner.app`).
- **Linux x86_64** (glibc ≥ 2.39 — Ubuntu 24.04+, Fedora 40+): `.deb`, `.AppImage`, or `.rpm`.

The installers bundle a self-contained, on-chain-verifiable prover (no Docker, no
separate runtime). No Windows / Intel-mac build yet. How releases are built:
[`docs/reference/release.md`](docs/reference/release.md).

## Run (from source)

```sh
cargo run
curl -s localhost:9909/health | jq
curl -s -X POST localhost:9909/v1/prove -d '{"label":"demo","payload":{"x":1}}' | jq
```

## Layout

- `src/lib.rs` — router, server, `build_state`, `enqueue_prove`, HTTP handlers
- `src/config.rs` — env config (`Config`)
- `src/settings.rs` — persisted per-network settings (`SettingsStore`)
- `src/storage.rs` — on-disk payload/proof/metadata records (`Storage`)
- `src/prover.rs` — the `Prover` seam + `CompanionProver`
- `src/jobs.rs` — in-memory job store + activity feed
- `src/openapi.rs` — the OpenAPI 3.1 document
- `src/state.rs` — shared `AppState`
- `src/main.rs` — headless binary
- `desktop/` — the Tauri 2 desktop app (reuses the core)

See [`docs/reference/core.md`](docs/reference/core.md) for details.
