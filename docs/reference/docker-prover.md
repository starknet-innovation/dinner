# Docker prover backend

> Purpose: the `docker` backend — proves via the official **x86_64** SNIP-36 /
> stwo prover container so proofs verify on mainnet. **Temporary and isolated**:
> the only Docker/SNIP-36-aware code in dinner, designed to be removed cleanly.
> Status: current as of 2026-06-04 (commit pending). Container run not yet
> verified end-to-end (needs Docker + image + RPC + a real signed Tx A).

## Why a container

stwo 2.2.0 proofs generated on **arm64** are rejected by mainnet's verifier; only
the **x86_64** build verifies (see the prover-toolchain notes / `decisions.md`).
Running the official x86_64 image — under Rosetta/emulation on Apple Silicon —
sidesteps that until a native bundled prover lands. No Docker concepts leak into
the generic core; it all lives in `src/docker_prover.rs`.

## Select it

```sh
DINNER_PROVER=docker        # default is "companion" (remote-or-mock)
DINNER_DOCKER_IMAGE=ghcr.io/starknet-innovation/snip-36-prover-backend:1.1.3   # default
DINNER_DOCKER_PLATFORM=linux/amd64                                            # default
```

`/health` reports `"prover": "docker"` when active.

## Payload contract

`POST /v1/prove` with:

```json
{ "network": "mainnet",
  "payload": { "transaction": { /* signed Tx A */ }, "block_number": 1234567 } }
```

- `transaction` (required) — the signed virtual Tx A.
- `block_number` (optional) — defaults to the RPC's latest block − 2.
- RPC URL is taken from the network's **settings** (`rpc_url`); chain id + STRK
  fee token are derived from the network.

## How it runs

For each job (in an isolated temp dir mounted at `/work`):

```sh
docker run --rm --platform linux/amd64 \
  -v <tmp>:/work -e STARKNET_CHAIN_ID=SN_MAIN \
  ghcr.io/.../snip-36-prover-backend:1.1.3 \
  prove virtual-os --block-number N --tx-json /work/tx_a.json \
  --rpc-url <settings.rpc_url> --output /work/out.proof \
  --strk-fee-token 0x0471…c938d
```

The image *is* the `snip36` CLI (args pass through). dinner reads back
`out.proof` + `out.proof_facts` and returns `{ proof, proof_facts }`.

## Prerequisites

- Docker running.
- The image is pullable: `docker pull --platform linux/amd64 <image>`
  (`docker login ghcr.io` first if the package is private).
- The network's `rpc_url` set in Settings (an archival/full node).
- First run pulls the image and proving is **slow under emulation** (minutes) —
  jobs are async, so this is expected.

## Removal (clean)

1. Delete `src/docker_prover.rs`.
2. In `src/lib.rs`: remove `pub mod docker_prover;` and the `"docker" =>` arm in
   `build_state`.
3. Optionally drop `prover_backend` from `Config` / the `DINNER_PROVER` env.

Nothing else references it.
