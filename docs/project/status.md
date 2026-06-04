# Status

> The board. Single source of truth for what's done and what remains. Keep it
> current — update in the same change that moves work. See
> [`README.md`](README.md) for the process.
> Updated: 2026-06-04 (commit `bb69635`).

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

## In progress

- **Docker prover backend** (`DINNER_PROVER=docker`, `src/docker_prover.rs`):
  code done + selection/error paths verified; **container run not yet verified
  end-to-end** (needs Docker + image pull + RPC + a real signed Tx A). See
  [`../reference/docker-prover.md`](../reference/docker-prover.md).

## Backlog (roughly prioritized)

1. **Verify the Docker route end-to-end** — pull the image, set an RPC in
   Settings, prove a real Tx A, confirm it verifies on mainnet (gas-free).
2. **Desktop backend selection** — the desktop app reads `DINNER_PROVER` from
   env; a packaged app needs a persisted setting (UI toggle) to pick docker.
3. **Build the desktop app for real** — `npm install && npm run tauri dev`,
   icons, fix any first-build toolchain/API mismatches. (Tray-icon fix landed.)
4. **Real remote-prover protocol** — `CompanionProver` does a simple sync
   `POST {prover_url}/v1/prove`. The hosted gateway uses async jobs
   (`POST /v1/prove/jobs` + poll). Adapt to it.
5. **Native x86_64 bundled prover** — replace the Docker route with a bundled
   binary (Rosetta path) so Docker is no longer required. The Docker backend is
   built to be removed cleanly when this lands.
6. **Persisted, restart-surviving jobs** — jobs are in-memory; lost on restart.
5. **Tighten HTTP CORS** to the real web origin + Private-Network preflight;
   localhost HTTPS (Plex-style cert) for HTTPS web origins.
6. **Settings hardening** — consider OS keychain for API keys instead of
   plaintext `settings.json`.
7. **Signed installers** + auto-update.
8. **Storage browser** — make stored records explorable (currently stats-only).

## Known risks / external blockers

- **stwo arm64 proofs are mainnet-invalid** — only x86_64 verifies. Tracked in
  the wider prover-toolchain notes; the real on-device backend depends on this.
- Desktop app not yet compiled (no Node/webview in the dev sandbox) — first local
  build may surface minor Tauri 2 API adjustments.
