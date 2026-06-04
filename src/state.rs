//! Shared application state handed to every route and IPC command.

use std::sync::Arc;

use crate::config::Config;
use crate::jobs::Jobs;
use crate::prover::Prover;
use crate::settings::SettingsStore;
use crate::storage::Storage;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    /// The proving seam — network-aware (remote when configured, else mock).
    pub prover: Arc<dyn Prover>,
    /// Async proving jobs + the UI activity feed.
    pub jobs: Arc<Jobs>,
    /// User-editable per-network settings (RPC + remote prover + keys).
    pub settings: Arc<SettingsStore>,
    /// Local store of payloads, proofs, and proof metadata.
    pub storage: Arc<Storage>,
}
