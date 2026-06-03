//! The local proving seam. Constructs the SDK's [`LocalProver`] from our config
//! and proves a virtual Tx A on this machine — the whole reason the companion
//! exists: the secret in the Tx A calldata never leaves the device, and only
//! the resulting proof + facts are handed to the relayer to broadcast Tx B.
//!
//! Not yet wired to a route — `/v1/join` and `/v1/disclose` will call this once
//! the SNIP-9 reconstruction is ported from `hexposed-backend/src/join.rs`.
//! Present now so the `native` proving toolchain is compiled and proven to
//! integrate in this crate.

use std::path::PathBuf;

use hexposed_sdk::{LocalProver, Proof, Prover, SdkError, VirtualTx};

use crate::config::Config;

/// Build a [`LocalProver`] from companion config + the signer key for Tx A.
///
/// `private_key_hex` is the key that signs the (never-broadcast) virtual Tx A —
/// the dedicated prover account, NOT the player's wallet. It signs the SNIP-9
/// `execute_from_outside_v2` wrapper whose inner call carries the secret.
pub fn build_local_prover(cfg: &Config, private_key_hex: String) -> LocalProver {
    LocalProver {
        snip36_bin: PathBuf::from(&cfg.snip36_bin),
        env_file: cfg.snip36_env.clone().map(PathBuf::from),
        rpc_url: cfg.starknet_rpc_url.clone(),
        proving_rpc_url: cfg.proving_rpc_url.clone(),
        strk_token: cfg.strk_token.clone(),
        chain_id: cfg.chain_name.clone(),
        private_key_hex,
        output_dir: PathBuf::from(&cfg.output_dir),
        work_dir: cfg.snip36_work_dir.clone().map(PathBuf::from),
    }
}

/// Prove a virtual transaction locally. Thin wrapper kept here so the route
/// handlers stay declarative once they're ported.
#[allow(dead_code)]
pub async fn prove(cfg: &Config, vtx: &VirtualTx, private_key_hex: String) -> Result<Proof, SdkError> {
    build_local_prover(cfg, private_key_hex).prove(vtx).await
}
