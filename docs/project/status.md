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

- _(none — pick from Backlog)_

## Backlog (roughly prioritized)

1. **Build the desktop app for real** — run `npm install && npm run tauri dev`,
   generate icons, fix any toolchain/API mismatches surfaced by the first build.
2. **Real remote-prover protocol** — `CompanionProver` currently does a simple
   sync `POST {prover_url}/v1/prove`. The hosted SNIP-36 gateway uses async jobs
   (`POST /v1/prove/jobs` + poll). Adapt to it.
3. **Real on-device x86_64 backend** behind the seam — see decisions on
   x86_64/no-Docker (Rosetta-bundled prover path). Blocked on the stwo arm64 fix
   for native arm64; x86_64 works today.
4. **Persisted, restart-surviving jobs** — jobs are in-memory; lost on restart.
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
