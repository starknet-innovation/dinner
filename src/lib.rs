//! dinner library — the generic proving companion's HTTP core, reused by the
//! headless binary (`src/main.rs`) and the Tauri desktop app (`desktop/`).
//!
//! You hand it an opaque payload; it proves on-device and returns the proof.
//! Everything is payload-agnostic and sits above one seam, [`Prover`].

pub mod config;
pub mod jobs;
pub mod prover;
pub mod state;

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};

pub use config::Config;
pub use jobs::{Activity, Job, JobStatus, Jobs};
pub use prover::{MockProver, Prover, ProveRequest, ProveResult};
pub use state::AppState;

/// Build shared state with the configured prover backend (mock today).
pub fn build_state(cfg: Config) -> AppState {
    let prover: Arc<dyn Prover> = match cfg.prover_backend.as_str() {
        // Real backends slot in here, e.g. "snip36-x86" => Arc::new(...).
        _ => Arc::new(MockProver::from_config(&cfg)),
    };
    AppState { cfg: Arc::new(cfg), prover, jobs: Arc::new(Jobs::new()) }
}

/// The generic prove API router (for external web-app clients).
pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);
    Router::new()
        .route("/health", get(health))
        .route("/v1/prove", post(prove))
        .route("/v1/prove/jobs", post(prove))
        .route("/v1/prove/jobs/:id", get(prove_job))
        .route("/v1/activity", get(activity))
        .layer(cors)
        .with_state(state)
}

/// Bind and serve until shutdown.
pub async fn serve(state: AppState, bind: &str) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(bind).await?;
    axum::serve(listener, router(state)).await
}

/// Enqueue a payload and prove it in the background. Shared by the HTTP route
/// and the desktop app's "test prove" command. Returns the job id.
pub async fn enqueue_prove(state: &AppState, payload: Value, label: Option<String>) -> String {
    let job_id = state.jobs.create(label.clone()).await;
    let st = state.clone();
    let jid = job_id.clone();
    tokio::spawn(async move {
        st.jobs.set_status(&jid, JobStatus::Proving).await;
        match st.prover.prove(ProveRequest { payload, label }).await {
            Ok(out) => st.jobs.succeed(&jid, out.proof).await,
            Err(e) => st.jobs.fail(&jid, e).await,
        }
    });
    job_id
}

// ── HTTP handlers ───────────────────────────────────────────────────────────

/// Capability probe — the badge a consumer reads to decide local-vs-remote.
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
/// Body: `{ "payload": <any>, "label"?: string }`, or any object (treated as the
/// payload itself). Returns `202 {job_id, status, status_url}`.
async fn prove(State(st): State<AppState>, Json(body): Json<Value>) -> impl IntoResponse {
    let (payload, label) = match body.get("payload") {
        Some(p) => (
            p.clone(),
            body.get("label").and_then(|v| v.as_str()).map(|s| s.to_string()),
        ),
        None => (body, None),
    };
    let job_id = enqueue_prove(&st, payload, label).await;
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

/// `GET /v1/activity` — recent proof activity for UI feeds.
async fn activity(State(st): State<AppState>) -> Json<Value> {
    Json(json!({ "activity": st.jobs.recent_activity().await }))
}
