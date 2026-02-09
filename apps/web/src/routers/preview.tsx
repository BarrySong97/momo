import { createFileRoute } from "@tanstack/react-router"

import { VideoPreview } from "@/components/recorder/VideoPreview"

interface PreviewSearch {
  path: string
}

function PreviewPage() {
  const { path } = Route.useSearch()
  return <VideoPreview videoPath={path} />
}

export const Route = createFileRoute("/preview")({
  component: PreviewPage,
  validateSearch: (search: Record<string, unknown>): PreviewSearch => {
    return { path: (search.path as string) ?? "" }
  },
})
