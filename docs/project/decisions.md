# Decision log

> Append-only record of choices that are costly to reverse or that future work
> must respect. ADR-lite: context → decision → why. Supersede with a new entry;
> don't rewrite history. See [`README.md`](README.md).

---

## 2026-06-04 — dinner is a generic proving companion, not Hexposed-specific

- **Context:** It started as an on-device prover for Hexposed.
- **Decision:** The core proves any opaque payload; app-specific concepts live in
  the consuming app, not the core.
- **Why:** Broad reuse; keeps the core small and the API general.

## 2026-06-04 — Secret stays in the browser (no companion vault)

- **Context:** The companion could hold the user's secret in an OS keychain.
- **Decision:** The browser keeps the secret and sends it inside the payload;
  dinner does not hold a vault (for now).
- **Why:** Simpler, keeps the core generic. A keychain vault remains a possible
  future enhancement.

## 2026-06-04 — Settings are IPC-only, never on HTTP

- **Context:** Settings hold remote-prover API keys. The HTTP server uses
  permissive CORS so any web app can prove.
- **Decision:** Settings/storage management are exposed only over the desktop's
  IPC, never as HTTP routes.
- **Why:** Otherwise any webpage the user visits could read their API keys off
  `localhost`. This is a security boundary — keep it.

## 2026-06-04 — Self-describing API via OpenAPI 3.1

- **Context:** The API should be easy for agents to consume.
- **Decision:** Serve a hand-authored OpenAPI 3.1 document at `GET /openapi.json`
  (`src/openapi.rs`) as the single source of truth for the HTTP contract.
- **Why:** Most widely understood machine-readable API format; hand-authored so it
  stays colocated with and accountable to the routes.

## 2026-06-04 — Real proving must run on x86_64  ⚠️ SUPERSEDED 2026-06-05

> **Wrong.** See the 2026-06-05 entry below. It was dependency skew, not arch.

- **Context:** stwo 2.2.0 proofs generated on **arm64** are rejected by mainnet's
  verifier; only the **x86_64** build verifies.
- **Decision:** Proving must run on **x86_64** (native on Intel/Win/Linux, or
  emulated on Apple Silicon). Revisit native arm64 once the upstream stwo arm64
  bug is fixed.
- **Why:** Correctness — only x86_64 proofs verify.
- **See also:** the wider prover-toolchain notes for the root-cause analysis.

## 2026-06-04 — dinner never handles private keys (signed transactions only)

- **Context:** Proving needs no signing — a transaction is signed once when
  built, and the prover only validates/executes it. The container's CLI requires
  account/key env vars only because of a shared config (used by `submit`).
- **Decision:** dinner **never** holds, accepts, stores, or passes a Starknet
  private key. Callers submit **already-signed** transactions; backends reject
  unsigned ones. Any key-requiring upstream surface is satisfied with dummies,
  never a real key. (Remote-prover **API keys** in settings are auth tokens, not
  signing keys, and are a separate concern.)
- **Why:** Minimizes blast radius — a compromised dinner can't move funds or
  impersonate an account; it can only prove what it's handed. Keep this invariant
  when wiring any new backend or consumer.
- **Enforced by:** `src/docker_prover.rs` rejects txs with no `signature` and
  passes `0x1` dummies for the account/key.

## 2026-06-04 — Use the x86_64 Docker image as the interim backend  ⚠️ SUPERSEDED 2026-06-05

> Docker is now a **fallback**, not the primary path. See the 2026-06-05 entry.

- **Context:** We want real mainnet-valid proofs now; a bundled native x86_64
  prover (the longer-term self-contained path) isn't built yet.
- **Decision:** Add a **Docker** backend that runs the official x86_64 prover
  image, as a temporary route. Keep it **fully isolated** in one module
  (`src/docker_prover.rs`), selected by `DINNER_PROVER=docker`, with documented
  one-step removal.
- **Why:** Unblocks real proving immediately without coupling the generic core to
  Docker.
- **See also:** [`../reference/docker-prover.md`](../reference/docker-prover.md).

## 2026-06-05 — It was dependency skew, not arch; native is the primary backend

