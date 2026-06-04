//! Shared application state handed to every route.

use std::sync::Arc;

use crate::config::Config;
use crate::jobs::Jobs;
use crate::prover::Prover;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    /// One reused client for proxying reads upstream.
    pub http: reqwest::Client,
    /// The proving seam — `MockProver` today, real x86_64 prover later.
    pub prover: Arc<dyn Prover>,
    /// Async proving jobs + the UI activity feed.
    pub jobs: Arc<Jobs>,
}
