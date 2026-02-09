use std::path::Path;

use crate::logger;

/// Mux a video file and an audio file together using FFmpeg.
/// This is used as a post-processing step after recording.
pub fn mux_video_audio(
    video_path: &Path,
    audio_path: &Path,
    output_path: &Path,
) -> Result<(), String> {
    use ffmpeg_sidecar::command::FfmpegCommand;

    // Ensure FFmpeg is available
    ensure_ffmpeg()?;

    let video_str = video_path.to_string_lossy();
    let audio_str = audio_path.to_string_lossy();
    let output_str = output_path.to_string_lossy();

    logger::info(&format!(
        "Muxing video ({}) + audio ({}) → {}",
        video_str, audio_str, output_str
    ));

    let mut child = FfmpegCommand::new()
        .args(["-i", &video_str])
        .args(["-i", &audio_str])
        .args(["-c:v", "copy"])
        .args(["-c:a", "aac"])
        .args(["-b:a", "192k"])
        .args(["-shortest"])
        .args(["-y"])
        .arg(&*output_str)
        .spawn()
        .map_err(|e| format!("Failed to spawn FFmpeg: {}", e))?;

    let output = child
        .wait()
        .map_err(|e| format!("FFmpeg process error: {}", e))?;

    if !output.success() {
        return Err("FFmpeg muxing failed".to_string());
    }

    logger::info("Muxing completed");
    Ok(())
}

/// Ensure FFmpeg is installed/available.
/// Uses ffmpeg-sidecar to auto-download if needed.
pub fn ensure_ffmpeg() -> Result<(), String> {
    match ffmpeg_sidecar::command::FfmpegCommand::new()
        .args(["-version"])
        .spawn()
    {
        Ok(_) => Ok(()),
        Err(_) => {
            logger::info("FFmpeg not found, downloading...");
            ffmpeg_sidecar::download::auto_download()
                .map_err(|e| format!("Failed to download FFmpeg: {}", e))?;
            logger::info("FFmpeg downloaded successfully");
            Ok(())
        }
    }
}
