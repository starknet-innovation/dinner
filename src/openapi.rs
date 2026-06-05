//! The self-describing API document served at `GET /openapi.json`.
//!
//! OpenAPI 3.1 — chosen because it's the most widely understood machine-readable
//! API format, so agents and codegen can consume dinner without bespoke parsing.
//! Hand-authored (not generated) so it stays a single source of truth alongside
//! the routes in `lib.rs`.

use serde_json::{json, Value};

/// Build the OpenAPI 3.1 spec describing dinner's HTTP API.
pub fn spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "dinner — local proving companion",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Hand dinner an opaque payload and a network; it proves the \
payload on-device (or via the network's configured remote prover) and returns \
the proof. Proving is asynchronous: POST a payload to get a job id, then poll \
the job until it succeeds or fails. The payload (and any secret inside it) never \
leaves the machine. Per-network settings (RPC + remote prover + API keys) are \
managed only in the desktop app and are never exposed over this API."
        },
        "servers": [{ "url": "http://127.0.0.1:9909", "description": "local companion" }],
        "paths": {
            "/": {
                "get": {
                    "operationId": "index",
                    "summary": "Self-describing usage",
                    "description": "Point a client/agent at the base URL and GET /: the response explains how to prove (submit + poll), the payload shape, and the rules — no external instructions needed.",
                    "responses": { "200": { "description": "usage" } }
                }
            },
            "/health": {
                "get": {
                    "operationId": "health",
                    "summary": "Capability probe",
                    "description": "Returns the active prover backend, readiness, and version. Use it to detect that the companion is running.",
                    "responses": { "200": { "description": "ok", "content": { "application/json": {
                        "schema": { "$ref": "#/components/schemas/Health" } } } } }
                }
            },
            "/openapi.json": {
                "get": {
                    "operationId": "openapi",
                    "summary": "This document",
                    "responses": { "200": { "description": "OpenAPI spec" } }
                }
            },
            "/v1/prove": {
                "post": {
                    "operationId": "prove",
                    "summary": "Enqueue a proving job",
                    "description": "Proves `payload` for `network` (default `mainnet`). Returns a job id immediately; poll `GET /v1/prove/jobs/{id}` for the result. If the body has no `payload` key, the whole body is treated as the payload.",
                    "requestBody": { "required": true, "content": { "application/json": {
                        "schema": { "$ref": "#/components/schemas/ProveRequest" } } } },
                    "responses": { "202": { "description": "queued", "content": { "application/json": {
                        "schema": { "$ref": "#/components/schemas/JobQueued" } } } } }
                }
            },
            "/v1/prove/jobs": {
                "post": {
                    "operationId": "proveAlias",
                    "summary": "Alias of POST /v1/prove (gateway-compatible clients)",
                    "requestBody": { "required": true, "content": { "application/json": {
                        "schema": { "$ref": "#/components/schemas/ProveRequest" } } } },
                    "responses": { "202": { "description": "queued", "content": { "application/json": {
                        "schema": { "$ref": "#/components/schemas/JobQueued" } } } } }
                }
            },
            "/v1/prove/jobs/{id}": {
                "get": {
                    "operationId": "getJob",
                    "summary": "Poll a proving job",
                    "parameters": [{ "name": "id", "in": "path", "required": true,
                        "schema": { "type": "string" }, "description": "job id from POST /v1/prove" }],
                    "responses": {
                        "200": { "description": "job state", "content": { "application/json": {
                            "schema": { "$ref": "#/components/schemas/Job" } } } },
                        "404": { "description": "unknown job" }
                    }
                }
            },
            "/v1/activity": {
                "get": {
                    "operationId": "activity",
                    "summary": "Recent proof activity",
                    "responses": { "200": { "description": "activity feed", "content": { "application/json": {
                        "schema": { "type": "object", "properties": {
                            "activity": { "type": "array", "items": { "$ref": "#/components/schemas/Activity" } } } } } } } }
                }
            }
        },
        "components": { "schemas": {
            "Health": { "type": "object", "properties": {
                "service": { "type": "string" },
                "version": { "type": "string" },
                "prover": { "type": "string", "description": "active backend: 'native' | 'docker' | 'remote'" },
                "prover_ready": { "type": "boolean" },
                "docs": { "type": "string" }
            } },
            "ProveRequest": { "type": "object", "properties": {
                "payload": {
                    "description": "Payload to prove. For the docker backend: { \"transaction\": <signed invoke-v3 Tx A>, \"block_number\"?: <integer> }. block_number pins the reference block; omit to auto-select (RPC latest − 2). The virtual tx nonce must equal the account nonce at that block."
                },
                "network": { "type": "string", "enum": ["mainnet", "testnet"], "default": "mainnet" },
                "label": { "type": "string", "description": "optional label for the activity feed" }
            } },
            "JobQueued": { "type": "object", "properties": {
                "job_id": { "type": "string" },
                "status": { "type": "string", "const": "queued" },
                "status_url": { "type": "string" }
            } },
            "Job": { "type": "object", "properties": {
                "job_id": { "type": "string" },
                "status": { "type": "string", "enum": ["queued", "proving", "succeeded", "failed"] },
                "label": { "type": "string" },
                "result": {
                    "description": "present when succeeded. For the docker backend: { proof: string, proof_facts: string[], l2_to_l1_messages: [{from_address, to_address, payload}] }"
                },
                "error": { "type": "string", "description": "present when failed" }
            } },
            "Activity": { "type": "object", "properties": {
                "seq": { "type": "integer" },
                "job_id": { "type": "string" },
                "status": { "type": "string", "enum": ["queued", "proving", "succeeded", "failed"] },
                "label": { "type": "string" }
            } }
        } }
    })
}
