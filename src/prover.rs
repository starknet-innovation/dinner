//! The proving seam — the single plug-point for "build now, real proving later".
//!
//! Everything above this trait (routes, jobs, UI) is prover-agnostic. Today the
//! app runs on [`MockProver`], which simulates the real lifecycle (a proving
//! delay, a derived player_id, a fake Tx B hash) so the whole companion works
//! end-to-end. Swapping in the real x86_64 prover later is a one-line change in
//! `main.rs` — no route or UI changes.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use crate::config::Config;

/// What we're proving. Drives the player-facing label + which call is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProofKind {
    Join,
    Disclose,
}

impl ProofKind {
    pub fn label(self) -> &'static str {
        match self {
            ProofKind::Join => "join",
            ProofKind::Disclose => "disclose",
        }
    }
}

/// A prove-and-relay request. The `secret` stays on this machine; `payload` is
/// the raw request body (SNIP-9 outside-execution for join, `{positions,…}` for
/// disclose) the real prover will reconstruct Tx A from.
#[derive(Clone, Debug)]
pub struct ProveRequest {
    pub kind: ProofKind,
    pub secret: String,
    pub payload: Value,
}

/// The outcome the routes surface to the web app: the public player id
/// (`Poseidon([secret])`) and the broadcast Tx B hash. No proof bytes or secret
/// leave this struct's producer.
#[derive(Clone, Debug)]
pub struct ProofOutput {
    pub player_id: String,
    pub tx_hash: String,
}

/// The plug-point. `MockProver` now; `LocalProver`-backed impl later.
#[async_trait]
pub trait Prover: Send + Sync {
    /// Prove Tx A locally and relay Tx B. Returns the player id + Tx B hash.
    async fn prove_and_submit(&self, req: ProveRequest) -> Result<ProofOutput, String>;

    /// The public player id (`Poseidon([secret])`) for a secret — cheap, no
    /// proving. Lets routes answer immediately and tag jobs before proving.
    fn player_id(&self, secret: &str) -> String;

    /// Short identifier surfaced in `/health` and the UI (e.g. "mock", "local-x86_64").
    fn kind(&self) -> &'static str;

    /// Whether this prover can actually produce mainnet-valid proofs right now.
    fn ready(&self) -> bool;
}

/// Simulates the real prover so the app is fully exercisable without a working
/// toolchain. Derives a deterministic (fake but stable) player_id from the
/// secret and a deterministic fake tx hash, after a configurable delay.
pub struct MockProver {
    /// Simulated proving time, ms (env `DINNER_MOCK_PROVE_MS`, default 3000).
    pub delay_ms: u64,
}

impl MockProver {
    pub fn from_config(cfg: &Config) -> Self {
        MockProver { delay_ms: cfg.mock_prove_ms }
    }
}

/// Deterministic 63-hex-nibble felt-ish string from an input (mock only).
fn fake_felt(prefix: &str, input: &str) -> String {
    let mut h = DefaultHasher::new();
    prefix.hash(&mut h);
    input.hash(&mut h);
    let a = h.finish();
    let mut h2 = DefaultHasher::new();
    a.hash(&mut h2);
    input.hash(&mut h2);
    let b = h2.finish();
    format!("0x{a:016x}{b:016x}")
}

#[async_trait]
impl Prover for MockProver {
    async fn prove_and_submit(&self, req: ProveRequest) -> Result<ProofOutput, String> {
        // Simulate the on-device proving cost (the real thing is ~seconds–minutes).
        tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
        Ok(ProofOutput {
            player_id: fake_felt("player", &req.secret),
            tx_hash: fake_felt("txb", &format!("{}:{}", req.kind.label(), req.secret)),
        })
    }

    fn player_id(&self, secret: &str) -> String {
        fake_felt("player", secret)
    }

    fn kind(&self) -> &'static str {
        "mock"
    }

    fn ready(&self) -> bool {
        true
    }
}

// ── Real prover (later) ─────────────────────────────────────────────────────
// Kept compiling so the swap is mechanical. Builds the SDK's LocalProver from
// config; the route already calls `Prover::prove_and_submit`. To go live: add a
// `LocalX86Prover` here that reconstructs Tx A (SNIP-9), proves via the bundled
// x86_64 binary, and relays Tx B — then select it in `main.rs`.

#[allow(dead_code)]
pub fn local_prover_paths(cfg: &Config) -> (PathBuf, Option<PathBuf>) {
    (
        PathBuf::from(&cfg.snip36_bin),
        cfg.snip36_work_dir.clone().map(PathBuf::from),
    )
}
