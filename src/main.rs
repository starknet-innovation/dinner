//! dinner — a generic local proving companion.
//!
//! A small localhost service the user runs on their own machine. You hand it an
//! opaque payload; it proves that payload **on-device** and hands back the proof,
//! whatever the payload means. The payload (and any secret inside it) never
//! leaves the machine. dinner is not tied to any one app — SNIP-36/Hexposed is
//! just one consumer.
//!
//!   any web app ──(payload, on localhost)──► dinner ──prove on-device──► proof
//!
//! Proving sits behind the [`prover::Prover`] seam: today a [`prover::MockProver`]
//! drives the full flow so the app is buildable end-to-end; a real on-device
//! backend (e.g. x86_64 SNIP-36/stwo) swaps in later with no route/UI changes.
//!
//! Routes:
//!   GET  /health             backend kind/ready, version
//!   POST /v1/prove           enqueue a proving job → {job_id, status, status_url}
//!   POST /v1/prove/jobs      alias of the above (gateway-compatible clients)
//!   GET  /v1/prove/jobs/:id  poll a job → {status, result?, error?}
//!   GET  /v1/activity        recent proof activity (UI feed)

mod config;
mod jobs;
mod prover;
mod state;

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::EnvFilter;

use config::Config;
use jobs::{JobStatus, Jobs};
use prover::{MockProver, Prover, ProveRequest};
use state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = Config::from_env();
    let bind = cfg.bind_addr.clone();

    // The proving seam. Mock today; select/construct a real backend here later
    // (keyed off cfg.prover_backend) — routes and UI are unaffected.
    let prover: Arc<dyn Prover> = match cfg.prover_backend.as_str() {
        _ => Arc::new(MockProver::from_config(&cfg)),
    };
    tracing::info!("prover backend: {} (ready={})", prover.kind(), prover.ready());

    let state = AppState { cfg: Arc::new(cfg), prover, jobs: Arc::new(Jobs::new()) };

    // Spike CORS: any origin so a locally-served web app can reach us. Tightened
    // to the configured web origin + Private-Network preflight for release.
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/prove", post(prove))
        .route("/v1/prove/jobs", post(prove))
        .route("/v1/prove/jobs/:id", get(prove_job))
        .route("/v1/activity", get(activity))
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind).await.expect("bind");
    tracing::info!("dinner listening on http://{bind}");
    axum::serve(listener, app).await.expect("serve");
}

/// Capability probe — the badge a consumer reads to decide local-vs-remote proving.
async fn health(State(st): State<AppState>) -> Json<Value> {
    Json(json!({
        "service": "dinner",
        "version": env!("CARGO_PKG_VERSION"),
        "prover": st.prover.kind(),
        "prover_ready": st.prover.ready(),
    }))
}

/// `POST /v1/prove` — enqueue an opaque payload, prove in the background.
///
/// Body: either `{ "payload": <any>, "label"?: string }`, or any object — which
/// is then treated as the payload itself. Returns `202 {job_id, status, status_url}`.
async fn prove(State(st): State<AppState>, Json(body): Json<Value>) -> impl IntoResponse {
    let (payload, label) = match body.get("payload") {
        Some(p) => (
            p.clone(),
            body.get("label").and_then(|v| v.as_str()).map(|s| s.to_string()),
        ),
        None => (body, None),
    };

    let job_id = st.jobs.create(label.clone()).await;

    // Background worker: queued → proving → succeeded/failed.
    let st_bg = st.clone();
    let jid = job_id.clone();
    tokio::spawn(async move {
        st_bg.jobs.set_status(&jid, JobStatus::Proving).await;
        match st_bg.prover.prove(ProveRequest { payload, label }).await {
            Ok(out) => st_bg.jobs.succeed(&jid, out.proof).await,
            Err(e) => st_bg.jobs.fail(&jid, e).await,
        }
    });

    (
        StatusCode::ACCEPTED,
        Json(json!({
            "job_id": job_id,
            "status": "queued",
            "status_url": format!("/v1/prove/jobs/{job_id}"),
        })),
    )
        .into_response()
}

/// `GET /v1/prove/jobs/:id` — poll a proving job.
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

/// `GET /v1/activity` — recent proof activity for the companion UI feed.
async fn activity(State(st): State<AppState>) -> Json<Value> {
    Json(json!({ "activity": st.jobs.recent_activity().await }))
}
