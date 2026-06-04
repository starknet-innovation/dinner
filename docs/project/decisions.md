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

## 2026-06-04 — Real proving must run on x86_64; no Docker

- **Context:** stwo 2.2.0 proofs generated on **arm64** are rejected by mainnet's
  verifier; only the **x86_64** build verifies. The user wants a self-contained,
  easy-install app (no Docker).
- **Decision:** The real on-device backend will bundle an **x86_64** prover and
  run it natively (Intel/Win/Linux) or under **Rosetta 2** on Apple Silicon — not
  via Docker. Revisit native arm64 once the upstream stwo arm64 bug is fixed.
- **Why:** Correctness (only x86_64 verifies) + a self-contained install story.
- **See also:** the wider prover-toolchain notes for the root-cause analysis.
