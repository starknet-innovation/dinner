# Docker prover backend

> Purpose: the `docker` backend — proves via the official **x86_64** SNIP-36 /
> stwo prover container so proofs verify on mainnet. **Temporary and isolated**:
> the only Docker/SNIP-36-aware code in dinner, designed to be removed cleanly.
> Status: current as of 2026-06-04. **Verified end-to-end** — produced a real
> ~400 KB stwo proof in ~29 s on Apple Silicon (emulated), `proof_facts[2]`
> matching the mainnet-accepted SNOS program hash `0x3e98c2d7…`.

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
{
  "network": "mainnet",
  "payload": {
    "transaction":  { /* signed invoke-v3 Tx A */ },
    "block_number": 1234567
  }
}
```

- `transaction` (required) — the signed virtual Tx A. dinner never signs;
  the signature must already be present.
- `block_number` (optional integer) — pin the reference block. Omit to let dinner
  auto-select (RPC latest − 2). **Important:** the virtual tx's nonce must equal
  the account nonce **at that specific block**, not just the current nonce.
  dinner runs a preflight nonce check and fails early with a clear message
  (`nonce mismatch: tx has nonce X but account had nonce Y at block Z`) rather
  than wasting a full proof cycle.
- RPC URL is taken from the network's **settings** (`rpc_url`) — not the payload.
  Chain id + STRK fee token are derived from the `network` field.

## Result shape

```json
{
  "proof":             "base64-zstd stwo proof blob",
  "proof_facts":       ["0x…", "0x…", …],
  "l2_to_l1_messages": [
    { "from_address": "0x…", "to_address": "0x…", "payload": ["0x…", …] }
  ]
}
```

- `proof_facts[2]` is the SNOS program hash (`0x3e98c2d7…` on mainnet).
- `l2_to_l1_messages` contains the messages the contract emitted (the actual
  payloads, not just the hash). Empty array if the tx emitted none.

## How it runs

For each job (in an isolated temp dir mounted at `/work`):

```sh
docker run --rm --platform linux/amd64 -v <tmp>:/work \
  -e STARKNET_CHAIN_ID=SN_MAIN -e STARKNET_RPC_URL=<settings.rpc_url> \
  -e STARKNET_STRK_TOKEN=0x0471…c938d \
  -e STARKNET_ACCOUNT_ADDRESS=0x1 -e STARKNET_PRIVATE_KEY=0x1 \
  ghcr.io/.../snip-36-prover-backend:1.1.3 \
  prove virtual-os --block-number N --tx-json /work/tx_a.json \
  --rpc-url <settings.rpc_url> --output /work/out.proof \
  --strk-fee-token 0x0471…c938d
```

The image *is* the `snip36` CLI (args pass through). dinner reads back
`out.proof` + `out.proof_facts` and returns `{ proof, proof_facts }`. The CLI's
config requires `STARKNET_RPC_URL` + `STARKNET_ACCOUNT_ADDRESS` +
`STARKNET_PRIVATE_KEY` to be set; `prove virtual-os` only uses the RPC, so the
account/key are passed as harmless dummies — **the real key never enters the
container**.

## Prerequisites

- **Docker daemon running.** `/health` reports `prover_ready: false` when the
  daemon is unreachable (the backend probes `docker version`), so a healthy
  HTTP service with `prover_ready: false` means "start Docker".
- The image is pullable: `docker pull --platform linux/amd64 <image>`
  (`docker login ghcr.io` first if the package is private).
- The network's `rpc_url` in Settings must return **`state_diff_commitment`** in
  block headers, or proving fails with `missing field state_diff_commitment`.
  In practice this means a **~v0.10 endpoint** — several 0.8/0.9 nodes omit the
  field (e.g. `rpc.starknet.lava.build`, and `sepolia.nodes.starknet.org` at
  spec 0.8.1). Verified working with Alchemy `v0_10` **mainnet** (0.10.2) and
  **sepolia** (0.10.2). **Note:** the RPC is read from dinner's per-network
  Settings — it is *not* part of the prove payload and dinner has no bundled node.
- First run pulls the image. With Docker Desktop's Rosetta emulation, a proof is
  ~30 s; jobs are async regardless.

## Removal (clean)

1. Delete `src/docker_prover.rs`.
2. In `src/lib.rs`: remove `pub mod docker_prover;` and the `"docker" =>` arm in
   `build_state`.
3. Optionally drop `prover_backend` from `Config` / the `DINNER_PROVER` env.

Nothing else references it.
