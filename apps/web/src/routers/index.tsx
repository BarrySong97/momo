import { createFileRoute } from "@tanstack/react-router"

import { RecordingBar } from "@/components/recorder/RecordingBar"

function IndexPage() {
  return <RecordingBar />
}

export const Route = createFileRoute("/")({
  component: IndexPage,
})
