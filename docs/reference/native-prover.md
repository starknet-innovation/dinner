# Native prover backend

> Purpose: the **preferred** backend — proves by running the local `snip36` CLI
> directly (no Docker, native speed, the user's own arch). Isolated in
> `src/native_prover.rs`; backend-independent logic is shared in `src/snip36.rs`.
> Status: current as of 2026-06-05. **Verified** — a native arm64 prove of a real
> mainnet tx produced a ~398 KB proof in ~30 s with the mainnet-accepted SNOS
> hash (`0x3e98c2d7…`), no container.

## Why native (not Docker)

The earlier belief that arm64 proofs are mainnet-invalid was wrong — it was
**dependency skew** (a stale RC.3 prover side-clone vs an RC.6 verifier), not
architecture (see `decisions.md`, 2026-06-05). With a **current** prover stack,
native arm64 proofs verify, so dinner proves natively by default and only falls
back to the [docker backend](docker-prover.md) when no local stack is available.

## Select it

```sh
DINNER_PROVER=native                          # or pick "native" in Settings
DINNER_SNIP36_BIN=…/snip-36-prover-backend/target/release/snip36   # default: sibling checkout
DINNER_SNIP36_WORK_DIR=…/snip-36-prover-backend                    # must contain deps/
```

`/health` reports `"prover": "native"`; `prover_ready` is `true` when the
configured `snip36` binary exists.

## How it runs

Runs `snip36 prove virtual-os …` with `cwd = WORK_DIR` (so it finds `deps/`),
the same env + flags as the docker backend (RPC + chain id; dummy `0x1`
account/key — no real key, see the no-private-key invariant), reading back
`out.proof` / `out.proof_facts` / `out.raw_messages.json`.

## Keeping the stack current (important)

`deps/sequencer` is a **side-clone**, not a tracked dependency — `git pull`
doesn't touch it. After the repo's prover pin moves (e.g. a new
`SEQUENCER_TAG`), re-provision the side-clone to the matching tag and rebuild,
or you'll silently prove with a stale snapshot that the on-chain verifier
rejects (with no version hint in the error). This skew was the original
"`INVALID_PROOF`" cause.

## Payload contract & result shape

Identical to the docker backend — see [docker-prover.md](docker-prover.md):
`{ transaction, block_number? }` in, `{ proof, proof_facts, l2_to_l1_messages }`
out, with the same RPC-spec-≥0.10 requirement and nonce preflight.
