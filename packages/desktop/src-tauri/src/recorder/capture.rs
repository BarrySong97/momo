use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::encoder::{
    AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use crate::logger;

use super::{MonitorInfo, WindowInfo};

/// Wraps a `CaptureControl` so callers can stop the capture without knowing
/// the concrete `ScreenCapture` type parameter.
pub struct CaptureHandle {
    stop_fn: Option<Box<dyn FnOnce() -> Result<(), String> + Send>>,
}

impl CaptureHandle {
    pub fn stop(mut self) -> Result<(), String> {
        if let Some(f) = self.stop_fn.take() {
            f()
        } else {
            Ok(())
        }
    }
}

struct ScreenCapture {
    encoder: Option<VideoEncoder>,
    stop_signal: Arc<AtomicBool>,
    pause_signal: Arc<AtomicBool>,
    frame_count: u64,
    output_path: String,
}

impl ScreenCapture {
    fn finish_encoder(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if let Some(encoder) = self.encoder.take() {
            logger::info("Finalizing video encoder");
            encoder.finish()?;
        }

        Ok(())
    }
}

impl GraphicsCaptureApiHandler for ScreenCapture {
    type Flags = CaptureFlags;
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let flags = ctx.flags;

        logger::info(&format!(
            "Initializing capture: {}x{} to {}",
            flags.width, flags.height, flags.output_path
        ));

        // If dimensions are known, create encoder immediately.
        // Otherwise defer to first frame (for window capture where dimensions aren't available upfront).
        let encoder = if flags.width > 0 && flags.height > 0 {
            Some(VideoEncoder::new(
                VideoSettingsBuilder::new(flags.width, flags.height),
                AudioSettingsBuilder::default().disabled(true),
                ContainerSettingsBuilder::default(),
                &flags.output_path,
            )?)
        } else {
            None
        };

        Ok(Self {
            encoder,
            stop_signal: flags.stop_signal,
            pause_signal: flags.pause_signal,
            frame_count: 0,
            output_path: flags.output_path,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        // Stop from inside callback when requested.
        // This path finalizes the encoder on the capture thread and avoids waiting
        // for external stop logic to acquire the callback lock.
        if self.stop_signal.load(Ordering::SeqCst) {
            self.finish_encoder()?;
            capture_control.stop();
            return Ok(());
        }

        // Check if paused
        if self.pause_signal.load(Ordering::SeqCst) {
            return Ok(());
        }

        // Lazy-init encoder from first frame dimensions (window capture path)
        if self.encoder.is_none() {
            let width = frame.width();
            let height = frame.height();
            logger::info(&format!(
                "Lazy-init encoder from frame: {}x{}",
                width, height
            ));
            self.encoder = Some(VideoEncoder::new(
                VideoSettingsBuilder::new(width, height),
                AudioSettingsBuilder::default().disabled(true),
                ContainerSettingsBuilder::default(),
                &self.output_path,
            )?);
        }

        // Encode the frame
        if let Some(encoder) = self.encoder.as_mut() {
            encoder.send_frame(frame)?;
        }
        self.frame_count += 1;

        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        logger::info("Capture session closed");
        self.finish_encoder()?;
        Ok(())
    }
}

struct CaptureFlags {
    width: u32,
    height: u32,
    output_path: String,
    stop_signal: Arc<AtomicBool>,
    pause_signal: Arc<AtomicBool>,
}

unsafe impl Send for CaptureFlags {}

/// Start screen capture on the given monitor.
/// Returns a `CaptureHandle` that can be used to stop the capture.
pub fn start_capture(
    monitor_index: usize,
    _fps: u32,
    output_path: &Path,
    stop_signal: Arc<AtomicBool>,
    pause_signal: Arc<AtomicBool>,
) -> Result<CaptureHandle, String> {
    let monitor = if monitor_index == 0 {
        Monitor::primary().map_err(|e| format!("Failed to get primary monitor: {}", e))?
    } else {
        Monitor::from_index(monitor_index)
            .map_err(|e| format!("Failed to get monitor {}: {}", monitor_index, e))?
    };

    let width = monitor
        .width()
        .map_err(|e| format!("Failed to get monitor width: {}", e))?;
    let height = monitor
        .height()
        .map_err(|e| format!("Failed to get monitor height: {}", e))?;

    logger::info(&format!("Monitor: {}x{}", width, height));

    let output_str = output_path.to_string_lossy().to_string();

    let flags = CaptureFlags {
        width,
        height,
        output_path: output_str,
        stop_signal,
        pause_signal,
    };

    let settings = Settings::new(
        monitor,
        CursorCaptureSettings::Default,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        flags,
    );

    let control = ScreenCapture::start_free_threaded(settings)
        .map_err(|e| format!("Screen capture failed: {}", e))?;
    let callback = control.callback();

    Ok(CaptureHandle {
        stop_fn: Some(Box::new(move || {
            if let Some(mut capture) = callback.try_lock() {
                capture
                    .finish_encoder()
                    .map_err(|e| format!("Failed to finalize encoder: {}", e))?;
            } else {
                logger::info("Capture callback busy during stop; skip pre-stop finalize");
            }

            control
                .stop()
                .map_err(|e| format!("Failed to stop capture: {}", e))
        })),
    })
}

/// List all available monitors.
pub fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    let monitors =
        Monitor::enumerate().map_err(|e| format!("Failed to enumerate monitors: {}", e))?;

    let primary = Monitor::primary().ok();

    let mut result = Vec::new();
    for (i, monitor) in monitors.iter().enumerate() {
        let name = monitor
            .name()
            .unwrap_or_else(|_| format!("Monitor {}", i + 1));
        let width = monitor.width().unwrap_or(0);
        let height = monitor.height().unwrap_or(0);
        let is_primary = primary.as_ref().map_or(false, |p| p == monitor);

        result.push(MonitorInfo {
            index: i + 1, // windows-capture uses 1-based indexing
            name,
            width,
            height,
            is_primary,
        });
    }

    Ok(result)
}

/// Start window capture on the given window (matched by title).
/// Returns a `CaptureHandle` that can be used to stop the capture.
pub fn start_window_capture(
    window_title: &str,
    window_process_id: Option<u32>,
    _fps: u32,
    output_path: &Path,
    stop_signal: Arc<AtomicBool>,
    pause_signal: Arc<AtomicBool>,
) -> Result<CaptureHandle, String> {
    let window = find_window(window_title, window_process_id)?;

    let title = window.title().unwrap_or_default();
    let pid = window.process_id().unwrap_or(0);
    logger::info(&format!("Capturing window: {} (pid={})", title, pid));

    let output_str = output_path.to_string_lossy().to_string();

    // Dimensions set to 0; encoder will be lazily initialized from the first frame
    let flags = CaptureFlags {
        width: 0,
        height: 0,
        output_path: output_str,
        stop_signal,
        pause_signal,
    };

    let settings = Settings::new(
        window,
        CursorCaptureSettings::Default,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        flags,
    );

    let control = ScreenCapture::start_free_threaded(settings)
        .map_err(|e| format!("Window capture failed: {}", e))?;
    let callback = control.callback();

    Ok(CaptureHandle {
        stop_fn: Some(Box::new(move || {
            if let Some(mut capture) = callback.try_lock() {
                capture
                    .finish_encoder()
                    .map_err(|e| format!("Failed to finalize encoder: {}", e))?;
            } else {
                logger::info("Capture callback busy during stop; skip pre-stop finalize");
            }

            control
                .stop()
                .map_err(|e| format!("Failed to stop capture: {}", e))
        })),
    })
}

fn find_window(window_title: &str, window_process_id: Option<u32>) -> Result<Window, String> {
    let windows = Window::enumerate().map_err(|e| format!("Failed to enumerate windows: {}", e))?;

    if let Some(target_pid) = window_process_id {
        for window in &windows {
            if !window.is_valid() {
                continue;
            }

            let Ok(title) = window.title() else {
                continue;
            };

            if title != window_title {
                continue;
            }

            let Ok(pid) = window.process_id() else {
                continue;
            };

            if pid == target_pid {
                return Ok(*window);
            }
        }

        logger::info(&format!(
            "No exact window match for title='{}' pid={}; falling back to title-only lookup",
            window_title, target_pid
        ));
    }

    if let Ok(window) = Window::from_name(window_title) {
        return Ok(window);
    }

    Window::from_contains_name(window_title)
        .map_err(|e| format!("Window '{}' not found: {}", window_title, e))
}

/// List all visible windows with titles.
pub fn list_windows() -> Result<Vec<WindowInfo>, String> {
    let windows = Window::enumerate().map_err(|e| format!("Failed to enumerate windows: {}", e))?;

    let mut result = Vec::new();
    for window in &windows {
        if !window.is_valid() {
            continue;
        }
        let title = match window.title() {
            Ok(t) if !t.is_empty() => t,
            _ => continue,
        };
        let process_id = match window.process_id() {
            Ok(id) => id,
            Err(_) => continue,
        };
        let process_name = window.process_name().unwrap_or_default();
        result.push(WindowInfo {
            title,
            process_name,
            process_id,
        });
    }

    Ok(result)
}
