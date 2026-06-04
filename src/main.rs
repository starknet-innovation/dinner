//! dinner — headless binary. Runs the generic proving companion's HTTP server
//! with no UI. The desktop app (`desktop/`) reuses the same library core.

use dinner::{build_state, serve, Config};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = Config::from_env();
    let bind = cfg.bind_addr.clone();
    let state = build_state(cfg);
    tracing::info!("prover backend: {} (ready={})", state.prover.kind(), state.prover.ready());
    tracing::info!("dinner listening on http://{bind}");

    if let Err(e) = serve(state, &bind).await {
        eprintln!("serve error: {e}");
        std::process::exit(1);
    }
}
