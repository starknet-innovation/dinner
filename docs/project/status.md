# Status

> The board. Single source of truth for what's done and what remains. Keep it
> current — update in the same change that moves work. See
> [`README.md`](README.md) for the process.
> Updated: 2026-06-16 (arm64 risk resolved; see Known risks).

## Done

- Generic localhost proving daemon: `POST /v1/prove` (+ `/v1/prove/jobs` alias),
  `GET /v1/prove/jobs/:id`, `GET /v1/activity`, `GET /health`. (`34c745b`, `38c427c`)
- `Prover` seam + `CompanionProver`: network-aware, remote-when-configured else
  mock. (`d86b5c7`, `bb69635`)
- Networks (mainnet/testnet) + editable per-network settings (RPC, remote prover
  URL, API key), persisted to `settings.json`. (`bb69635`)
- Local storage of every job (payload + proof + metadata), with stats + clear.
  (`bb69635`)
- Self-describing API: `GET /openapi.json` (OpenAPI 3.1). (`bb69635`)
- Tauri desktop app scaffold: tray + Status/Activity/Settings, IPC commands,
  reuses the core. (`33fff45`, `bb69635`)
- Core refactored into lib + thin binary; deps slimmed (builds < 1s). (`33fff45`)
- Documentation set (this `docs/` tree). (current)
- **Docker prover backend verified end-to-end** — cooked a real Tx A, proved it
  via the x86_64 container on Apple Silicon (~29 s emulated), ~400 KB stwo proof
  with the mainnet-accepted SNOS hash. Requires an RPC spec ≥ 0.8 endpoint.
- **Backend toggle in Settings** — persisted `prover_backend`
  (native/docker/companion) in `settings.json`, editable from the Settings UI,
  overrides the `DINNER_PROVER` env; applied on restart.
- **Native backend** (`DINNER_PROVER=native`, `src/native_prover.rs`) — runs the
  local `snip36` CLI directly, **no Docker**; the preferred backend. Verified: a
  native arm64 prove of a real mainnet tx produced a ~398 KB proof in ~30 s with
  the mainnet SNOS hash. (The earlier "arm64 is broken" theory was wrong — it was
  dependency skew; see `decisions.md` 2026-06-05.)

- Activity tab lists generated proofs (metadata + detail); self-describing API
  (`GET /` usage); copy-paste agent prompt in Status; `companion` backend renamed
  to `remote`.

## In progress

- _(none — pick from Backlog)_

## Backlog (roughly prioritized)

1. **Build the desktop app for real** — `npm install && npm run tauri dev`,
   icons, fix any first-build toolchain/API mismatches. (Tray-icon fix landed.)
2. **Real remote-prover protocol** — `CompanionProver` does a simple sync
   `POST {prover_url}/v1/prove`. The hosted gateway uses async jobs
   (`POST /v1/prove/jobs` + poll). Adapt to it.
3. **Finish the bundled-app build** — bundling mechanism + **release CI** are in:
   `scripts/stage-prover-prebuilt.sh` stages the prover from the backend's
   prebuilt release (`snip36 setup --prebuilt`, version pinned in
   `scripts/prover-pin.env`); `.github/workflows/release.yml` builds macOS
   (Apple Silicon) + Linux-x86_64 installers on a `v*` tag and attaches them to a
   **draft** release. **Validated 2026-06-16** (M4 Pro, stack relocated outside any
   CI workspace): `setup --prebuilt` self-coordinates the deps version (deps-v5 for
   v1.2.1), and the trimmed ~403 MB bundle (venv dropped, sample-input added) passes
   `snip36 doctor` on every proving component from a relocated path; dinner's
   `native_prover.rs` (cwd = WORK_DIR) + snip36's cwd-relative resolution means no
   app-code change. **Real prove confirmed 2026-06-16:** headless dinner pointed at
   the prebuilt bundle proved a live Sepolia virtual tx (a 0-STRK self-transfer
   signed via the strkd wallet) end-to-end — `succeeded` in ~15–20 s, ~225 KB STWO
   proof with well-formed `VIRTUAL_SNOS` proof_facts (ref block 10857132). Remaining:
   on-chain verifier acceptance of the proof (separate step; the bundled v1.2.1/
   deps-v5 release is the current stack whose own CI runs an on-chain e2e), and
   confirming binaries stay executable + launch from the installed `.app` (exec bit
   / macOS signing) on a first CI `tauri build`. **No Windows / Intel-mac** — the
   prover backend publishes no prebuilt for those (`darwin-arm64`, `linux-x86_64`,
   `linux-arm64` only).
4. **In-memory live feed** — the *in-progress* activity feed is transient (lost
   on restart). Stored proof records now persist and no longer collide across
   restarts (job counter seeds from storage); only the live feed is non-persistent.
5. **Tighten HTTP CORS** to the real web origin + Private-Network preflight;
   localhost HTTPS (Plex-style cert) for HTTPS web origins.
6. **Settings hardening** — consider OS keychain for API keys instead of
   plaintext `settings.json`.
7. **Signed installers** + auto-update.
8. ~~Storage browser~~ — **done**: the Activity tab lists generated proofs
   (status, network, gen-time, size, time) with an expandable detail; full
   payload/proof blobs remain on disk, surfaced as metadata + counts.

## Known risks / external blockers

- ~~**stwo arm64 proofs are mainnet-invalid** — only x86_64 verifies.~~
  **Resolved 2026-06-05:** not an arch problem — it was dependency skew (a stale
  RC.3 prover side-clone vs an RC.6 verifier). Native arm64 proofs verify with a
  current stack; see `decisions.md` (2026-06-05) and `reference/native-prover.md`.
- Desktop app not yet compiled (no Node/webview in the dev sandbox) — first local
  build may surface minor Tauri 2 API adjustments.
