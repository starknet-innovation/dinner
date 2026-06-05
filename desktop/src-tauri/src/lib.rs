//! dinner desktop (Tauri 2). Wraps the generic `dinner` core: starts its HTTP
//! server (so external web apps can prove on `localhost`) on a background task,
//! and exposes IPC commands for the app's own UI — Status, Activity, a test
//! prove — plus a system tray.

use dinner::{build_state, enqueue_prove, serve, Activity, AppState, Config, Settings, StorageStats};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State, WindowEvent};

/// Show + focus the main window (from the tray icon or its menu).
fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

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
    Ok(enqueue_prove(&st, serde_json::json!({ "demo": true }), Some("ui:test".into()), "mainnet".into()).await)
}

/// Current per-network settings (RPC + remote prover + API keys). Trusted IPC
/// only — these carry secrets and are never exposed over the HTTP server.
#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let settings = state.settings.clone();
    Ok(settings.get().await)
}

/// Replace + persist settings.
#[tauri::command]
async fn set_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let store = state.settings.clone();
    store.update(settings).await.map_err(|e| e.to_string())
}

/// Aggregate storage usage (records + bytes).
#[tauri::command]
async fn storage_stats(state: State<'_, AppState>) -> Result<StorageStats, String> {
    Ok(state.storage.stats())
}

/// Metadata for every generated proof, newest first (Activity list).
#[tauri::command]
async fn list_proofs(state: State<'_, AppState>) -> Result<Vec<dinner::ProofSummary>, String> {
    Ok(state.storage.list())
}

/// Full record (payload + proof + metadata) for one proof — Activity detail view.
#[tauri::command]
async fn proof_detail(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<Option<dinner::ProofRecord>, String> {
    Ok(state.storage.get_record(&job_id))
}

/// Delete all stored payloads/proofs; returns how many records were removed.
#[tauri::command]
async fn clear_storage(state: State<'_, AppState>) -> Result<u64, String> {
    Ok(state.storage.clear())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Closing the window hides it instead of quitting — the app keeps
        // running in the menu bar and is reopened from the tray.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .setup(|app| {
            // macOS: run as a menu-bar accessory — no Dock icon, no app switcher.
            #[cfg(target_os = "macos")]
            let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // If a prover bundle shipped with the app (staged by
            // scripts/stage-prover.sh into resources/prover), point the native
            // backend at it — so a packaged app proves with no external checkout.
            // Skipped if DINNER_SNIP36_BIN is already set; in dev (no bundle) this
            // is a no-op and NativeProver falls back to its sibling-checkout default.
            if std::env::var("DINNER_SNIP36_BIN").is_err() {
                if let Ok(res) = app.path().resource_dir() {
                    // Tauri's exact resource layout varies by version/config, so
                    // try both the mapped dest and the glob-preserved path.
                    for prover in [res.join("prover"), res.join("resources/prover")] {
                        let bin = prover.join("snip36");
                        if bin.exists() {
                            std::env::set_var("DINNER_SNIP36_BIN", &bin);
                            std::env::set_var("DINNER_SNIP36_WORK_DIR", &prover);
                            break;
                        }
                    }
                }
            }

            // Build state now (after resolving the bundled prover path).
            let cfg = Config::from_env();
            let bind = cfg.bind_addr.clone();
            let state = build_state(cfg);
            app.manage(state.clone());

            // Serve the generic prove API to external clients on a background task.
            let st = state.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = serve(st, &bind).await {
                    eprintln!("dinner server error: {e}");
                }
            });

            // Menu-bar tray: left-click shows the window; right-click opens a
            // menu with Open / Quit.
            let open = MenuItemBuilder::with_id("open", "Open dinner").build(app)?;
            let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
            let menu = MenuBuilder::new(app).items(&[&open, &quit]).build()?;
            let tray = TrayIconBuilder::with_id("dinner-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .icon_as_template(false)
                .tooltip("dinner")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "quit" => app.exit(0),
                    "open" => show_main(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            // Keep the tray alive for the app's lifetime — if this handle drops,
            // the menu-bar icon is removed.
            app.manage(tray);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status,
            activity,
            test_prove,
            get_settings,
            set_settings,
            storage_stats,
            clear_storage,
            list_proofs,
            proof_detail
        ])
        .run(tauri::generate_context!())
        .expect("error while running dinner desktop");
}
