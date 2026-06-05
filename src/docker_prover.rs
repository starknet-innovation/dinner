//! Docker prover backend — runs the official x86_64 SNIP-36 / stwo prover image.
//!
//! A **fallback** backend: useful when a native prover stack isn't available
//! locally. The native backend ([`crate::native_prover`]) is preferred — it
//! needs no Docker. Backend-independent logic lives in [`crate::snip36`].
//!
//! ── To remove the Docker route entirely ──────────────────────────────────────
//!   1. Delete this file (`src/docker_prover.rs`).
//!   2. In `src/lib.rs`: remove `pub mod docker_prover;` and the `"docker" =>`
//!      arm in `build_state`.
//!   3. Optionally drop the `docker` option from `Config`/`DINNER_PROVER`.
//! Nothing else references it.
//! ─────────────────────────────────────────────────────────────────────────────
//!
//! Payload contract + result shape: see [`crate::snip36`] / docs.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;

use crate::prover::{Prover, ProveRequest, ProveResult};
use crate::settings::SettingsStore;
use crate::snip36;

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
}

#[async_trait]
impl Prover for DockerProver {
    async fn prove(&self, req: ProveRequest) -> Result<ProveResult, String> {
        let inp = snip36::preflight(&self.settings, &self.http, &req).await?;

        let dir = std::env::temp_dir().join(format!(
            "dinner-prove-{}-{}",
            std::process::id(),
            self.seq.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).map_err(|e| format!("workdir: {e}"))?;
        std::fs::write(dir.join("tx_a.json"), serde_json::to_string(&inp.tx).unwrap_or_default())
            .map_err(|e| format!("write tx: {e}"))?;

        // The image IS the snip36 CLI (args pass through); /work is our mount.
        let mut cmd = tokio::process::Command::new("docker");
        cmd.arg("run")
            .arg("--rm")
            .arg("--platform")
            .arg(&self.platform)
            .arg("-v")
            .arg(format!("{}:/work", dir.display()));
        for (k, v) in snip36::prove_env(&inp) {
            cmd.arg("-e").arg(format!("{k}={v}"));
        }
        cmd.arg(&self.image).args([
            "prove",
            "virtual-os",
            "--block-number",
            &inp.block_number.to_string(),
            "--tx-json",
            "/work/tx_a.json",
            "--rpc-url",
            &inp.rpc_url,
            "--output",
            "/work/out.proof",
            "--strk-fee-token",
            inp.strk,
        ]);

        let result = run_and_parse(cmd, &dir, "is Docker running?").await;
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    fn kind(&self) -> &'static str {
        "docker"
    }

    /// Reflect actual Docker reachability so `/health` doesn't claim ready while
    /// the daemon is down.
    fn ready(&self) -> bool {
        std::process::Command::new("docker")
            .args(["version", "--format", "{{.Server.Version}}"])
            .output()
            .map(|o| o.status.success() && !o.stdout.trim_ascii().is_empty())
            .unwrap_or(false)
    }
}

/// Run a configured `prove virtual-os` command and parse its outputs from `dir`.
pub(crate) async fn run_and_parse(
    mut cmd: tokio::process::Command,
    dir: &std::path::Path,
    launch_hint: &str,
) -> Result<ProveResult, String> {
    let output = cmd
        .output()
        .await
        .map_err(|e| format!("failed to launch prover ({launch_hint}): {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "prover exited {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    snip36::parse_outputs(dir)
}
