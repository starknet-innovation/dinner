# HTTP API reference

> Purpose: the HTTP surface external apps use. The **machine-readable source of
> truth is `GET /openapi.json`** (built in `src/openapi.rs`); this page is the
> human-friendly companion. If they disagree, the code/openapi wins — fix this page.
> Status: current as of 2026-06-04 (commit `bb69635`).

Base URL: `http://127.0.0.1:9909` (configurable via `DINNER_BIND`). Permissive
CORS. No authentication and **no secrets** are served here.

| Method | Path | Purpose |
|---|---|---|
| GET | `/health` | capability probe (backend, readiness, version, docs link) |
| GET | `/openapi.json` | this API as OpenAPI 3.1 |
| POST | `/v1/prove` | enqueue a proving job |
| POST | `/v1/prove/jobs` | alias of `/v1/prove` (gateway-compatible clients) |
| GET | `/v1/prove/jobs/:id` | poll a job |
| GET | `/v1/activity` | recent proof activity |

## Prove

`POST /v1/prove`

```json
{ "payload": { "any": "json" }, "network": "mainnet", "label": "optional" }
```

- `network`: `"mainnet"` (default) or `"testnet"`.
- If the body has no `payload` key, the **whole body** is treated as the payload.

Response `202`:

```json
{ "job_id": "p0", "status": "queued", "status_url": "/v1/prove/jobs/p0" }
```

## Poll

`GET /v1/prove/jobs/:id` → `200`:

```json
{ "job_id": "p0", "status": "succeeded", "label": "demo", "result": { /* proof */ } }
```

`status` ∈ `queued | proving | succeeded | failed`. On failure, `error` is set.
`404` if the id is unknown (jobs are in-memory and lost on restart).

## Example

```sh
ID=$(curl -s -XPOST localhost:9909/v1/prove \
  -d '{"network":"testnet","payload":{"x":1}}' | jq -r .job_id)
curl -s localhost:9909/v1/prove/jobs/$ID | jq
```

## Not on HTTP

Settings (per-network RPC/prover/keys) and storage management are **IPC-only**
(desktop app) — see [`desktop.md`](desktop.md) — because they carry secrets.
