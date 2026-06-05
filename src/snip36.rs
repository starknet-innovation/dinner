//! Shared SNIP-36 proving helpers used by both the native and docker backends.
//!
//! Backend-independent logic lives here so the two backends can't drift on the
//! important parts (nonce preflight, output parsing, the env the CLI needs). The
//! only thing the backends do differently is *how* they invoke `snip36 prove
//! virtual-os` (a local binary vs a container).

use std::path::Path;

use serde_json::{json, Value};

use crate::prover::{ProveRequest, ProveResult};
use crate::settings::SettingsStore;

pub const STRK_FEE_TOKEN: &str =
    "0x04718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d";

/// `(chain_id, strk_fee_token)` for a network name.
pub fn net_params(network: &str) -> (&'static str, &'static str) {
    match network {
        "testnet" | "sepolia" => ("SN_SEPOLIA", STRK_FEE_TOKEN),
        _ => ("SN_MAIN", STRK_FEE_TOKEN),
    }
}

/// Validated, backend-independent inputs for one prove.
pub struct ProveInputs {
    pub tx: Value,
    pub block_number: u64,
    pub chain_id: &'static str,
    pub strk: &'static str,
    pub rpc_url: String,
}

/// Validate the request and resolve the reference block + nonce, independent of
/// which backend will run the prover. Returns a clear error early (before any
/// ~minute-long proof) on the common failures.
pub async fn preflight(
    settings: &SettingsStore,
    http: &reqwest::Client,
    req: &ProveRequest,
) -> Result<ProveInputs, String> {
    let net = settings.for_network(&req.network).await;
    if net.rpc_url.is_empty() {
        return Err(format!("no RPC URL configured for {} (set it in Settings)", req.network));
    }

    let tx = req
        .payload
        .get("transaction")
        .cloned()
        .ok_or("payload missing `transaction` (the signed Tx A)")?;

    // Invariant: dinner never signs — reject unsigned transactions up front.
    let signed = tx
        .get("signature")
        .and_then(|s| s.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    if !signed {
        return Err("transaction is not signed (missing/empty `signature`); dinner proves \
                    pre-signed transactions only and never signs"
            .into());
    }

    let block_number = match req.payload.get("block_number").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => latest_block(http, &net.rpc_url).await?.saturating_sub(2),
    };

    check_nonce(http, &net.rpc_url, &tx, block_number).await?;

    let (chain_id, strk) = net_params(&req.network);
    Ok(ProveInputs { tx, block_number, chain_id, strk, rpc_url: net.rpc_url })
}

/// The env vars the `snip36` CLI's shared config requires. `prove virtual-os`
/// only uses RPC + chain id; account/key are for `submit`, so they're dummy
/// `0x1` values — no real key is ever needed (dinner holds none).
pub fn prove_env(inp: &ProveInputs) -> Vec<(&'static str, String)> {
    vec![
        ("STARKNET_CHAIN_ID", inp.chain_id.to_string()),
        ("STARKNET_RPC_URL", inp.rpc_url.clone()),
        ("STARKNET_STRK_TOKEN", inp.strk.to_string()),
        ("STARKNET_ACCOUNT_ADDRESS", "0x1".to_string()),
        ("STARKNET_PRIVATE_KEY", "0x1".to_string()),
    ]
}

/// Read the prover's outputs from `dir` (`out.proof`, `out.proof_facts`,
/// `out.raw_messages.json`) into the result shape callers consume.
pub fn parse_outputs(dir: &Path) -> Result<ProveResult, String> {
    let proof = std::fs::read_to_string(dir.join("out.proof"))
        .map_err(|e| format!("read proof: {e}"))?
        .trim()
        .to_string();
    let facts: Value = std::fs::read_to_string(dir.join("out.proof_facts"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let messages: Value = std::fs::read_to_string(dir.join("out.raw_messages.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("l2_to_l1_messages").cloned())
        .unwrap_or(Value::Array(vec![]));
    Ok(ProveResult {
        proof: json!({ "proof": proof, "proof_facts": facts, "l2_to_l1_messages": messages }),
    })
}

async fn latest_block(http: &reqwest::Client, rpc: &str) -> Result<u64, String> {
    let body = json!({"jsonrpc":"2.0","id":1,"method":"starknet_blockNumber","params":[]});
    let v: Value = http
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

/// Fetch the account nonce at `block` and check it matches the tx nonce — saves
/// a ~minute-long proof when the nonce is wrong.
async fn check_nonce(http: &reqwest::Client, rpc: &str, tx: &Value, block: u64) -> Result<(), String> {
    let (Some(sender), Some(tx_nonce)) = (
        tx.get("sender_address").and_then(|v| v.as_str()),
        tx.get("nonce").and_then(|v| v.as_str()),
    ) else {
        return Ok(()); // can't check without sender + nonce
    };
    let body = json!({
        "jsonrpc":"2.0","id":1,"method":"starknet_getNonce",
        "params":[{"block_number": block}, sender]
    });
    let v: Value = http
        .post(rpc)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("rpc getNonce failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("rpc getNonce decode: {e}"))?;
    let Some(chain_nonce) = v.get("result").and_then(|r| r.as_str()) else {
        return Ok(()); // RPC didn't return a nonce; let the prover surface it
    };
    let parse_hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    if let (Some(a), Some(b)) = (parse_hex(tx_nonce), parse_hex(chain_nonce)) {
        if a != b {
            return Err(format!(
                "nonce mismatch: virtual tx has nonce {tx_nonce} but account {sender} had \
                 nonce {chain_nonce} at block {block}. The virtual tx nonce must equal the \
                 account nonce at the reference block, not just the current nonce."
            ));
        }
    }
    Ok(())
}
