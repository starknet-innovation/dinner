//! Runtime config, all from env (no secrets baked in).
//!
//! `dinner` is a generic local proving companion: it proves whatever opaque
//! payload it is given. The core config is backend-agnostic; the fields under
//! "prover backend" are consumed only by a concrete backend (e.g. the SNIP-36 /
//! stwo prover) once one is plugged in behind the [`crate::prover::Prover`] seam.

pub struct Config {
    /// Where the localhost daemon binds. Default `127.0.0.1:9909`.
    pub bind_addr: String,
    /// CORS allow-origin for browser callers. Default `*` (tighten for release).
    pub web_origin: String,
    /// Which prover backend to use: `mock` (default) or a real one later.
    pub prover_backend: String,
    /// Simulated proving delay for the mock backend, ms (`DINNER_MOCK_PROVE_MS`).
    pub mock_prove_ms: u64,

    // ── Prover-backend config (inert until a real backend is selected) ──────
    /// Path to the prover binary (e.g. the bundled `stwo-run-and-prove`/`snip36`).
    pub prover_bin: String,
    /// Working dir to run the prover from (must contain its `deps/`).
    pub prover_work_dir: Option<String>,
    /// RPC the prover reads chain state from.
    pub proving_rpc_url: String,
    /// Directory for proof/work artifacts.
    pub output_dir: String,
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
            web_origin: var("DINNER_WEB_ORIGIN", "*"),
            prover_backend: var("DINNER_PROVER", "mock"),
            mock_prove_ms: var("DINNER_MOCK_PROVE_MS", "3000").parse().unwrap_or(3000),
            prover_bin: var("PROVER_BIN", ""),
            prover_work_dir: opt("PROVER_WORK_DIR"),
            proving_rpc_url: var("PROVING_RPC_URL", ""),
            output_dir: var("DINNER_OUTPUT_DIR", "output"),
        }
    }
}
