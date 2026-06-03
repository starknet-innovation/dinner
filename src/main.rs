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
//! Routes:
//!   GET  /health           capability probe (the web app pings this to choose
//!                          local-vs-remote proving)
//!   POST /v1/join          [TODO] prove + relay a registration locally
//!   POST /v1/disclose      [TODO] prove + relay a disclosure locally
//!   *                      proxied to UPSTREAM_BACKEND

mod config;
mod proxy;
mod prover;
mod state;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::EnvFilter;

use config::Config;
use state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = Config::from_env();
    let bind = cfg.bind_addr.clone();
    let ready = cfg.prover_ready();
    let state = AppState { cfg: Arc::new(cfg), http: reqwest::Client::new() };

    // Spike CORS: allow any origin so a locally-served web app can reach us.
    // To be tightened to the real web origin + Private-Network preflight when we
    // move to localhost HTTPS.
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/join", post(join_local))
        .route("/v1/disclose", post(disclose_local))
        .fallback(proxy::proxy_to_upstream)
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind).await.expect("bind");
    tracing::info!("dinner listening on http://{bind} (prover_ready={ready})");
    axum::serve(listener, app).await.expect("serve");
}

/// Capability probe. The web app pings this; if it answers with
/// `prover_ready=true`, the app routes proving here and shows the local badge.
async fn health(State(st): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "service": "dinner",
        "version": env!("CARGO_PKG_VERSION"),
        "prover": "local",
        "prover_ready": st.cfg.prover_ready(),
        "prover_account": st.cfg.prover_account_address,
        "upstream": st.cfg.upstream_backend,
    }))
}

// ── Local proving routes — port targets ────────────────────────────────────
// These will reconstruct the SNIP-9 virtual Tx A (see hexposed-backend
// src/join.rs / src/disclose.rs), call `prover::prove`, and hand the resulting
// proof to the relayer (or upstream backend) to broadcast Tx B. Stubbed for now
// so the route surface is fixed and the data flow can be wired incrementally.

async fn join_local() -> impl IntoResponse {
    not_wired("join")
}

async fn disclose_local() -> impl IntoResponse {
    not_wired("disclose")
}

fn not_wired(what: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({
            "error": format!("dinner: local /v1/{what} not wired yet (spike scaffold)"),
            "hint": "port SNIP-9 reconstruction from hexposed-backend, then call prover::prove",
        })),
    )
}
