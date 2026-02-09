use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::logger;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputEvent {
    pub timestamp_ms: u64,
    pub event_type: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub button: Option<String>,
    pub key: Option<String>,
}

/// Record input events (mouse and keyboard) until stop_signal is set.
/// Events are saved as JSON to the given path.
pub fn record_input_events(stop_signal: Arc<AtomicBool>, output_path: &Path) -> Result<(), String> {
    let events: Arc<parking_lot::Mutex<Vec<InputEvent>>> =
        Arc::new(parking_lot::Mutex::new(Vec::new()));
    let events_clone = events.clone();
    let start_time = std::time::Instant::now();

    let stop_clone = stop_signal.clone();

    // rdev::listen blocks the thread, so we spawn it and check stop signal
    let listen_handle = std::thread::spawn(move || {
        let _ = rdev::listen(move |event: rdev::Event| {
            if stop_clone.load(Ordering::SeqCst) {
                return;
            }

            let timestamp_ms = start_time.elapsed().as_millis() as u64;

            let input_event = match event.event_type {
                rdev::EventType::MouseMove { x, y } => InputEvent {
                    timestamp_ms,
                    event_type: "mouse_move".to_string(),
                    x: Some(x),
                    y: Some(y),
                    button: None,
                    key: None,
                },
                rdev::EventType::ButtonPress(button) => InputEvent {
                    timestamp_ms,
                    event_type: "button_press".to_string(),
                    x: None,
                    y: None,
                    button: Some(format!("{:?}", button)),
                    key: None,
                },
                rdev::EventType::ButtonRelease(button) => InputEvent {
                    timestamp_ms,
                    event_type: "button_release".to_string(),
                    x: None,
                    y: None,
                    button: Some(format!("{:?}", button)),
                    key: None,
                },
                rdev::EventType::KeyPress(key) => InputEvent {
                    timestamp_ms,
                    event_type: "key_press".to_string(),
                    x: None,
                    y: None,
                    button: None,
                    key: Some(format!("{:?}", key)),
                },
                rdev::EventType::KeyRelease(key) => InputEvent {
                    timestamp_ms,
                    event_type: "key_release".to_string(),
                    x: None,
                    y: None,
                    button: None,
                    key: Some(format!("{:?}", key)),
                },
                rdev::EventType::Wheel { delta_x, delta_y } => InputEvent {
                    timestamp_ms,
                    event_type: "wheel".to_string(),
                    x: Some(delta_x as f64),
                    y: Some(delta_y as f64),
                    button: None,
                    key: None,
                },
            };

            events_clone.lock().push(input_event);
        });
    });

    // Wait for stop signal
    while !stop_signal.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    // Give the listener a moment to finish
    std::thread::sleep(std::time::Duration::from_millis(200));

    // Save events to JSON
    let events = events.lock();
    let json = serde_json::to_string_pretty(&*events)
        .map_err(|e| format!("Failed to serialize events: {}", e))?;

    std::fs::write(output_path, json).map_err(|e| format!("Failed to write events file: {}", e))?;

    logger::info(&format!(
        "Saved {} input events to {}",
        events.len(),
        output_path.display()
    ));

    // Note: rdev::listen blocks its thread and there's no clean way to stop it.
    // The thread will be abandoned when the app stops recording.
    // This is acceptable for P0.
    drop(listen_handle);

    Ok(())
}
