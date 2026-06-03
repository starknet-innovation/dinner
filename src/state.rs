//! Shared application state handed to every route.

use std::sync::Arc;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    /// One reused client for proxying reads upstream.
    pub http: reqwest::Client,
}
