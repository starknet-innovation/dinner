//! Docker prover backend — runs the official x86_64 SNIP-36 / stwo prover image
//! to produce mainnet-valid proofs on-device.
//!
//! This is the **only** module that knows about Docker or SNIP-36. Everything
//! else in dinner is generic. It is a temporary backend (proving via a container
//! while a native bundled prover is pending) and is designed to be removed
//! cleanly.
//!
//! ── To remove the Docker route entirely ──────────────────────────────────────
//!   1. Delete this file (`src/docker_prover.rs`).
//!   2. In `src/lib.rs`: remove `pub mod docker_prover;` and the `"docker" =>`
//!      arm in `build_state` (leaving the `CompanionProver` default).
//!   3. Optionally drop `prover_backend` from `Config` and `DINNER_PROVER`.
//! Nothing else references it.
//! ─────────────────────────────────────────────────────────────────────────────
//!
//! ## Payload contract
//! `prove(payload)` expects: `{ "transaction": <signed Tx A object>,
//! "block_number"?: <int> }`. The RPC URL comes from the per-network settings;
//! the chain id + STRK fee token are derived from the network. If `block_number`
//! is omitted, the latest block (− 2 for finality) is queried from the RPC.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::prover::{Prover, ProveRequest, ProveResult};
use crate::settings::SettingsStore;

/// STRK fee token (same deterministic address on mainnet and sepolia).
const STRK_FEE_TOKEN: &str = "0x04718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d";

fn net_params(network: &str) -> (&'static str, &'static str) {
    match network {
        "testnet" | "sepolia" => ("SN_SEPOLIA", STRK_FEE_TOKEN),
        _ => ("SN_MAIN", STRK_FEE_TOKEN),
    }
}

pub struct DockerProver {
    settings: Arc<SettingsStore>,
    image: String,
    platform: String,
    http: reqwest::Client,
    seq: AtomicU64,
}

impl DockerProver {
    pub fn new(settings: Arc<SettingsStore>) -> Self {
        fn var(k: &str, d: &str) -> String {
            std::env::var(k).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| d.to_string())
        }
        DockerProver {
            settings,
            image: var(
                "DINNER_DOCKER_IMAGE",
                "ghcr.io/starknet-innovation/snip-36-prover-backend:1.1.3",
            ),
            platform: var("DINNER_DOCKER_PLATFORM", "linux/amd64"),
            http: reqwest::Client::new(),
            seq: AtomicU64::new(0),
        }
    }

    async fn latest_block(&self, rpc: &str) -> Result<u64, String> {
        let body = json!({"jsonrpc":"2.0","id":1,"method":"starknet_blockNumber","params":[]});
        let resp = self
            .http
            .post(rpc)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("rpc blockNumber failed: {e}"))?;
        let v: Value = resp.json().await.map_err(|e| format!("rpc blockNumber decode: {e}"))?;
        v.get("result")
            .and_then(|r| r.as_u64())
            .ok_or_else(|| format!("rpc blockNumber: unexpected response {v}"))
    }
}

#[async_trait]
impl Prover for DockerProver {
    async fn prove(&self, req: ProveRequest) -> Result<ProveResult, String> {
        let net = self.settings.for_network(&req.network).await;
        if net.rpc_url.is_empty() {
            return Err(format!("no RPC URL configured for {} (set it in Settings)", req.network));
        }
        let tx = req
            .payload
            .get("transaction")
            .cloned()
            .ok_or("payload missing `transaction` (the signed Tx A)")?;
        // Invariant: dinner never holds or uses a private key — it proves
        // ALREADY-SIGNED transactions. Reject anything unsigned up front rather
        // than letting the prover fail deep inside the container.
        let signed = tx
            .get("signature")
            .and_then(|s| s.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if !signed {
            return Err(
                "transaction is not signed (missing/empty `signature`); dinner proves \
                 pre-signed transactions only and never signs"
                    .into(),
            );
        }
        let block_number = match req.payload.get("block_number").and_then(|v| v.as_u64()) {
            Some(n) => n,
            None => self.latest_block(&net.rpc_url).await?.saturating_sub(2),
        };
        let (chain_id, strk) = net_params(&req.network);

        // Isolated work dir, mounted into the container for tx-in / proof-out.
        let dir = std::env::temp_dir().join(format!(
            "dinner-prove-{}-{}",
            std::process::id(),
            self.seq.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).map_err(|e| format!("workdir: {e}"))?;
        let result = self.run(&dir, &tx, block_number, &net.rpc_url, chain_id, strk).await;
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    fn kind(&self) -> &'static str {
        "docker"
    }

    /// Reflect actual Docker reachability so `/health` doesn't report ready while
    /// the daemon is down (a quick `docker version` server probe).
    fn ready(&self) -> bool {
        std::process::Command::new("docker")
            .args(["version", "--format", "{{.Server.Version}}"])
            .output()
            .map(|o| o.status.success() && !o.stdout.trim_ascii().is_empty())
            .unwrap_or(false)
    }
}

impl DockerProver {
    async fn run(
        &self,
        dir: &PathBuf,
        tx: &Value,
        block_number: u64,
        rpc_url: &str,
        chain_id: &str,
        strk: &str,
    ) -> Result<ProveResult, String> {
        let tx_path = dir.join("tx_a.json");
        std::fs::write(&tx_path, serde_json::to_string(tx).unwrap_or_default())
            .map_err(|e| format!("write tx: {e}"))?;

        // The image IS the snip36 CLI (args pass through); /work is our mount.
        let mut cmd = tokio::process::Command::new("docker");
        cmd.arg("run")
            .arg("--rm")
            .arg("--platform")
            .arg(&self.platform)
            .arg("-v")
            .arg(format!("{}:/work", dir.display()))
            // The image's CLI config requires these env vars to be present, but
            // `prove virtual-os` only reads RPC + chain id; the account/key are
            // for the `submit` command. We pass DUMMY (`0x1`) values — dinner
            // never holds a private key, and none enters the container. Do not
            // wire a real key here.
            .arg("-e")
            .arg(format!("STARKNET_CHAIN_ID={chain_id}"))
            .arg("-e")
            .arg(format!("STARKNET_RPC_URL={rpc_url}"))
            .arg("-e")
            .arg(format!("STARKNET_STRK_TOKEN={strk}"))
            .arg("-e")
            .arg("STARKNET_ACCOUNT_ADDRESS=0x1")
            .arg("-e")
            .arg("STARKNET_PRIVATE_KEY=0x1")
            .arg(&self.image)
            .args([
                "prove",
                "virtual-os",
                "--block-number",
                &block_number.to_string(),
                "--tx-json",
                "/work/tx_a.json",
                "--rpc-url",
                rpc_url,
                "--output",
                "/work/out.proof",
                "--strk-fee-token",
                strk,
            ]);

        let output = cmd
            .output()
            .await
            .map_err(|e| format!("failed to launch docker (is Docker running?): {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "prover container exited {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        // snip36 writes the proof to --output and facts to `<output>.proof_facts`.
        let proof = std::fs::read_to_string(dir.join("out.proof"))
            .map_err(|e| format!("read proof: {e}"))?
            .trim()
            .to_string();
        let facts: Value = std::fs::read_to_string(dir.join("out.proof_facts"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null);

        Ok(ProveResult { proof: json!({ "proof": proof, "proof_facts": facts }) })
    }
}
