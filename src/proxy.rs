//! Reverse proxy: anything this daemon doesn't handle locally is forwarded to
//! the shared remote backend. That's every read path (leaderboard, factory,
//! tx-status, rounds) — the user runs no indexer; only the privacy-sensitive
//! proving happens on-device.

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::state::AppState;

/// Max proxied request body. Reads are tiny; proving payloads are handled by
/// local routes, not here.
const MAX_BODY: usize = 1024 * 1024;

/// Fallback handler — forward `{method, path?query, body}` to `UPSTREAM_BACKEND`
/// and stream back its status + body.
pub async fn proxy_to_upstream(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if st.cfg.upstream_backend.is_empty() {
        return (
            StatusCode::BAD_GATEWAY,
            "dinner: no UPSTREAM_BACKEND configured (read proxy disabled)",
        )
            .into_response();
    }

    let method = req.method().clone();
    let path_q = req
        .uri()
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/")
        .to_string();
    let content_type = req.headers().get(header::CONTENT_TYPE).cloned();

    let body = match axum::body::to_bytes(req.into_body(), MAX_BODY).await {
        Ok(b) => b,
        Err(_) => return (StatusCode::PAYLOAD_TOO_LARGE, "body too large").into_response(),
    };

    let url = format!("{}{}", st.cfg.upstream_backend.trim_end_matches('/'), path_q);
    let mut rb = st.http.request(method, &url).body(body.to_vec());
    if let Some(ct) = content_type {
        rb = rb.header(reqwest::header::CONTENT_TYPE, ct.as_bytes());
    }

    match rb.send().await {
        Ok(resp) => {
            let status = resp.status();
            let ct = resp.headers().get(reqwest::header::CONTENT_TYPE).cloned();
            let bytes = resp.bytes().await.unwrap_or_default();
            let mut builder = Response::builder().status(status.as_u16());
            if let Some(ct) = ct {
                builder = builder.header(header::CONTENT_TYPE, ct.as_bytes());
            }
            builder.body(Body::from(bytes)).unwrap_or_else(|_| {
                (StatusCode::BAD_GATEWAY, "bad upstream response").into_response()
            })
        }
        Err(e) => (StatusCode::BAD_GATEWAY, format!("upstream error: {e}")).into_response(),
    }
}
