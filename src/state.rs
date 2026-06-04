//! Shared application state handed to every route.

use std::sync::Arc;

use crate::config::Config;
use crate::jobs::Jobs;
use crate::prover::Prover;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    /// The proving seam — `MockProver` today, a real backend later.
    pub prover: Arc<dyn Prover>,
    /// Async proving jobs + the UI activity feed.
    pub jobs: Arc<Jobs>,
}
