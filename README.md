# dinner

The **Hexposed companion app**: a small daemon a player runs on their own
machine so that SNIP-36 proving — which needs their secret — happens
**on-device** instead of on a shared server.

```
browser ──(secret, over localhost)──► dinner ──prove locally──► relayer ──► Starknet
        └──(reads)──────────────────► dinner ──proxy──────────► shared backend
```

## Why this exists

In the current web architecture the player's secret already leaves their
browser: the wallet signs a SNIP-9 `OutsideExecution` whose calldata is
`prove_join(secret)` (or the disclose flow POSTs `{secret, positions}` outright),
and the **shared backend** receives it, reconstructs the virtual Transaction A,
and proves it (locally on its box, or via a hosted prover gateway). Because
`player_id = Poseidon([secret])`, whoever proves can deanonymize the player.

`dinner` closes that hole without changing the gas model:

- The **secret stays on the player's machine** — it's POSTed to `127.0.0.1`, not
  to us.
- Proving runs **here**, natively (full speed, full memory, real SIMD/threads —
  none of the WASM-in-browser ceilings).
- Transaction B carries only the **proof + `player_id` (a hash)** — never the
  secret — so the shared **relayer can still broadcast it and pay gas**. Users
  need no gas and no on-chain footprint of their own.
- Everything non-sensitive (leaderboard, factory, rounds, tx-status) is
  **proxied to the shared backend**, so the player runs no indexer.

## Status — spike scaffold

| Piece | State |
|---|---|
| `/health` capability probe | ✅ done |
| reverse proxy of reads → `UPSTREAM_BACKEND` | ✅ done |
| `LocalProver` wired from config (`src/prover.rs`) | ✅ compiles |
| `POST /v1/join` local prove + relay | ⛔ stub (501) — port from `hexposed-backend/src/join.rs` |
| `POST /v1/disclose` local prove + relay | ⛔ stub (501) — port from `hexposed-backend/src/disclose.rs` |
| localhost **HTTPS** (Plex-style cert) | ⛔ not started — needed for an HTTPS web origin |
| web-app detect-and-use with remote fallback | ⛔ not started |
| tray / installer / packaging | ⛔ not started |

### ⚠️ Gating risk to validate first

The make-or-break question, unchanged from the `hexposed-prover-toolchain`
notes: **does a *locally produced* proof verify on mainnet?** Earlier local
prover binaries (deps-v3/RC.6, may21/RC.3) produced proofs that got
`INVALID_PROOF` on-chain while the hosted gateway's proofs verified. The
`snip-36-prover-backend/deps/bin` currently in place is newer than both backups,
so it may be fixed — but until one real local `prove_join`/`prove_disclose`
lands and verifies on mainnet, the whole companion approach is blocked on the
prover toolchain, not on this daemon. **Validate that before building out the
join/disclose routes.**

## Run

```sh
cp .env.example .env   # fill in UPSTREAM_BACKEND, PROVING_RPC_URL, prover account
cargo run
curl -s localhost:9909/health | jq
```

`prover_ready` in `/health` is `true` only when `SNIP36_BIN` exists and
`PROVING_RPC_URL` is set — that's the flag the web app reads to choose
local-vs-remote proving.

## Layout

- `src/config.rs` — env config (mirrors the backend's local-proving knobs)
- `src/state.rs` — shared `AppState`
- `src/proxy.rs` — fallback reverse proxy to the shared backend
- `src/prover.rs` — `LocalProver` construction + `prove()` seam
- `src/main.rs` — router + `/health` + the (stubbed) local proving routes

Depends on `hexposed-sdk` (`native` feature) as a sibling path dep, exactly like
`hexposed-backend`.
