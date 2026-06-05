//! dinner library — the generic proving companion's HTTP core, reused by the
//! headless binary (`src/main.rs`) and the Tauri desktop app (`desktop/`).
//!
//! Hand it an opaque payload + a network; it proves on-device (or via the
//! network's configured remote prover) and returns the proof. Every job's
//! payload, proof, and metadata are persisted to local [`storage`].

pub mod config;
pub mod docker_prover;
pub mod jobs;
pub mod native_prover;
pub mod openapi;
pub mod prover;
pub mod settings;
pub mod snip36;
pub mod state;
pub mod storage;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};

pub use config::Config;
pub use jobs::{Activity, Job, JobStatus, Jobs};
pub use prover::{CompanionProver, Prover, ProveRequest, ProveResult};
pub use settings::{NetworkConfig, Settings, SettingsStore};
pub use state::AppState;
pub use storage::{ProofRecord, ProofSummary, Storage, StorageStats};

/// Build shared state: load settings + open storage under `data_dir`, and wire
/// the network-aware prover.
pub fn build_state(cfg: Config) -> AppState {
    let data_dir = PathBuf::from(&cfg.data_dir);
    let settings = Arc::new(SettingsStore::load(data_dir.join("settings.json")));
    let storage = Arc::new(Storage::new(data_dir.join("storage")));
    // Seed the job counter past existing records so ids (and `<job_id>.json`
    // filenames) don't collide with — and overwrite — prior proofs after a restart.
    let next_seq = storage.max_seq().map_or(0, |m| m + 1);
    // Backend: the persisted Settings toggle wins; otherwise the DINNER_PROVER
    // env / default. Chosen once at startup, so a settings change applies on
    // restart.
    let backend = {
        let s = settings.prover_backend_blocking();
        if s.is_empty() { cfg.prover_backend.clone() } else { s }
    };
    let prover: Arc<dyn Prover> = match backend.as_str() {
        "native" => Arc::new(native_prover::NativeProver::new(settings.clone())),
        "docker" => Arc::new(docker_prover::DockerProver::new(settings.clone())),
        _ => Arc::new(CompanionProver::new(settings.clone(), cfg.mock_prove_ms)),
    };
    AppState { cfg: Arc::new(cfg), prover, jobs: Arc::new(Jobs::new(next_seq)), settings, storage }
}

/// The generic prove API router (for external clients). Secrets (settings) are
/// never exposed here — settings management is desktop-IPC only.
pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);
    Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .route("/openapi.json", get(openapi_json))
        .route("/v1/prove", post(prove))
        .route("/v1/prove/jobs", post(prove))
        .route("/v1/prove/jobs/:id", get(prove_job))
        .route("/v1/activity", get(activity))
        .layer(cors)
        .with_state(state)
}

pub async fn serve(state: AppState, bind: &str) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(bind).await?;
    axum::serve(listener, router(state)).await
}

fn unix_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// Enqueue a payload and prove it in the background. Times the proof, persists a
/// full [`ProofRecord`] (payload + proof + metadata), and updates the job/feed.
/// Shared by the HTTP route and the desktop "test prove" command.
pub async fn enqueue_prove(
    state: &AppState,
    payload: Value,
    label: Option<String>,
    network: String,
) -> String {
    let job_id = state.jobs.create(label.clone()).await;
    let st = state.clone();
    let jid = job_id.clone();
    tokio::spawn(async move {
        st.jobs.set_status(&jid, JobStatus::Proving).await;
        let created_at_ms = unix_ms();
        let started = std::time::Instant::now();
        let res = st
            .prover
            .prove(ProveRequest { payload: payload.clone(), label: label.clone(), network: network.clone() })
            .await;
        let prove_ms = started.elapsed().as_millis();

        let mut rec = ProofRecord {
            job_id: jid.clone(),
            label,
            network,
            created_at_ms,
            prove_ms,
            status: String::new(),
            payload,
            proof: None,
            error: None,
        };
        match res {
            Ok(out) => {
                st.jobs.succeed(&jid, out.proof.clone()).await;
                rec.status = "succeeded".into();
                rec.proof = Some(out.proof);
            }
            Err(e) => {
                st.jobs.fail(&jid, e.clone()).await;
                rec.status = "failed".into();
                rec.error = Some(e);
            }
        }
        st.storage.save(&rec);
    });
    job_id
}

