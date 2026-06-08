# Task brief: make dinner resilient to upstream RPC failures

> **Status (2026-06-05):** the dinner-side fixes for all four incidents are
> implemented (commit on `main`): #1 redirect-aware client + status/body error
> context + stderr classification; #2 settings reload-on-change; #3 redacted
> `/health` config echo (host only, never keys); #4 free port per prove (landed
> earlier) + process-group kill + prove timeout.
>
> **Incident 2 root fix — DONE (verified diagnosis):** the fatal path was NOT
> the sync `RpcStateReader` (it already retries 429: `RPCError(StatusCode)`
> Displays as "…429 Too Many Requests", matching its retry list, 3×10s). It was
> the **async** `RpcStorageProofsProvider::fetch_single_proof` in
> `crates/starknet_transaction_prover/src/running/storage_proofs.rs`, which
> called `get_storage_proof().await?` with ZERO retry — one 429 there parses the
> throttle page as JSON → `RPC provider error: expected value at line 1 column 1`
> → prove dies. Patched: exponential-backoff retry (5 tries, 0.5s→8s, env
> `STARKNET_PROVER_RPC_MAX_RETRIES`), skipping deterministic structured JSON-RPC
> errors via the same downcast as `From<ProviderError>`. Compiles clean against
> the real toolchain (Rust 1.92, starknet-rust 0.17.1). Commit `062bad8` on
> branch `privacy/storage-proofs-rpc-retry` in the `deps/sequencer` side-clone;
> portable patch at `/tmp/storage-proofs-rpc-retry.patch` (applies on tag
> `PRIVACY-0.14.2-RC.6`). **PR blocked:** the crate is on no public branch of
> `starkware-libs/sequencer` — only on `PRIVACY-*` *tags* — so there's no base
> branch to PR against; needs a target (internal repo / privacy branch / hand to
> the crate's Starkware maintainer).
>
> **Not done:** rate-limit/token-bucket and class-fetch caching (brief §2,
> larger follow-ups); Patch B hardening of the sync reader (retry 5xx +
> backoff + Retry-After); a live integration run against a throttled node.

From: the ERC20PrivateVote scaling probe (organigram-protocol-cairo,
`tools/snip36-probe/SCALING_NOTES.md`), 2026-06-05. We drove dinner hard
(virtual `count` txs touching up to 500 accounts) and hit four distinct
operational failures in one afternoon. All four are fixable in dinner or its
prover stack. Real-world incident data below — treat each as a regression
test to encode.

## Incident 1 — `http://` RPC URL silently breaks preflight

**Observed:** testnet `rpc_url` was `http://sepolia.nodes.starknet.org/rpc/v0_10`.
The host 301-redirects to https. reqwest follows 301 by **converting POST to
GET** (per RFC for 301/302), so the JSON-RPC POST became a GET, the node
returned non-JSON, and `check_nonce` (src/snip36.rs ~line 148) failed with
`rpc getNonce decode: error decoding response body` — no hint of the real cause.

**Fixes (any one suffices, all three are cheap):**
1. On settings save AND on load, normalize/validate `rpc_url`: reject or
   upgrade plain `http://` for non-localhost hosts (warn + auto-`https://`).
2. Build the shared `reqwest::Client` with
   `.redirect(reqwest::redirect::Policy::none())` and surface a clear error on
   3xx: "rpc_url redirected (301 → …): JSON-RPC needs the final URL; use https".
3. Error context everywhere a response is decoded: include HTTP status, final
   URL, and the first ~200 bytes of body. `expected value at line 1 column 1`
   with no status/body is undebuggable from the outside.

## Incident 2 — upstream 429s mid-prove kill the whole job (the big one)

**Observed:** proving a tx that touches ~100 accounts makes the OS-runner
fetch state for each (storage, class hashes, storage proofs). The public node
(`sepolia.nodes.starknet.org`) rate-limits: a controlled replay of 150 small
requests got **137× HTTP 429**. One 429 anywhere in input-collection makes the
inner stack fail with `RPC provider error: expected value at line 1 column 1`
(it parses the 429's text body as JSON), the prove dies after minutes of work,
and the error that reaches dinner's job is an opaque internal one.

**Where:** the failing client is in the prover stack dinner shells out to
(snip-36-prover-backend → deps; surfaced via `snip36 prove virtual-os`,
crates/snip36-cli/src/commands/prove.rs:339). dinner can't fix the client
itself, but owns the orchestration. Recommended split:

*In the prover stack's RPC provider (root fix):*
- Treat HTTP 429 and 5xx as **retryable**: exponential backoff + jitter
  (e.g. 5 tries, 0.5s→8s), honoring `Retry-After` when present.
- Treat non-JSON bodies as retryable transport errors (they ARE the 429 page),
  and include status + body snippet in the terminal error after retries.
- Bound request concurrency / add a small token-bucket rate limit on state
  fetches, configurable via env (e.g. `SNIP36_RPC_MAX_RPS`, default ~10).
  Input-collection is latency-tolerant; smoothing the burst avoids the 429s
  entirely on public nodes.
- Cache immutable fetches (class definitions, class hashes) across a run —
  N accounts sharing one class should fetch the class once, not N times.

*In dinner (mitigation, even before the root fix lands):*
- Per-network **fallback RPC list** in settings (`rpc_urls: [primary,
  fallback…]`): preflight pings the first healthy one and passes it to the CLI.
- A cheap preflight burst-probe is NOT needed; just classify the CLI's exit:
  if stderr matches `RPC provider error|429|Too Many Requests`, mark the job
  error as `upstream RPC throttled — consider a higher-quota RPC in Settings`
  so the user (or driving agent) gets an actionable message instead of a
  backtrace.
- Optional: one automatic re-run of a failed prove when the failure classifies
  as transient (throttle/timeout), with a note in the job record.

## Incident 3 — settings only load at startup

**Observed:** fixing `settings.json` did nothing until the process was
restarted (SettingsStore loads once in `load()`, src/settings.rs:44). Cost us
two confused retry rounds — and the user has to know *which* of possibly
several dinner processes (CLI debug build vs desktop app, both default to
`~/.dinner`) is bound to :9909.

**Fixes:**
- Reload `settings.json` on each `get()` if mtime changed (stat is ~free at
  this request rate), or watch the file. The desktop's IPC writes and external
  edits then behave identically.
- `/health` should include the loaded settings' non-secret fields (rpc_url per
  network, backend kind, data_dir, pid). Today you cannot tell from outside
  which config a running dinner is using — that ambiguity caused a full
  restart-that-didn't-restart loop.

## Incident 4 — crashed prove leaves a stale runner on port 9900

**Observed:** the incident-2 crash orphaned a `starknet_os_runner` listening
on :9900; every subsequent prove failed instantly with `port 9900 is already
in use` (crates/snip36-cli/src/commands/prove.rs:243). The error text tells a
human to `pkill` — automate that instead.

**Fixes:**
- In the CLI: pick an ephemeral port (`--port 0`, read the bound port) instead
  of a fixed 9900, OR on startup detect a listener on 9900 that is a known
  runner binary and kill/reap it (it is always a child of a previous prove).
- In dinner's native prover: run the CLI in a process group and kill the group
  on job failure/timeout so children can't outlive the job
  (src/native_prover.rs — the `tokio::process::Command` spawn site).

## Suggested order

1. Incident 2 retry/backoff + rate-limit in the prover stack — unblocks real
   workloads (this probe stalls at N≈100 of a target ~350 because of it).
2. Incident 4 process-group cleanup — removes the manual-pkill papercut.
3. Incident 3 settings reload + `/health` config echo.
4. Incident 1 URL validation/redirect policy.

Each incident above reproduces deterministically; the scaling probe scripts in
organigram-protocol-cairo `tools/snip36-probe/` (esp. `scaling_probe.py
prove 100` against a throttled public RPC) can serve as an integration check
for incidents 2 and 4.
