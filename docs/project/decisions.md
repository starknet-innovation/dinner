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

## 2026-06-04 — Real proving must run on x86_64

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

## 2026-06-04 — Use the x86_64 Docker image as the interim backend

- **Context:** We want real mainnet-valid proofs now; a bundled native x86_64
  prover (the longer-term self-contained path) isn't built yet.
- **Decision:** Add a **Docker** backend that runs the official x86_64 prover
  image, as a temporary route. Keep it **fully isolated** in one module
  (`src/docker_prover.rs`), selected by `DINNER_PROVER=docker`, with documented
  one-step removal — so swapping to the bundled native prover later is clean.
- **Why:** Unblocks real proving immediately without coupling the generic core to
  Docker. Supersedes the earlier "no Docker" stance *for the interim only*; the
  end goal is still a bundled native prover (Backlog).
- **See also:** [`../reference/docker-prover.md`](../reference/docker-prover.md).
