import { useQuery } from "@tanstack/react-query"
import type { Update } from "@tauri-apps/plugin-updater"
import { ArrowDownToLine, ExternalLink } from "lucide-react"

import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import { install, openDownloads, updatesItselfQuery, useInstalling } from "@/lib/updates"

/** Installs the new version, or opens its page where only the system can install it. */
export function useUpdating(update: Update) {
  const installing = useInstalling()
  const { data: itself = true } = useQuery(updatesItselfQuery)
  const start = () => (itself ? install(update).catch((e) => toast.problem(e, "The update did not work")) : openDownloads().catch(toast.problem))
  return { installing, itself, start }
}

export function UpdateButton({ update, children }: { update: Update; children: string }) {
  const { installing, itself, start } = useUpdating(update)
  return (
    <Button size="sm" variant="primary" icon={itself ? ArrowDownToLine : ExternalLink} pending={!!installing} onClick={start}>
      {!itself ? "Go to download" : installing ? (installing.value === null ? "Downloading…" : `Downloading ${installing.value}%`) : children}
    </Button>
  )
}
