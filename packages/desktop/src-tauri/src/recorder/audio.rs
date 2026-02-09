use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::logger;

use super::AudioDeviceInfo;

/// List all available audio devices.
pub fn list_audio_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    let host = cpal::default_host();
    let mut devices = Vec::new();

    // Default input device
    if let Some(device) = host.default_input_device() {
        let name = device
            .name()
            .unwrap_or_else(|_| "Default Microphone".to_string());
        devices.push(AudioDeviceInfo {
            name,
            is_input: true,
            is_default: true,
        });
    }

    // Default output device (for loopback)
    if let Some(device) = host.default_output_device() {
        let name = device
            .name()
            .unwrap_or_else(|_| "Default Speaker".to_string());
        devices.push(AudioDeviceInfo {
            name: format!("{} (Loopback)", name),
            is_input: false,
            is_default: true,
        });
    }

    // Enumerate additional input devices
    if let Ok(input_devices) = host.input_devices() {
        let default_name = host
            .default_input_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_default();

        for device in input_devices {
            let name = device
                .name()
                .unwrap_or_else(|_| "Unknown Device".to_string());
            if name != default_name {
                devices.push(AudioDeviceInfo {
                    name,
                    is_input: true,
                    is_default: false,
                });
            }
        }
    }

    Ok(devices)
}

/// Record audio from the default input device (microphone) to a WAV file.
/// This is a placeholder for P0 — full audio integration with video will come later.
pub fn record_microphone(output_path: &Path, stop_signal: Arc<AtomicBool>) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or("No input audio device available")?;

    let config = device
        .default_input_config()
        .map_err(|e| format!("Failed to get default input config: {}", e))?;

    logger::info(&format!(
        "Recording audio: {} channels, {} Hz, {:?}",
        config.channels(),
        config.sample_rate().0,
        config.sample_format()
    ));

    let spec = hound_spec_from_config(&config);
    let writer = hound::WavWriter::create(output_path, spec)
        .map_err(|e| format!("Failed to create WAV writer: {}", e))?;
    let writer = Arc::new(parking_lot::Mutex::new(Some(writer)));
    let writer_clone = writer.clone();

    let stream_config: cpal::StreamConfig = config.clone().into();

    let err_fn = |err: cpal::StreamError| {
        logger::error(&format!("Audio stream error: {}", err));
    };

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device
            .build_input_stream(
                &stream_config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    if let Some(ref mut w) = *writer_clone.lock() {
                        for &sample in data {
                            let _ = w.write_sample(sample);
                        }
                    }
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("Failed to build audio stream: {}", e))?,
        cpal::SampleFormat::I16 => device
            .build_input_stream(
                &stream_config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    if let Some(ref mut w) = *writer_clone.lock() {
                        for &sample in data {
                            let _ = w.write_sample(sample);
                        }
                    }
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("Failed to build audio stream: {}", e))?,
        format => {
            return Err(format!("Unsupported sample format: {:?}", format));
        }
    };

    stream
        .play()
        .map_err(|e| format!("Failed to start audio stream: {}", e))?;

    // Wait for stop signal
    while !stop_signal.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    drop(stream);

    // Finalize the WAV file
    if let Some(w) = writer.lock().take() {
        w.finalize()
            .map_err(|e| format!("Failed to finalize WAV: {}", e))?;
    }

    logger::info("Audio recording completed");
    Ok(())
}

fn hound_spec_from_config(config: &cpal::SupportedStreamConfig) -> hound::WavSpec {
    hound::WavSpec {
        channels: config.channels(),
        sample_rate: config.sample_rate().0,
        bits_per_sample: match config.sample_format() {
            cpal::SampleFormat::F32 => 32,
            cpal::SampleFormat::I16 => 16,
            _ => 16,
        },
        sample_format: match config.sample_format() {
            cpal::SampleFormat::F32 => hound::SampleFormat::Float,
            _ => hound::SampleFormat::Int,
        },
    }
}
