//! Runtime config, all from env (no secrets baked in). Mirrors the backend's
//! local-proving knobs (SNIP36_BIN / PROVING_RPC_URL / CHAIN_NAME / STRK token)
//! so the same toolchain that the backend can run server-side runs here on the
//! user's machine instead.

/// Companion configuration. The proving knobs intentionally match
/// `hexposed-backend`'s `.env` local-proving block.
pub struct Config {
    /// Where the localhost daemon binds. Default `127.0.0.1:9909`.
    pub bind_addr: String,
    /// Base URL of the shared remote backend. Every route this daemon does NOT
    /// handle locally (reads, leaderboard, tx-status, factory) is proxied here,
    /// so the user doesn't run an indexer.
    pub upstream_backend: String,

    // ── Local proving toolchain (see hexposed-sdk LocalProver) ──────────────
    /// Path to the `snip36` binary.
    pub snip36_bin: String,
    /// Working dir to run `snip36` from (must contain its `deps/`).
    pub snip36_work_dir: Option<String>,
    /// Optional `.env` passed through to `snip36`.
    pub snip36_env: Option<String>,
    /// Chain RPC used to read nonce + reference block.
    pub starknet_rpc_url: String,
    /// RPC the prover reads state from (often a separate archival full node).
    pub proving_rpc_url: String,
    /// Chain id string, e.g. `SN_MAIN`.
    pub chain_name: String,
    /// STRK fee-token address for the virtual OS.
    pub strk_token: String,
    /// Directory for tx/proof artifacts.
    pub output_dir: String,

    /// The account that signs the virtual Tx A on this machine. The web app
    /// must use THIS as the SNIP-9 OutsideExecution `caller` (exact-match
    /// caller check), exactly as it uses the remote backend's `prover_account`.
    pub prover_account_address: String,

    /// Simulated proving delay for `MockProver`, ms (`DINNER_MOCK_PROVE_MS`).
    pub mock_prove_ms: u64,
}

impl Config {
    pub fn from_env() -> Self {
        fn var(k: &str, d: &str) -> String {
            std::env::var(k).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| d.to_string())
        }
        fn opt(k: &str) -> Option<String> {
            std::env::var(k).ok().filter(|s| !s.is_empty())
        }
        Config {
            bind_addr: var("DINNER_BIND", "127.0.0.1:9909"),
            upstream_backend: var("UPSTREAM_BACKEND", ""),
            snip36_bin: var("SNIP36_BIN", ""),
            snip36_work_dir: opt("SNIP36_WORK_DIR"),
            snip36_env: opt("SNIP36_ENV"),
            starknet_rpc_url: var("STARKNET_RPC_URL", "https://api.cartridge.gg/x/starknet/mainnet"),
            proving_rpc_url: var("PROVING_RPC_URL", ""),
            chain_name: var("CHAIN_NAME", "SN_MAIN"),
            strk_token: var(
                "STRK_TOKEN",
                "0x04718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d",
            ),
            output_dir: var("DINNER_OUTPUT_DIR", "output"),
            prover_account_address: var("PROVER_ACCOUNT_ADDRESS", ""),
            mock_prove_ms: var("DINNER_MOCK_PROVE_MS", "3000").parse().unwrap_or(3000),
        }
    }

    /// True when the local prover is configured and the binary actually exists.
    /// The web app reads this via `/health` to decide local-vs-remote proving.
    pub fn prover_ready(&self) -> bool {
        !self.snip36_bin.is_empty()
            && std::path::Path::new(&self.snip36_bin).exists()
            && !self.proving_rpc_url.is_empty()
    }
}
