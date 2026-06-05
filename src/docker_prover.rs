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
//!
//! ```json
//! {
//!   "transaction": { /* signed invoke-v3 Tx A */ },
//!   "block_number": 1234567          // optional integer; omit to auto-select
//!                                    // (RPC latest − 2). The virtual tx's
//!                                    // nonce must match the account nonce at
//!                                    // this exact block.
//! }
//! ```
//!
//! The RPC URL comes from the per-network Settings (not the payload). The chain
//! id and STRK fee token are derived from the `network` field.
//!
//! ## Result shape
//!
//! ```json
//! {
//!   "proof":            "base64-zstd stwo proof blob",
//!   "proof_facts":      ["0x…", …],   // 8 public output felts; [2] = SNOS hash
//!   "l2_to_l1_messages": [            // messages the contract emitted; [] if none
//!     { "from_address": "0x…", "to_address": "0x…", "payload": ["0x…", …] }
//!   ]
//! }
//! ```

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::prover::{Prover, ProveRequest, ProveResult};
use crate::settings::SettingsStore;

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
        let v: Value = self
            .http
            .post(rpc)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("rpc blockNumber failed: {e}"))?
            .json()
            .await
            .map_err(|e| format!("rpc blockNumber decode: {e}"))?;
        v.get("result")
            .and_then(|r| r.as_u64())
            .ok_or_else(|| format!("rpc blockNumber: unexpected response {v}"))
    }

    /// Preflight: fetch the account nonce at `block` and check it matches the
    /// tx nonce. Saves a ~1-minute proof round-trip when the nonce is wrong.
    async fn check_nonce(&self, rpc: &str, tx: &Value, block: u64) -> Result<(), String> {
        let sender = match tx.get("sender_address").and_then(|v| v.as_str()) {
            Some(s) => s.to_string(),
            None => return Ok(()), // can't check without a sender
        };
        let tx_nonce = match tx.get("nonce").and_then(|v| v.as_str()) {
            Some(s) => s.to_string(),
            None => return Ok(()),
        };
        let block_id = json!({"block_number": block});
        let body = json!({
            "jsonrpc": "2.0", "id": 1,
            "method": "starknet_getNonce",
            "params": [block_id, sender]
        });
        let v: Value = self
            .http
            .post(rpc)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("rpc getNonce failed: {e}"))?
            .json()
            .await
            .map_err(|e| format!("rpc getNonce decode: {e}"))?;
        let chain_nonce = match v.get("result").and_then(|r| r.as_str()) {
            Some(n) => n.to_string(),
            None => return Ok(()), // RPC didn't return a nonce; let the prover surface any error
        };
        // Compare as hex integers (strip 0x, parse).
        let parse_hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
        if let (Some(a), Some(b)) = (parse_hex(&tx_nonce), parse_hex(&chain_nonce)) {
            if a != b {
                return Err(format!(
                    "nonce mismatch: virtual tx has nonce {tx_nonce} but account \
                     {sender} had nonce {chain_nonce} at block {block}. \
                     The virtual tx nonce must equal the account nonce at the \
                     reference block, not just the current nonce."
                ));
            }
        }
        Ok(())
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
        // ALREADY-SIGNED transactions. Reject anything unsigned up front.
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

        // Nonce preflight — catches the most common "Unexpected nonce" failure
        // before spending ~1 minute on a proof that will be rejected.
        self.check_nonce(&net.rpc_url, &tx, block_number).await?;

        let (chain_id, strk) = net_params(&req.network);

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

        let mut cmd = tokio::process::Command::new("docker");
        cmd.arg("run")
            .arg("--rm")
            .arg("--platform")
            .arg(&self.platform)
            .arg("-v")
            .arg(format!("{}:/work", dir.display()))
            // `prove virtual-os` only uses the RPC + chain id. account/key are
            // for `submit` only; pass dummy 0x1 values — no real key enters the
            // container. Do not change this.
            .arg("-e").arg(format!("STARKNET_CHAIN_ID={chain_id}"))
            .arg("-e").arg(format!("STARKNET_RPC_URL={rpc_url}"))
            .arg("-e").arg(format!("STARKNET_STRK_TOKEN={strk}"))
            .arg("-e").arg("STARKNET_ACCOUNT_ADDRESS=0x1")
            .arg("-e").arg("STARKNET_PRIVATE_KEY=0x1")
            .arg(&self.image)
            .args([
                "prove", "virtual-os",
                "--block-number", &block_number.to_string(),
                "--tx-json", "/work/tx_a.json",
                "--rpc-url", rpc_url,
                "--output", "/work/out.proof",
                "--strk-fee-token", strk,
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

        let proof = std::fs::read_to_string(dir.join("out.proof"))
            .map_err(|e| format!("read proof: {e}"))?
            .trim()
            .to_string();

        let facts: Value = std::fs::read_to_string(dir.join("out.proof_facts"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null);

        // The CLI writes L2→L1 messages to `<output>.raw_messages.json` when the
        // virtual tx emits any. Read them so callers don't have to reconstruct
        // the messages from proof_facts and re-verify the hash themselves.
        let messages: Value = std::fs::read_to_string(dir.join("out.raw_messages.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("l2_to_l1_messages").cloned())
            .unwrap_or(Value::Array(vec![]));

        Ok(ProveResult {
            proof: json!({
                "proof":             proof,
                "proof_facts":       facts,
                "l2_to_l1_messages": messages,
            }),
        })
    }
}
