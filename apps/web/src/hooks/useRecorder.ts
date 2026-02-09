import { useCallback, useEffect, useRef, useState } from "react"

type RecordingState = "idle" | "recording" | "paused" | "stopping"

interface RecordingStatus {
  state: RecordingState
  durationMs: number
  outputPath: string | null
}

interface RecorderConfig {
  outputDir?: string
  monitorIndex?: number
  windowTitle?: string
  windowProcessId?: number
  fps?: number
  recordAudio?: boolean
  recordMic?: boolean
  recordInputEvents?: boolean
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core")
  return tauriInvoke<T>(cmd, args)
}

export function useRecorder() {
  const [status, setStatus] = useState<RecordingState>("idle")
  const [duration, setDuration] = useState(0)
  const [outputPath, setOutputPath] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  const startTimer = useCallback(() => {
    if (timerRef.current) clearInterval(timerRef.current)
    const startTime = Date.now()
    timerRef.current = setInterval(() => {
      setDuration(Date.now() - startTime)
    }, 100)
  }, [])

  const stopTimer = useCallback(() => {
    if (timerRef.current) {
      clearInterval(timerRef.current)
      timerRef.current = null
    }
  }, [])

  useEffect(() => {
    return () => stopTimer()
  }, [stopTimer])

  const startRecording = useCallback(async (config?: RecorderConfig) => {
    try {
      setError(null)
      setOutputPath(null)
      await invoke("start_recording", { config: config ?? {} })
      setStatus("recording")
      setDuration(0)
      startTimer()
    } catch (e) {
      setError(String(e))
    }
  }, [startTimer])

  const stopRecording = useCallback(async () => {
    try {
      setError(null)
      setStatus("stopping")
      stopTimer()
      const path = await invoke<string | null>("stop_recording")
      setOutputPath(path)
      setStatus("idle")
      // Open video preview window if we got a path
      if (path) {
        await invoke("open_video_preview", { videoPath: path })
      }
    } catch (e) {
      setError(String(e))
      try {
        const status = await invoke<RecordingStatus>("get_recording_status")
        setStatus(status.state)
      } catch {
        setStatus("idle")
      }
    }
  }, [stopTimer])

  const pauseRecording = useCallback(async () => {
    try {
      await invoke("pause_recording")
      setStatus("paused")
      stopTimer()
    } catch (e) {
      setError(String(e))
    }
  }, [stopTimer])

  const resumeRecording = useCallback(async () => {
    try {
      await invoke("resume_recording")
      setStatus("recording")
      startTimer()
    } catch (e) {
      setError(String(e))
    }
  }, [startTimer])

  return {
    status,
    duration,
    outputPath,
    error,
    startRecording,
    stopRecording,
    pauseRecording,
    resumeRecording,
  }
}
