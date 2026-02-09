import { useCallback, useEffect, useState } from "react"

export interface MonitorInfo {
  index: number
  name: string
  width: number
  height: number
  isPrimary: boolean
}

export interface WindowInfo {
  title: string
  processName: string
  processId: number
}

export interface AudioDeviceInfo {
  name: string
  isInput: boolean
  isDefault: boolean
}

async function invoke<T>(cmd: string): Promise<T> {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core")
  return tauriInvoke<T>(cmd)
}

export function useDevices() {
  const [monitors, setMonitors] = useState<MonitorInfo[]>([])
  const [windows, setWindows] = useState<WindowInfo[]>([])
  const [audioDevices, setAudioDevices] = useState<AudioDeviceInfo[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)

  const refresh = useCallback(async () => {
    try {
      setLoading(true)
      setError(null)

      const [monitorList, windowList, deviceList] = await Promise.all([
        invoke<MonitorInfo[]>("list_monitors"),
        invoke<WindowInfo[]>("list_windows"),
        invoke<AudioDeviceInfo[]>("list_audio_devices"),
      ])

      setMonitors(monitorList)
      setWindows(windowList)
      setAudioDevices(deviceList)
    } catch (e) {
      setError(String(e))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    refresh()
  }, [refresh])

  return { monitors, windows, audioDevices, loading, error, refresh }
}
