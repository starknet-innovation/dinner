//! The proving seam — generic.
//!
//! `dinner` proves whatever opaque payload it is handed; the active backend is
//! the only thing that understands the payload's meaning. The core (routes,
//! jobs, UI) is payload-agnostic. Today everything runs on [`MockProver`] so the
//! companion is fully exercisable; a real on-device backend (e.g. the x86_64
//! SNIP-36 / stwo prover) swaps in here later with no route/UI changes.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::config::Config;

/// A request to prove an opaque payload. The payload never leaves this machine;
/// the backend interprets it (a signed virtual tx, a program+input, etc.).
#[derive(Clone, Debug)]
pub struct ProveRequest {
    /// Opaque payload — a black box to the core.
    pub payload: Value,
    /// Optional caller label for the activity feed (e.g. `"snip36:disclose"`).
    pub label: Option<String>,
}

/// The proof the backend produced. Opaque to the core — shape is the backend's
/// concern (e.g. `{ proof, proof_facts, … }` for SNIP-36).
#[derive(Clone, Debug)]
pub struct ProveResult {
    pub proof: Value,
}

/// The single plug-point. `MockProver` now; real backend later.
#[async_trait]
pub trait Prover: Send + Sync {
    /// Prove the payload on this machine and return the opaque proof.
    async fn prove(&self, req: ProveRequest) -> Result<ProveResult, String>;

    /// Backend identifier surfaced in `/health` and the UI (e.g. `mock`).
    fn kind(&self) -> &'static str;

    /// Whether this backend can produce real (verifiable) proofs right now.
    fn ready(&self) -> bool;
}

/// Simulates a real backend (a proving delay + a deterministic fake proof) so
/// the whole companion works without a proving toolchain.
pub struct MockProver {
    pub delay_ms: u64,
}

impl MockProver {
    pub fn from_config(cfg: &Config) -> Self {
        MockProver { delay_ms: cfg.mock_prove_ms }
    }
}

/// Deterministic hex string from an input (mock only).
fn fake_hex(prefix: &str, input: &str) -> String {
    let mut h = DefaultHasher::new();
    prefix.hash(&mut h);
    input.hash(&mut h);
    let a = h.finish();
    let mut h2 = DefaultHasher::new();
    a.hash(&mut h2);
    input.hash(&mut h2);
    format!("0x{a:016x}{:016x}", h2.finish())
}

#[async_trait]
impl Prover for MockProver {
    async fn prove(&self, req: ProveRequest) -> Result<ProveResult, String> {
        // Simulate the on-device proving cost (the real thing is seconds–minutes).
        tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
        let proof = fake_hex("proof", &req.payload.to_string());
        Ok(ProveResult {
            proof: json!({
                "proof": proof,
                "proof_facts": [fake_hex("fact", &proof)],
                "mock": true,
            }),
        })
    }

    fn kind(&self) -> &'static str {
        "mock"
    }

    fn ready(&self) -> bool {
        true
    }
}
