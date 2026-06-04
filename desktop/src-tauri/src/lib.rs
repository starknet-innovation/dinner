//! dinner desktop (Tauri 2). Wraps the generic `dinner` core: starts its HTTP
//! server (so external web apps can prove on `localhost`) on a background task,
//! and exposes IPC commands for the app's own UI — Status, Activity, a test
//! prove — plus a system tray.

use dinner::{build_state, enqueue_prove, serve, Activity, AppState, Config};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, State};

/// Backend status for the UI's Status panel.
#[tauri::command]
async fn status(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "prover": state.prover.kind(),
        "ready": state.prover.ready(),
        "version": env!("CARGO_PKG_VERSION"),
        "bind": state.cfg.bind_addr,
        "url": format!("http://{}", state.cfg.bind_addr),
    }))
}

/// Recent proof activity for the UI's Activity feed.
#[tauri::command]
async fn activity(state: State<'_, AppState>) -> Result<Vec<Activity>, String> {
    let jobs = state.jobs.clone();
    Ok(jobs.recent_activity().await)
}

/// Enqueue a throwaway proof so the user can see the pipeline run.
#[tauri::command]
async fn test_prove(state: State<'_, AppState>) -> Result<String, String> {
    let st = (*state).clone();
    Ok(enqueue_prove(&st, serde_json::json!({ "demo": true }), Some("ui:test".into())).await)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cfg = Config::from_env();
    let bind = cfg.bind_addr.clone();
    let state = build_state(cfg);

    tauri::Builder::default()
        .manage(state.clone())
        .setup(move |app| {
            // Serve the generic prove API to external clients on a background task.
            let st = state.clone();
            let b = bind.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = serve(st, &b).await {
                    eprintln!("dinner server error: {e}");
                }
            });

            // System tray: Open / Quit.
            let open = MenuItemBuilder::with_id("open", "Open dinner").build(app)?;
            let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
            let menu = MenuBuilder::new(app).items(&[&open, &quit]).build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "quit" => app.exit(0),
                    "open" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![status, activity, test_prove])
        .run(tauri::generate_context!())
        .expect("error while running dinner desktop");
}
