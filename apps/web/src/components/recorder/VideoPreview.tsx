import { useRef, useState, useEffect } from "react"

interface VideoPreviewProps {
  videoPath: string
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core")
  return tauriInvoke<T>(cmd, args)
}

function formatTime(seconds: number): string {
  const m = Math.floor(seconds / 60)
  const s = Math.floor(seconds % 60)
  return `${m.toString().padStart(2, "0")}:${s.toString().padStart(2, "0")}`
}

export function VideoPreview({ videoPath }: VideoPreviewProps) {
  const videoRef = useRef<HTMLVideoElement>(null)
  const [isPlaying, setIsPlaying] = useState(false)
  const [currentTime, setCurrentTime] = useState(0)
  const [duration, setDuration] = useState(0)
  const [videoSrc, setVideoSrc] = useState<string>("")

  useEffect(() => {
    async function loadSrc() {
      try {
        const { convertFileSrc } = await import("@tauri-apps/api/core")
        setVideoSrc(convertFileSrc(videoPath))
      } catch {
        // Fallback for non-Tauri (dev)
        setVideoSrc(videoPath)
      }
    }
    if (videoPath) loadSrc()
  }, [videoPath])

  const togglePlay = () => {
    const video = videoRef.current
    if (!video) return
    if (video.paused) {
      video.play()
      setIsPlaying(true)
    } else {
      video.pause()
      setIsPlaying(false)
    }
  }

  const handleTimeUpdate = () => {
    if (videoRef.current) {
      setCurrentTime(videoRef.current.currentTime)
    }
  }

  const handleLoadedMetadata = () => {
    if (videoRef.current) {
      setDuration(videoRef.current.duration)
    }
  }

  const handleSeek = (e: React.ChangeEvent<HTMLInputElement>) => {
    const time = Number(e.target.value)
    if (videoRef.current) {
      videoRef.current.currentTime = time
      setCurrentTime(time)
    }
  }

  const handleEnded = () => {
    setIsPlaying(false)
  }

  const openFolder = async () => {
    try {
      // Get the directory containing the video
      const dir = videoPath.replace(/[\\/][^\\/]*$/, "")
      const { openPath } = await import("@tauri-apps/plugin-opener")
      await openPath(dir)
    } catch (e) {
      console.error("Failed to open folder:", e)
    }
  }

  const deleteRecording = async () => {
    // TODO: implement delete via Tauri fs API
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window")
      await getCurrentWindow().close()
    } catch {
      // Not in Tauri
    }
  }

  const startNewRecording = async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window")
      await getCurrentWindow().close()
    } catch {
      // Not in Tauri
    }
  }

  if (!videoPath) {
    return (
      <div className="flex h-full items-center justify-center text-muted-foreground">
        No video path provided
      </div>
    )
  }

  return (
    <div className="flex h-full flex-col">
      {/* Video area */}
      <div className="flex flex-1 items-center justify-center bg-black p-4">
        {videoSrc ? (
          <video
            ref={videoRef}
            src={videoSrc}
            className="max-h-full max-w-full rounded"
            onTimeUpdate={handleTimeUpdate}
            onLoadedMetadata={handleLoadedMetadata}
            onEnded={handleEnded}
            onClick={togglePlay}
          />
        ) : (
          <div className="text-white/50">Loading video...</div>
        )}
      </div>

      {/* Playback controls */}
      <div className="border-t border-border bg-background px-4 py-3">
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={togglePlay}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md bg-card border border-border text-foreground hover:bg-accent transition-colors"
          >
            {isPlaying ? (
              <svg width="10" height="12" viewBox="0 0 10 12" fill="currentColor">
                <rect x="1" y="0" width="3" height="12" />
                <rect x="6" y="0" width="3" height="12" />
              </svg>
            ) : (
              <svg width="10" height="12" viewBox="0 0 10 12" fill="currentColor">
                <polygon points="0,0 10,6 0,12" />
              </svg>
            )}
          </button>

          <span className="shrink-0 font-mono text-xs tabular-nums text-muted-foreground">
            {formatTime(currentTime)}
          </span>

          <input
            type="range"
            min={0}
            max={duration || 0}
            step={0.1}
            value={currentTime}
            onChange={handleSeek}
            className="h-1.5 flex-1 cursor-pointer appearance-none rounded-full bg-muted [&::-webkit-slider-thumb]:h-3 [&::-webkit-slider-thumb]:w-3 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:bg-foreground"
          />

          <span className="shrink-0 font-mono text-xs tabular-nums text-muted-foreground">
            {formatTime(duration)}
          </span>
        </div>
      </div>

      {/* Action buttons */}
      <div className="flex items-center gap-2 border-t border-border bg-background px-4 py-3">
        <button
          type="button"
          onClick={openFolder}
          className="flex h-8 items-center gap-1.5 rounded-md border border-border bg-card px-3 text-xs font-medium text-foreground hover:bg-accent transition-colors"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
          </svg>
          Open Folder
        </button>

        <button
          type="button"
          onClick={deleteRecording}
          className="flex h-8 items-center gap-1.5 rounded-md border border-border bg-card px-3 text-xs font-medium text-destructive hover:bg-destructive/10 transition-colors"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <polyline points="3 6 5 6 21 6" />
            <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
          </svg>
          Delete
        </button>

        <div className="flex-1" />

        <button
          type="button"
          onClick={startNewRecording}
          className="flex h-8 items-center gap-1.5 rounded-md bg-red-600 px-3 text-xs font-medium text-white hover:bg-red-700 transition-colors"
        >
          <svg width="8" height="8" viewBox="0 0 8 8" fill="currentColor">
            <circle cx="4" cy="4" r="4" />
          </svg>
          New Recording
        </button>
      </div>
    </div>
  )
}
