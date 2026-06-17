# Status

> The board. Single source of truth for what's done and what remains. Keep it
> current — update in the same change that moves work. See
> [`README.md`](README.md) for the process.
> Updated: 2026-06-17 (v0.1.0 release shipped — from-source RC.6/PROOF0 prover).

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
- **Downloadable release (`v0.1.0`)** — `.github/workflows/release.yml` builds the
  desktop app (macOS Apple Silicon + Linux x86_64) on a `v*` tag and attaches
  installers (`.dmg`/`.app.tar.gz`/`.deb`/`.AppImage`/`.rpm`) to a **draft** release.
  Bundles a **self-contained, on-chain-verifiable prover**: pinned **v1.1.3
  (RC.6 / PROOF0)** — the version the live Sepolia gateway accepts — **built from
  source** with a relocatability patch (`stage-prover-source.sh` +
  `patch-sequencer-relocatable.py`). Verified end-to-end: the shipped `.app` proves
  PROOF0 from a relocated path, and that proof was **accepted on-chain** (Sepolia
  proof-carrying verify, tx `0x62b1a2e7…`). Unsigned; macOS+Linux x86_64 only. See
  [`../reference/release.md`](../reference/release.md) + `decisions.md` (2026-06-17).

## In progress

- _(none — pick from Backlog)_

## Backlog (roughly prioritized)

1. **Build the desktop app for real** — `npm install && npm run tauri dev`,
   icons, fix any first-build toolchain/API mismatches. (Tray-icon fix landed.)
2. **Real remote-prover protocol** — `CompanionProver` does a simple sync
   `POST {prover_url}/v1/prove`. The hosted gateway uses async jobs
   (`POST /v1/prove/jobs` + poll). Adapt to it.
3. ~~**Finish the bundled-app build / release**~~ — **Done (`v0.1.0`, 2026-06-17.)**
   Shipped via from-source RC.6/PROOF0 prover + relocatability patch; proof verified
   on-chain. See the Done section, [`../reference/release.md`](../reference/release.md),
   and `decisions.md` (2026-06-17). _Follow-ups:_ publish the draft; macOS
   signing+notarization; (optional) CI build cache.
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
