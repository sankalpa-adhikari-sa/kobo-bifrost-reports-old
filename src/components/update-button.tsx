import { useQuery } from "@tanstack/react-query"
import type { Update } from "@tauri-apps/plugin-updater"
import { ArrowDownToLine, ExternalLink } from "lucide-react"

import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import { install, openDownloads, updatesItselfQuery, useInstalling } from "@/lib/updates"

/** Installs the new version, or opens its page where only the system can install it. */
export function UpdateButton({ update, children }: { update: Update; children: string }) {
  const installing = useInstalling()
  const { data: itself } = useQuery(updatesItselfQuery)
  if (itself === false)
    return (
      <Button size="sm" variant="primary" icon={ExternalLink} onClick={() => openDownloads().catch(toast.problem)}>
        Go to download
      </Button>
    )
  return (
    <Button size="sm" variant="primary" icon={ArrowDownToLine} pending={!!installing} onClick={() => install(update).catch((e) => toast.problem(e, "The update did not work"))}>
      {installing ? (installing.value === null ? "Downloading…" : `Downloading ${installing.value}%`) : children}
    </Button>
  )
}
