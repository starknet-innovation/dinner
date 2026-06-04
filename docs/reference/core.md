# Core library reference (`dinner` crate)

> Purpose: what each module in `src/` is and the types/functions it exposes.
> This is reference — it describes **what is**, mirroring the code. When you
> change a module, update its section in the same commit.
> Status: current as of 2026-06-04 (commit `bb69635`).

The crate is both a **library** (`src/lib.rs`, reused by the desktop app) and a
**binary** (`src/main.rs`, the headless daemon).

## Module map

| Module | File | Responsibility |
|---|---|---|
| `config` | `src/config.rs` | Process config from env (`Config`) |
| `settings` | `src/settings.rs` | Persisted per-network settings (`SettingsStore`) |
| `storage` | `src/storage.rs` | On-disk payload/proof/metadata records (`Storage`) |
| `prover` | `src/prover.rs` | The `Prover` seam + `CompanionProver` |
| `jobs` | `src/jobs.rs` | In-memory job store + activity feed (`Jobs`) |
| `openapi` | `src/openapi.rs` | The OpenAPI 3.1 document (`spec()`) |
| `state` | `src/state.rs` | `AppState` (shared handle to all of the above) |
| (root) | `src/lib.rs` | Router, server, `build_state`, `enqueue_prove`, handlers |

## `config` — `Config`

Read from env via `Config::from_env()`:

- `bind_addr` (`DINNER_BIND`, default `127.0.0.1:9909`)
- `mock_prove_ms` (`DINNER_MOCK_PROVE_MS`, default `3000`)
- `data_dir` (`DINNER_DATA_DIR`, default `~/.dinner`)

## `settings` — `SettingsStore`

- `NetworkConfig { rpc_url, prover_url, prover_api_key }`
- `Settings { mainnet, testnet, prover_backend }` — `prover_backend` is `""`
  (use `DINNER_PROVER` env / default), `"companion"`, or `"docker"`.
- `SettingsStore::load(path)` — load `settings.json` (missing/corrupt → defaults).
- `.get()`, `.for_network(net)` (`"testnet"`/`"sepolia"` → testnet, else mainnet),
  `.update(settings)` (replace + persist), `.prover_backend_blocking()` (sync,
  for startup wiring).

`build_state` picks the backend from `settings.prover_backend` when set, else
`Config.prover_backend` (env). Chosen once at startup → changes apply on restart.

Secret-bearing — read/written only via desktop IPC, never over HTTP.

## `storage` — `Storage`

- `ProofRecord { job_id, label, network, created_at_ms, prove_ms, status, payload, proof?, error? }`
- `StorageStats { records, bytes }`
- `Storage::new(dir)`, `.save(rec)` (one JSON file per job), `.stats()`, `.clear()`.

## `prover` — the seam

- `trait Prover { prove(req) -> Result<ProveResult>; kind(); ready(); }`
- `ProveRequest { payload, label, network }`, `ProveResult { proof }`
- `CompanionProver` — if `settings.for_network(net).prover_url` is set, forwards
  `POST {prover_url}/v1/prove` with the `x-api-key`; otherwise returns a mock
  proof after `mock_delay_ms`.

To add a real on-device backend: implement `Prover` (or another arm in
`CompanionProver`) and select it in `build_state`.

## `jobs` — `Jobs`

- `JobStatus { Queued, Proving, Succeeded, Failed }`
- `Job { job_id, status, label?, result?, error? }`, `Activity { seq, job_id, status, label? }`
- `Jobs::create(label)`, `.set_status`, `.succeed`, `.fail`, `.get`,
  `.recent_activity()` (most-recent-first, capped).

## `openapi` — `spec()`

Returns the hand-authored OpenAPI 3.1 `Value` served at `GET /openapi.json`.
**Single source of truth for the HTTP contract** — update it whenever a route or
its request/response shape changes.

## `state` — `AppState`

`{ cfg, prover, jobs, settings, storage }` — all `Arc`, cheap to clone, handed to
every route and IPC command.

## Root (`lib.rs`)

- `build_state(cfg) -> AppState` — loads settings/storage, wires the prover.
- `router(state) -> Router` / `serve(state, bind)` — the HTTP server.
- `enqueue_prove(state, payload, label, network) -> job_id` — the shared prove
  pipeline (create job → prove → time it → persist a `ProofRecord`). Used by both
  the HTTP route and the desktop "test prove" command.
- Handlers: `health`, `openapi_json`, `prove`, `prove_job`, `activity`.