// ── HTTP handlers ───────────────────────────────────────────────────────────

async fn health(State(st): State<AppState>) -> Json<Value> {
    let s = st.settings.get().await;
    Json(json!({
        "service": "dinner",
        "version": env!("CARGO_PKG_VERSION"),
        "prover": st.prover.kind(),
        "prover_ready": st.prover.ready(),
        "data_dir": st.cfg.data_dir,
        "pid": std::process::id(),
        // Non-secret config echo so you can tell which process/config is on this
        // port. Host only (the full rpc_url may embed an API key) — never keys.
        "networks": {
            "mainnet": net_info(&s.mainnet),
            "testnet": net_info(&s.testnet),
        },
        "docs": "/openapi.json",
        "usage": "/",
    }))
}

/// Non-secret view of a network's config for `/health`.
fn net_info(c: &NetworkConfig) -> Value {
    json!({
        "rpc_host": host_of(&c.rpc_url),
        "rpc_configured": !c.rpc_url.is_empty(),
        "remote_prover_host": host_of(&c.prover_url),
        "remote_prover_configured": !c.prover_url.is_empty(),
    })
}

/// Host[:port] of a URL — scheme/path/query dropped, so no embedded key leaks.
fn host_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("").to_string()
}

/// `GET /` — self-describing usage, so a client/agent pointed at the base URL
/// learns how to prove with no external instructions.
async fn index() -> Json<Value> {
    Json(json!({
        "service": "dinner",
        "description": "Local proving companion: submit a signed Starknet transaction, \
                        poll for the proof. dinner never signs and holds no keys — it \
                        proves what you hand it.",
        "version": env!("CARGO_PKG_VERSION"),
        "health": "/health",
        "spec": "/openapi.json",
        "how_to_prove": {
            "step_1_submit": {
                "method": "POST",
                "path": "/v1/prove",
                "body": {
                    "network": "mainnet | testnet",
                    "payload": {
                        "transaction": "<signed invoke-v3 tx object>",
                        "block_number": "<optional integer reference block>"
                    }
                },
                "returns": "{ job_id, status: \"queued\", status_url }"
            },
            "step_2_poll": {
                "method": "GET",
                "path": "/v1/prove/jobs/{job_id}",
                "until": "status is \"succeeded\" or \"failed\"",
                "on_success": "result = { proof, proof_facts, l2_to_l1_messages }",
                "on_failure": "error (string)"
            }
        },
        "rules": [
            "Send an ALREADY-SIGNED transaction — dinner never signs and never needs a private key.",
            "The RPC is dinner's own per-network setting, not a payload field; there is no bundled node.",
            "block_number is optional; if you set it, the tx nonce must equal the account nonce at that block."
        ]
    }))
}

/// `GET /openapi.json` — machine-readable API description for agents/clients.
async fn openapi_json() -> Json<Value> {
    Json(openapi::spec())
}

/// `POST /v1/prove` — enqueue an opaque payload for a network, prove in background.
///
/// Body: `{ "payload": <any>, "network"?: "mainnet"|"testnet", "label"?: string }`,
/// or any object (treated as the payload, network defaults to `mainnet`).
async fn prove(State(st): State<AppState>, Json(body): Json<Value>) -> impl IntoResponse {
    let network = body
        .get("network")
        .and_then(|v| v.as_str())
        .unwrap_or("mainnet")
        .to_string();
    let label = body.get("label").and_then(|v| v.as_str()).map(|s| s.to_string());
    let payload = match body.get("payload") {
        Some(p) => p.clone(),
        None => body.clone(),
    };

    let job_id = enqueue_prove(&st, payload, label, network).await;
    let status_url = format!("/v1/prove/jobs/{job_id}");
    (
        StatusCode::ACCEPTED,
        Json(json!({
            "job_id": job_id,
            "status": "queued",
            "status_url": status_url,
            "next": format!("GET {status_url} until status is \"succeeded\" or \"failed\""),
        })),
    )
        .into_response()
}

async fn prove_job(State(st): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    match st.jobs.get(&id).await {
        Some(job) => (StatusCode::OK, Json(json!(job))).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"error": format!("unknown job {id}")})),
        )
            .into_response(),
    }
}

async fn activity(State(st): State<AppState>) -> Json<Value> {
    Json(json!({ "activity": st.jobs.recent_activity().await }))
}
