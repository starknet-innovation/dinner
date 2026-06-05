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
            http: snip36::http_client(),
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
///
/// Runs the CLI in its own process group (unix) with a timeout
/// (`DINNER_PROVE_TIMEOUT_SECS`, default 900): on timeout or failure the whole
/// group is killed, so the runner the CLI spawns can't outlive the job and leak
/// its port. Recognized failures get a friendly message via `classify_prover_error`.
pub(crate) async fn run_and_parse(
    mut cmd: tokio::process::Command,
    dir: &std::path::Path,
    launch_hint: &str,
) -> Result<ProveResult, String> {
    let secs: u64 = std::env::var("DINNER_PROVE_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(900);

    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    cmd.kill_on_drop(true); // reap the direct child if we bail
    #[cfg(unix)]
    cmd.process_group(0); // child leads its own group so we can reap grandchildren

    let child = cmd.spawn().map_err(|e| format!("failed to launch prover ({launch_hint}): {e}"))?;
    #[cfg(unix)]
    let pgid = child.id().map(|p| p as i32);
    #[cfg(unix)]
    let kill_group = || {
        if let Some(pg) = pgid {
            unsafe { libc::kill(-pg, libc::SIGKILL) };
        }
    };

    let output = match tokio::time::timeout(std::time::Duration::from_secs(secs), child.wait_with_output()).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Err(format!("prover wait failed: {e}")),
        Err(_) => {
            #[cfg(unix)]
            kill_group();
            return Err(format!("prover timed out after {secs}s (killed)"));
        }
    };

    if !output.status.success() {
        // Reap any runner the CLI may have orphaned on failure.
        #[cfg(unix)]
        kill_group();
        return Err(snip36::classify_prover_error(&String::from_utf8_lossy(&output.stderr)));
    }
    snip36::parse_outputs(dir)
}
