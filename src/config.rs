//! Process-level config from env. Per-network proving config (RPC + remote
//! prover URLs/keys) is NOT here — that's user-editable [`crate::settings`],
//! persisted to disk under `data_dir`.

pub struct Config {
    /// Where the localhost daemon binds. Default `127.0.0.1:9909`.
    pub bind_addr: String,
    /// Which prover backend to use (`DINNER_PROVER`): `remote` (default; a
    /// configured remote prover, else mock — internally `CompanionProver`),
    /// `native` (local CLI), or `docker` (x86_64 container). Legacy value
    /// `companion` is still accepted (treated as `remote`).
    pub prover_backend: String,
    /// Simulated proving delay for the mock fallback, ms (`DINNER_MOCK_PROVE_MS`).
    pub mock_prove_ms: u64,
    /// Directory for settings + storage (`DINNER_DATA_DIR`).
    pub data_dir: String,
}

impl Config {
    pub fn from_env() -> Self {
        fn var(k: &str, d: &str) -> String {
            std::env::var(k).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| d.to_string())
        }
        Config {
            bind_addr: var("DINNER_BIND", "127.0.0.1:9909"),
            prover_backend: var("DINNER_PROVER", "remote"),
            mock_prove_ms: var("DINNER_MOCK_PROVE_MS", "3000").parse().unwrap_or(3000),
            data_dir: var("DINNER_DATA_DIR", &default_data_dir()),
        }
    }
}

/// `$DINNER_DATA_DIR` default: `~/.dinner`, falling back to `./data`.
fn default_data_dir() -> String {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    match home {
        Some(h) if !h.is_empty() => format!("{h}/.dinner"),
        _ => "./data".to_string(),
    }
}