- **Context:** The Sepolia/mainnet `INVALID_PROOF` rejections were blamed on
  arm64 (the two 2026-06-04 entries above). That was **wrong**. The real cause:
  the prover stack (`deps/sequencer`) is a one-time **side-clone** set up in May
  at tag RC.3 — invisible to `git` afterward (`git pull` doesn't touch it). The
  repo's pin moved to RC.6 and StarkWare upgraded the Sepolia verifier's circuit
  format, but nothing re-read that pin on the machine, so it was proving with a
  **May (RC.3) snapshot against a June (RC.6) verifier**. The Docker image worked
  because it was *both* x86_64 *and* current (1.1.3/RC.6); the local binary failed
  because it was *both* arm64 *and* stale — the variable was version, not arch.
- **Decision:** **Native is the primary backend** (`DINNER_PROVER=native`,
  `src/native_prover.rs`) — runs the local `snip36` CLI directly, no Docker, on
  the user's own arch. **Docker stays as an optional fallback** for hosts without
  a native prover stack. Both share [`src/snip36.rs`].
- **Why:** Achieves the original self-contained, no-Docker goal. Verified: a
  native **arm64** prove of a real mainnet tx produced a ~398 KB proof in ~30 s
  with the mainnet-accepted SNOS hash (`0x3e98c2d7…`), no container.
- **Operational lesson:** the prover stack isn't a tracked dependency. After a
  repo pin bump, re-provision the side-clone (`deps/sequencer` → matching tag) and
  rebuild — `git pull` alone leaves you on a stale snapshot with no version hint
  in the error.

## 2026-06-17 — Ship the RC.6 (PROOF0) prover, built from source, in releases

- **Context:** The release pipeline (`v0.1.0`) must bundle a prover whose proofs
  the **deployed Starknet Sepolia gateway verifier accepts**. Pinning the latest
  backend release (`v1.2.1` / `deps-v5`) produced proofs **rejected on-chain**
  (node error code 69, "proof field invalid"). Root cause: `deps-v5` bumped the
  sequencer `PRIVACY-0.14.2-RC.6` → commit `ac43943…`, moving the prover **ahead of
  the gateway (still RC.6)**. The proof-envelope version differs — RC.6 emits
  **PROOF0**, the newer stack emits **PROOF1** — and the live gateway only accepts
  PROOF0. Same skew class as the 2026-06-05 RC.3-vs-RC.6 entry, one tier up. (The
  gateway is expected to stay on RC.6 for the foreseeable future.)
- **Complication:** `v1.1.3` (RC.6 / PROOF0) is the verifier-compatible release,
  but its **prebuilt** binaries bake the CI build path for `sierra-compile` via the
  compile-time `env!("RUNTIME_ACCESSIBLE_OUT_DIR")`, so a *relocated* bundle fails
  `Failed to compile Sierra to Casm: No such file or directory`. The relative-path
  runner fix only exists in the newer `ac43943` sequencer — which is PROOF1.
- **Decision:** Bundle **v1.1.3 (RC.6 / PROOF0)**, **built from source** in CI, with
  a minimal patch (`desktop/scripts/patch-sequencer-relocatable.py`) that rewrites
  `out_dir()` in `apollo_compile_to_{casm,native}` to resolve `sierra-compile`
  relative to `current_exe()` (its sibling in the staged bundle) instead of the
  baked path. Backports relocatability **without** `ac43943`'s refactor (which would
  reintroduce PROOF1). Pinned in `desktop/scripts/prover-pin.env`; staged by
  `desktop/scripts/stage-prover-source.sh`. See [`../reference/release.md`].
- **Why:** Only RC.6/PROOF0 verifies on the live Sepolia gateway today; the patch
  makes a self-contained, relocatable bundle from it (no Docker, no separate runtime).
- **Verified (on-chain):** the shipped v0.1.0 `.app`, run from a relocated path,
  proved PROOF0; that proof was submitted in a SNIP-36 proof-carrying
  `verify_move_forward` and **ACCEPTED_ON_L2 / SUCCEEDED** on Sepolia (tx
  `0x62b1a2e7…`). The whole prove→submit→verify round-trip ran key-safe via the
  strkd wallet.
- **Cost:** ~30-40 min/platform from-source CI build. `stage-prover-prebuilt.sh`
  (lightweight download) is retained for a future verifier that accepts PROOF1.
- **Rule (future work must respect):** the bundled prover version tracks the
  **deployed verifier**, not "latest." Before bumping the pin past v1.1.3, confirm
  the new version's proofs are accepted on-chain (prove + proof-carrying verify on
  Sepolia) — a version ahead of the gateway is rejected with no version hint.
