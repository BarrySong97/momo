import { useState, useEffect, useCallback } from "react"
import { useRecorder } from "@/hooks/useRecorder"
import { useDevices } from "@/hooks/useDevices"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@lumo/ui"

interface RecordingEntry {
  path: string
  filename: string
  size_bytes: number
  created_at: string
}

function formatDuration(ms: number): string {
  const totalSeconds = Math.floor(ms / 1000)
  const minutes = Math.floor(totalSeconds / 60)
  const seconds = totalSeconds % 60
  return `${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

function formatDate(iso: string): string {
  if (!iso) return ""
  const d = new Date(iso)
  return d.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  })
}

type CaptureTarget =
  | { type: "monitor"; index: number }
  | { type: "window"; title: string; processId: number }

export function RecordingBar() {
  const {
    status,
    duration,
    error,
    startRecording,
    stopRecording,
    pauseRecording,
    resumeRecording,
  } = useRecorder()

  const { monitors, windows, loading: devicesLoading } = useDevices()

  const [captureTarget, setCaptureTarget] = useState<CaptureTarget>({ type: "monitor", index: 0 })
  const [recordings, setRecordings] = useState<RecordingEntry[]>([])
  const [historyOpen, setHistoryOpen] = useState(false)

  const isRecording = status === "recording"
  const isPaused = status === "paused"
  const isStopping = status === "stopping"
  const isIdle = status === "idle"

  const loadRecordings = useCallback(async () => {
    try {
      const { invoke } = await import("@tauri-apps/api/core")
      const list = await invoke<RecordingEntry[]>("list_recordings")
      setRecordings(list)
    } catch {
      setRecordings([])
    }
  }, [])

  useEffect(() => {
    if (historyOpen) {
      loadRecordings()
    }
  }, [historyOpen, loadRecordings])

  const handleStart = () => {
    if (captureTarget.type === "window") {
      startRecording({
        windowTitle: captureTarget.title,
        windowProcessId: captureTarget.processId,
      })
    } else {
      startRecording({ monitorIndex: captureTarget.index })
    }
  }

  const handleTargetChange = (value: string) => {
    if (value.startsWith("widx:")) {
      const index = Number(value.slice(5))
      const selectedWindow = windows[index]
      if (selectedWindow) {
        setCaptureTarget({
          type: "window",
          title: selectedWindow.title,
          processId: selectedWindow.processId,
        })
      }
    } else {
      setCaptureTarget({ type: "monitor", index: Number(value) })
    }
  }

  const selectedWindowIndex = captureTarget.type === "window"
    ? windows.findIndex((w) => w.title === captureTarget.title && w.processId === captureTarget.processId)
    : -1

  const selectValue = captureTarget.type === "window"
    ? (selectedWindowIndex >= 0 ? `widx:${selectedWindowIndex}` : "0")
    : String(captureTarget.index)

  const openPreview = async (path: string) => {
    try {
      const { invoke } = await import("@tauri-apps/api/core")
      await invoke("open_video_preview", { videoPath: path })
      setHistoryOpen(false)
    } catch {
      // Not in Tauri
    }
  }

  return (
    <div
      className="flex h-[56px] w-[400px] items-center gap-2 rounded-xl border border-border/50 bg-background/95 px-3 shadow-lg backdrop-blur-sm"
      data-tauri-drag-region
    >
      {/* Capture target selector (idle only) */}
      {isIdle && (
        <select
          value={selectValue}
          onChange={(e) => handleTargetChange(e.target.value)}
          disabled={devicesLoading}
          className="h-8 w-[140px] shrink-0 rounded-md border border-input bg-background px-2 text-xs"
          data-tauri-no-drag-region
        >
          <optgroup label="Monitors">
            <option value="0">Primary</option>
            {monitors.map((m) => (
              <option key={`m-${m.index}`} value={m.index}>
                {m.name} ({m.width}x{m.height})
              </option>
            ))}
          </optgroup>
          {windows.length > 0 && (
            <optgroup label="Windows">
              {windows.map((w, index) => {
                const label = w.title.length > 25
                  ? `${w.title.slice(0, 25)}...`
                  : w.title
                const suffix = w.processName ? ` (${w.processName})` : ""
                return (
                  <option key={`w-${w.processId}-${w.title}-${index}`} value={`widx:${index}`}>
                    {label}{suffix}
                  </option>
                )
              })}
            </optgroup>
          )}
        </select>
      )}

      {/* Timer (recording/paused) */}
      {(isRecording || isPaused) && (
        <div className="flex items-center gap-2">
          <div
            className={`h-2.5 w-2.5 rounded-full ${
              isRecording ? "bg-red-500 animate-pulse" : "bg-yellow-500"
            }`}
          />
          <span className="font-mono text-sm tabular-nums text-foreground">
            {formatDuration(duration)}
          </span>
        </div>
      )}

      {/* Stopping indicator */}
      {isStopping && (
        <span className="text-xs text-muted-foreground">Stopping...</span>
      )}

      {/* Error tooltip */}
      {error && (
        <span className="truncate text-xs text-destructive" title={error}>
          Error
        </span>
      )}

      <div className="flex-1" data-tauri-drag-region />

      {/* Controls */}
      <div className="flex items-center gap-1.5" data-tauri-no-drag-region>
        {/* Start button */}
        {isIdle && (
          <button
            type="button"
            onClick={handleStart}
            className="flex h-8 items-center gap-1.5 rounded-md bg-red-600 px-3 text-xs font-medium text-white hover:bg-red-700 transition-colors"
          >
            <svg width="8" height="8" viewBox="0 0 8 8" fill="currentColor">
              <circle cx="4" cy="4" r="4" />
            </svg>
            REC
          </button>
        )}

        {/* Pause button */}
        {isRecording && (
          <button
            type="button"
            onClick={pauseRecording}
            className="flex h-8 w-8 items-center justify-center rounded-md border border-border bg-card text-muted-foreground hover:bg-accent hover:text-foreground transition-colors"
            title="Pause"
          >
            <svg width="10" height="12" viewBox="0 0 10 12" fill="currentColor">
              <rect x="1" y="0" width="3" height="12" />
              <rect x="6" y="0" width="3" height="12" />
            </svg>
          </button>
        )}

        {/* Resume button */}
        {isPaused && (
          <button
            type="button"
            onClick={resumeRecording}
            className="flex h-8 w-8 items-center justify-center rounded-md border border-border bg-card text-red-500 hover:bg-accent transition-colors"
            title="Resume"
          >
            <svg width="10" height="12" viewBox="0 0 10 12" fill="currentColor">
              <polygon points="0,0 10,6 0,12" />
            </svg>
          </button>
        )}

        {/* Stop button */}
        {(isRecording || isPaused) && (
          <button
            type="button"
            onClick={stopRecording}
            className="flex h-8 w-8 items-center justify-center rounded-md border border-border bg-card text-foreground hover:bg-accent transition-colors"
            title="Stop"
          >
            <svg width="10" height="10" viewBox="0 0 10 10" fill="currentColor">
              <rect x="0" y="0" width="10" height="10" rx="1" />
            </svg>
          </button>
        )}

        {/* Stopping spinner */}
        {isStopping && (
          <div className="h-8 w-8 flex items-center justify-center">
            <div className="h-4 w-4 animate-spin rounded-full border-2 border-muted-foreground border-t-transparent" />
          </div>
        )}

        {/* History button */}
        {isIdle && (
          <Popover open={historyOpen} onOpenChange={setHistoryOpen}>
            <PopoverTrigger
              className="flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground transition-colors"
              title="History"
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
              </svg>
            </PopoverTrigger>
            <PopoverContent side="top" sideOffset={8} className="w-72 max-h-60 overflow-y-auto p-0">
              {recordings.length === 0 ? (
                <div className="px-3 py-4 text-center text-xs text-muted-foreground">
                  No recordings yet
                </div>
              ) : (
                <div className="py-1">
                  {recordings.map((rec) => (
                    <button
                      key={rec.path}
                      type="button"
                      onClick={() => openPreview(rec.path)}
                      className="flex w-full items-center gap-2 px-3 py-2 text-left text-xs hover:bg-accent transition-colors"
                    >
                      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className="shrink-0 text-muted-foreground">
                        <polygon points="5,3 19,12 5,21" />
                      </svg>
                      <div className="min-w-0 flex-1">
                        <div className="truncate font-medium text-foreground">{rec.filename}</div>
                        <div className="text-muted-foreground">
                          {formatFileSize(rec.size_bytes)} &middot; {formatDate(rec.created_at)}
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </PopoverContent>
          </Popover>
        )}

        {/* Close button */}
        {isIdle && (
          <button
            type="button"
            onClick={async () => {
              try {
                const { getCurrentWindow } = await import("@tauri-apps/api/window")
                await getCurrentWindow().close()
              } catch {
                // Not in Tauri
              }
            }}
            className="flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground transition-colors"
            title="Close"
          >
            <svg width="10" height="10" viewBox="0 0 10 10" fill="currentColor">
              <path d="M10 .7L9.3 0 5 4.3.7 0 0 .7 4.3 5 0 9.3l.7.7L5 5.7 9.3 10l.7-.7L5.7 5z" />
            </svg>
          </button>
        )}
      </div>
    </div>
  )
}
