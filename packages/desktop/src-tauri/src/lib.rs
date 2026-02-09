mod logger;
mod recorder;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State, async_runtime};
use tauri_plugin_shell::process::CommandChild;
use tauri_plugin_shell::ShellExt;

use recorder::{
    AudioDeviceInfo, MonitorInfo, RecorderConfig, RecorderManager, RecordingStatus, WindowInfo,
};

#[derive(serde::Serialize)]
struct RecordingEntry {
    path: String,
    filename: String,
    size_bytes: u64,
    created_at: String,
}

#[tauri::command]
fn open_devtools(webview: tauri::Webview) {
    #[cfg(debug_assertions)]
    webview.open_devtools();
}

/// Get the log file path for debugging
#[tauri::command]
fn get_log_path() -> Option<String> {
    logger::get_log_path().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn open_video_preview(
    app: tauri::AppHandle,
    video_path: String,
) -> Result<(), String> {
    let url = format!("/preview?path={}", urlencoding::encode(&video_path));

    // Close existing preview window if any
    if let Some(existing) = app.get_webview_window("video-preview") {
        let _ = existing.close();
    }

    tauri::WebviewWindowBuilder::new(
        &app,
        "video-preview",
        tauri::WebviewUrl::App(url.into()),
    )
    .title("Recording Preview")
    .inner_size(900.0, 640.0)
    .center()
    .decorations(false)
    .build()
    .map_err(|e| e.to_string())?;

    Ok(())
}

// ── Recording commands ──────────────────────────────────────────────

#[tauri::command]
async fn list_recordings(app: tauri::AppHandle) -> Result<Vec<RecordingEntry>, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let recordings_dir = app_data_dir.join("recordings");

    if !recordings_dir.exists() {
        return Ok(Vec::new());
    }

    let mut entries: Vec<RecordingEntry> = Vec::new();

    let read_dir = std::fs::read_dir(&recordings_dir).map_err(|e| e.to_string())?;

    for entry in read_dir {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("mp4") {
            continue;
        }
        let metadata = match std::fs::metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let size_bytes = metadata.len();
        let created_at = metadata
            .created()
            .or_else(|_| metadata.modified())
            .map(|t| {
                let duration = t
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                // Format as ISO 8601 (simplified)
                let secs = duration.as_secs() as i64;
                chrono::DateTime::from_timestamp(secs, 0)
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_default()
            })
            .unwrap_or_default();

        entries.push(RecordingEntry {
            path: path.to_string_lossy().to_string(),
            filename,
            size_bytes,
            created_at,
        });
    }

    // Sort by created_at descending (newest first)
    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    Ok(entries)
}

#[tauri::command]
async fn start_recording(
    config: RecorderConfig,
    recorder: State<'_, RecorderManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));

    recorder.start(config, app_data_dir)
}

#[tauri::command]
async fn stop_recording(
    recorder: State<'_, RecorderManager>,
) -> Result<Option<String>, String> {
    recorder.stop()
}

#[tauri::command]
async fn pause_recording(
    recorder: State<'_, RecorderManager>,
) -> Result<(), String> {
    recorder.pause()
}

#[tauri::command]
async fn resume_recording(
    recorder: State<'_, RecorderManager>,
) -> Result<(), String> {
    recorder.resume()
}

#[tauri::command]
async fn get_recording_status(
    recorder: State<'_, RecorderManager>,
) -> Result<RecordingStatus, String> {
    Ok(recorder.status())
}

#[tauri::command]
async fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    recorder::capture::list_monitors()
}

#[tauri::command]
async fn list_audio_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    recorder::audio::list_audio_devices()
}

#[tauri::command]
async fn list_windows() -> Result<Vec<WindowInfo>, String> {
    recorder::capture::list_windows()
}

// ── App entry ───────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Initialize logger FIRST with fallback location
    // This ensures we can log even if app_data_dir fails
    let log_path = logger::init_early();
    logger::info(&format!("Early log initialized at: {}", log_path.display()));

    let sidecar_child: Arc<Mutex<Option<CommandChild>>> = Arc::new(Mutex::new(None));
    let sidecar_child_for_setup = Arc::clone(&sidecar_child);
    let sidecar_child_for_events = Arc::clone(&sidecar_child);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(RecorderManager::new())
        .setup(move |app| {
            logger::info("Tauri setup starting...");

            // Get app data directory
            let app_data_dir = match app.path().app_data_dir() {
                Ok(dir) => {
                    logger::info(&format!("App data directory: {}", dir.display()));
                    dir
                }
                Err(e) => {
                    logger::error(&format!("Failed to get app data directory: {}", e));
                    // Use fallback
                    let fallback = if let Ok(home) = std::env::var("USERPROFILE") {
                        PathBuf::from(home).join(".lumo")
                    } else {
                        PathBuf::from(".").join(".lumo")
                    };
                    logger::info(&format!("Using fallback directory: {}", fallback.display()));
                    fallback
                }
            };

            // Re-initialize logger in proper location
            logger::init(Some(&app_data_dir));
            logger::info("Logger re-initialized in app data directory");

            let use_sidecar_in_dev = std::env::var("LUMO_USE_SIDECAR_IN_DEV")
                .map(|v| v == "1")
                .unwrap_or(false);
            let should_spawn_sidecar = !cfg!(debug_assertions) || use_sidecar_in_dev;

            if should_spawn_sidecar {
                let db_path = app_data_dir.join("lumo.db");
                logger::info(&format!("Database path: {}", db_path.display()));

                let app_handle = app.handle().clone();
                let sidecar_child_for_spawn = Arc::clone(&sidecar_child_for_setup);
                async_runtime::spawn(async move {
                    match app_handle.shell().sidecar("lumo-server") {
                        Ok(sidecar) => {
                            logger::info("Starting server sidecar...");
                            match sidecar
                                .env("LUMO_DB_PATH", db_path.to_string_lossy().to_string())
                                .spawn()
                            {
                                Ok((_rx, child)) => {
                                    if let Ok(mut guard) = sidecar_child_for_spawn.lock() {
                                        *guard = Some(child);
                                    }
                                    logger::info("Server sidecar started successfully");
                                }
                                Err(e) => {
                                    logger::error(&format!("Failed to spawn server sidecar: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            logger::error(&format!("Failed to get server sidecar: {}", e));
                        }
                    }
                });
            } else {
                logger::info("Skipping sidecar in dev mode; using external server");
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_devtools,
            get_log_path,
            open_video_preview,
            list_recordings,
            start_recording,
            stop_recording,
            pause_recording,
            resume_recording,
            get_recording_status,
            list_monitors,
            list_windows,
            list_audio_devices,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |_app_handle, event| {
        match event {
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
                if let Ok(mut guard) = sidecar_child_for_events.lock() {
                    if let Some(child) = guard.take() {
                        if let Err(e) = child.kill() {
                            logger::error(&format!("Failed to stop server sidecar: {}", e));
                        } else {
                            logger::info("Server sidecar stopped");
                        }
                    }
                }
            }
            _ => {}
        }
    });
}
