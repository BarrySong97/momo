import { Outlet, createRootRoute } from "@tanstack/react-router"
import { Toaster } from "@lumo/ui"
import { useEffect, useState } from "react"

import { Titlebar } from "@/components/Titlebar"

function RootRouteLayout() {
  const [windowLabel, setWindowLabel] = useState<string | null>(null)

  useEffect(() => {
    async function getLabel() {
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window")
        setWindowLabel(getCurrentWindow().label)
      } catch {
        // Not in Tauri — default to bar layout
        setWindowLabel("recording-bar")
      }
    }
    getLabel()
  }, [])

  if (!windowLabel) return null

  // Recording bar: minimal transparent floating toolbar
  // Window is taller than the bar to allow popovers to render above it
  if (windowLabel === "recording-bar") {
    return (
      <div className="flex h-dvh w-dvw items-end bg-transparent">
        <Outlet />
        <Toaster />
      </div>
    )
  }

  // Video preview: standard window with titlebar
  return (
    <div className="flex h-dvh min-h-0 flex-col bg-background">
      <Titlebar />
      <main className="flex min-h-0 flex-1 overflow-auto">
        <Outlet />
      </main>
      <Toaster />
    </div>
  )
}

export const Route = createRootRoute({
  component: RootRouteLayout,
})
