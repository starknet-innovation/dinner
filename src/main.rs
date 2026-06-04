//! dinner — the Hexposed companion daemon.
//!
//! A small localhost service the player runs on their own machine. Its job is
//! privacy: SNIP-36 proving (which needs the player's secret) happens here,
//! on-device, instead of on a shared server. Everything that isn't sensitive —
//! reads, leaderboard, factory, tx-status — is proxied to the shared backend so
//! the player runs no indexer.
//!
//!   browser ──(secret, on localhost)──► dinner ──prove locally──► relayer ──► L2
//!          └──(reads)──► dinner ──proxy──► shared backend
//!
//! Proving sits behind the [`prover::Prover`] seam: today a [`prover::MockProver`]
//! drives the full flow so the app is buildable end-to-end; the real x86_64
//! prover swaps in later with no route/UI changes.
//!
//! Routes:
//!   GET  /health               capability probe (prover kind/ready, upstream)
//!   POST /v1/join              prove + relay a registration (mock today)
//!   POST /v1/disclose          enqueue an async disclosure job
//!   GET  /v1/disclose/jobs/:id poll a disclosure job
//!   GET  /v1/activity          recent proof activity (UI feed)
//!   *                          proxied to UPSTREAM_BACKEND

mod config;
mod jobs;
mod proxy;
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
use prover::{MockProver, ProofKind, Prover, ProveRequest};
use state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = Config::from_env();
    let bind = cfg.bind_addr.clone();

    // The proving seam. Mock today; swap to the real x86_64 prover here later.
    let prover = Arc::new(MockProver::from_config(&cfg));
    tracing::info!("prover: {} (ready={})", prover.kind(), prover.ready());

    let state = AppState {
        cfg: Arc::new(cfg),
        http: reqwest::Client::new(),
        prover,
        jobs: Arc::new(Jobs::new()),
    };

    // Spike CORS: allow any origin so a locally-served web app can reach us.
    // Tightened to the real web origin + Private-Network preflight when we move
    // to localhost HTTPS.
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/join", post(join_local))
        .route("/v1/disclose", post(disclose_local))
        .route("/v1/disclose/jobs/:id", get(disclose_job))
        .route("/v1/activity", get(activity))
        .fallback(proxy::proxy_to_upstream)
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind).await.expect("bind");
    tracing::info!("dinner listening on http://{bind}");
    axum::serve(listener, app).await.expect("serve");
}

/// Capability probe. The web app pings this to decide local-vs-remote proving;
/// the companion UI reads it for its status badge.
async fn health(State(st): State<AppState>) -> Json<Value> {
    Json(json!({
        "service": "dinner",
        "version": env!("CARGO_PKG_VERSION"),
        "prover": st.prover.kind(),
        "prover_ready": st.prover.ready(),
        "prover_account": st.cfg.prover_account_address,
        "upstream": st.cfg.upstream_backend,
    }))
}

/// Best-effort secret extraction. Browser-held model: the secret arrives either
/// as a top-level `secret` (disclose) or inside the SNIP-9 outside-execution
/// calldata (join). Lenient so the mock flow works with either shape.
fn extract_secret(body: &Value) -> Option<String> {
    if let Some(s) = body.get("secret").and_then(|v| v.as_str()) {
        return Some(s.to_string());
    }
    body.get("outside_execution")
        .and_then(|oe| oe.get("calls"))
        .and_then(|c| c.as_array())
        .and_then(|c| c.first())
        .and_then(|call| call.get("calldata"))
        .and_then(|cd| cd.as_array())
        .and_then(|cd| cd.first())
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// `POST /v1/join` — prove + relay synchronously, return `{player_id, tx_hash}`.
async fn join_local(State(st): State<AppState>, Json(body): Json<Value>) -> impl IntoResponse {
    let Some(secret) = extract_secret(&body) else {
        return (StatusCode::BAD_REQUEST, Json(json!({"error": "no secret in request"})))
            .into_response();
    };
    let player_id = st.prover.player_id(&secret);
    let job_id = st.jobs.create(ProofKind::Join, player_id.clone()).await;
    match st
        .prover
        .prove_and_submit(ProveRequest { kind: ProofKind::Join, secret, payload: body })
        .await
    {
        Ok(out) => {
            st.jobs.finish(&job_id, out.tx_hash.clone()).await;
            (StatusCode::OK, Json(json!({"player_id": out.player_id, "tx_hash": out.tx_hash})))
                .into_response()
        }
        Err(e) => {
            st.jobs.fail(&job_id, e.clone()).await;
            (StatusCode::BAD_GATEWAY, Json(json!({"error": e}))).into_response()
        }
    }
}

/// `POST /v1/disclose` — enqueue, prove in the background, return `202 {job_id, player_id}`.
async fn disclose_local(State(st): State<AppState>, Json(body): Json<Value>) -> impl IntoResponse {
    let Some(secret) = extract_secret(&body) else {
        return (StatusCode::BAD_REQUEST, Json(json!({"error": "no secret in request"})))
            .into_response();
    };
    let player_id = st.prover.player_id(&secret);
    let job_id = st.jobs.create(ProofKind::Disclose, player_id.clone()).await;

    // Background worker: proving → submitting → done.
    let st_bg = st.clone();
    let jid = job_id.clone();
    tokio::spawn(async move {
        let req = ProveRequest { kind: ProofKind::Disclose, secret, payload: body };
        match st_bg.prover.prove_and_submit(req).await {
            Ok(out) => {
                st_bg.jobs.set_status(&jid, JobStatus::Submitting).await;
                tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                st_bg.jobs.finish(&jid, out.tx_hash).await;
            }
            Err(e) => st_bg.jobs.fail(&jid, e).await,
        }
    });

    (StatusCode::ACCEPTED, Json(json!({"job_id": job_id, "player_id": player_id})))
        .into_response()
}

/// `GET /v1/disclose/jobs/:id` — poll a disclosure job.
async fn disclose_job(State(st): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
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
