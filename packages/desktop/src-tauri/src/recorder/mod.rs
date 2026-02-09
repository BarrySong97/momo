pub mod audio;
pub mod capture;
pub mod encoder;
pub mod input;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::logger;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordingState {
    Idle,
    Recording,
    Paused,
    Stopping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderConfig {
    pub output_dir: Option<String>,
    pub monitor_index: Option<usize>,
    pub window_title: Option<String>,
    pub window_process_id: Option<u32>,
    pub fps: Option<u32>,
    pub record_audio: Option<bool>,
    pub record_mic: Option<bool>,
    pub record_input_events: Option<bool>,
}

impl RecorderConfig {
    pub fn fps(&self) -> u32 {
        self.fps.unwrap_or(30)
    }

    pub fn monitor_index(&self) -> usize {
        self.monitor_index.unwrap_or(0)
    }

    pub fn window_title(&self) -> Option<&str> {
        self.window_title.as_deref()
    }

    pub fn window_process_id(&self) -> Option<u32> {
        self.window_process_id
    }

    pub fn record_audio(&self) -> bool {
        self.record_audio.unwrap_or(false)
    }

    pub fn record_mic(&self) -> bool {
        self.record_mic.unwrap_or(false)
    }

    pub fn record_input_events(&self) -> bool {
        self.record_input_events.unwrap_or(true)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    pub state: RecordingState,
    pub duration_ms: u64,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub title: String,
    pub process_name: String,
    pub process_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_input: bool,
    pub is_default: bool,
}

pub struct RecorderManager {
    state: Arc<Mutex<RecordingState>>,
    stop_signal: Arc<AtomicBool>,
    pause_signal: Arc<AtomicBool>,
    start_time: Arc<Mutex<Option<std::time::Instant>>>,
    paused_duration: Arc<Mutex<std::time::Duration>>,
    output_path: Arc<Mutex<Option<PathBuf>>>,
    capture_handle: Arc<Mutex<Option<capture::CaptureHandle>>>,
    input_thread: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
}

impl RecorderManager {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(RecordingState::Idle)),
            stop_signal: Arc::new(AtomicBool::new(false)),
            pause_signal: Arc::new(AtomicBool::new(false)),
            start_time: Arc::new(Mutex::new(None)),
            paused_duration: Arc::new(Mutex::new(std::time::Duration::ZERO)),
            output_path: Arc::new(Mutex::new(None)),
            capture_handle: Arc::new(Mutex::new(None)),
            input_thread: Arc::new(Mutex::new(None)),
        }
    }

    pub fn start(&self, config: RecorderConfig, app_data_dir: PathBuf) -> Result<(), String> {
        let current_state = *self.state.lock();
        if current_state != RecordingState::Idle {
            return Err(format!(
                "Cannot start recording: current state is {:?}",
                current_state
            ));
        }

        // Determine output directory
        let output_dir = if let Some(ref dir) = config.output_dir {
            PathBuf::from(dir)
        } else {
            app_data_dir.join("recordings")
        };

        // Ensure output directory exists
        std::fs::create_dir_all(&output_dir)
            .map_err(|e| format!("Failed to create output directory: {}", e))?;

        // Generate output filename
        let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S_%3f").to_string();
        let video_path = output_dir.join(format!("recording-{}.mp4", timestamp));
        let events_path = output_dir.join(format!("recording-{}.events.json", timestamp));

        logger::info(&format!("Starting recording to: {}", video_path.display()));

        // Reset signals
        self.stop_signal.store(false, Ordering::SeqCst);
        self.pause_signal.store(false, Ordering::SeqCst);
        *self.paused_duration.lock() = std::time::Duration::ZERO;
        *self.output_path.lock() = None;
        *self.start_time.lock() = None;

        // Start screen capture (non-blocking, returns a handle to stop later)
        let stop = self.stop_signal.clone();
        let pause = self.pause_signal.clone();
        let monitor_index = config.monitor_index();
        let fps = config.fps();

        let handle = if let Some(title) = config.window_title() {
            capture::start_window_capture(
                title,
                config.window_process_id(),
                fps,
                &video_path,
                stop,
                pause,
            )?
        } else {
            capture::start_capture(monitor_index, fps, &video_path, stop, pause)?
        };
        *self.capture_handle.lock() = Some(handle);

        *self.output_path.lock() = Some(video_path.clone());
        *self.start_time.lock() = Some(std::time::Instant::now());
        *self.state.lock() = RecordingState::Recording;

        // Start input event recording
        if config.record_input_events() {
            let stop = self.stop_signal.clone();
            let events_path_clone = events_path.clone();
            let handle = std::thread::spawn(move || {
                if let Err(e) = input::record_input_events(stop, &events_path_clone) {
                    logger::error(&format!("Input recording error: {}", e));
                }
            });
            *self.input_thread.lock() = Some(handle);
        }

        Ok(())
    }

    pub fn stop(&self) -> Result<Option<String>, String> {
        let current_state = *self.state.lock();
        if current_state != RecordingState::Recording && current_state != RecordingState::Paused {
            return Err(format!(
                "Cannot stop recording: current state is {:?}",
                current_state
            ));
        }

        logger::info("Stopping recording...");
        *self.state.lock() = RecordingState::Stopping;
        self.stop_signal.store(true, Ordering::SeqCst);

        // Stop capture — sends WM_QUIT to capture thread, waits for encoder.finish()
        if let Some(handle) = self.capture_handle.lock().take() {
            logger::info("Stopping capture handle...");
            if let Err(e) = handle.stop() {
                logger::error(&format!("Capture stop error: {}", e));
                return Err(format!("Failed to stop capture: {}", e));
            }
            logger::info("Capture handle stopped");
        }

        // Join input thread
        if let Some(handle) = self.input_thread.lock().take() {
            logger::info("Joining input thread...");
            let _ = handle.join();
            logger::info("Input thread joined");
        }

        *self.state.lock() = RecordingState::Idle;
        *self.start_time.lock() = None;

        let path = self
            .output_path
            .lock()
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        logger::info(&format!("Recording stopped. Output: {:?}", path));
        Ok(path)
    }

    pub fn pause(&self) -> Result<(), String> {
        let current_state = *self.state.lock();
        if current_state != RecordingState::Recording {
            return Err(format!(
                "Cannot pause: current state is {:?}",
                current_state
            ));
        }

        self.pause_signal.store(true, Ordering::SeqCst);
        *self.state.lock() = RecordingState::Paused;
        logger::info("Recording paused");
        Ok(())
    }

    pub fn resume(&self) -> Result<(), String> {
        let current_state = *self.state.lock();
        if current_state != RecordingState::Paused {
            return Err(format!(
                "Cannot resume: current state is {:?}",
                current_state
            ));
        }

        self.pause_signal.store(false, Ordering::SeqCst);
        *self.state.lock() = RecordingState::Recording;
        logger::info("Recording resumed");
        Ok(())
    }

    pub fn status(&self) -> RecordingStatus {
        let state = *self.state.lock();
        let duration_ms = self
            .start_time
            .lock()
            .map(|t| t.elapsed().as_millis() as u64)
            .unwrap_or(0);

        RecordingStatus {
            state,
            duration_ms,
            output_path: self
                .output_path
                .lock()
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
        }
    }
}
