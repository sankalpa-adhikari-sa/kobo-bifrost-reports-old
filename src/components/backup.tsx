import * as stylex from "@stylexjs/stylex"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { open, save } from "@tauri-apps/plugin-dialog"
import { ArchiveRestore, Save } from "lucide-react"
import { useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Notice, ProblemNotice } from "@/components/ui/feedback"
import { PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api } from "@/lib/api"
import type { BackupInfo } from "@/lib/bindings/BackupInfo"
import { moment, plural } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

const filters = [{ name: "Backup", extensions: ["kobobackup"] }]

function holds(b: BackupInfo): string {
  const all = [plural(b.reports.length, "report"), b.corrections > 0 && plural(b.corrections, "correction"), b.facts > 0 && `${plural(b.facts, "text")} for documents`].filter((t) => t !== false)
  return all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${all.at(-1)}` : (all[0] ?? "")
}

/** All reports and corrections in one file, and back again. */
export function BackupRows() {
  const client = useQueryClient()
  const [found, setFound] = useState<{ path: string; info: BackupInfo } | null>(null)
  // Kept while its window fades out.
  const last = useRef(found)
  if (found) last.current = found

  const make = useMutation({
    mutationFn: async () => {
      const day = new Date().toLocaleDateString("sv-SE")
      const path = await save({ title: "Save a backup", defaultPath: `Kobo Bifrost Reports ${day}.kobobackup`, filters })
      return path ? api.saveBackup(path) : null
    },
    onSuccess: (b) => b && toast.done("The backup was saved", { description: `It holds ${holds(b)}.` }),
    onError: (e) => toast.problem(e),
  })
  const look = useMutation({
    mutationFn: async () => {
      const path = await open({ title: "Open a backup", filters })
      return path ? { path, info: await api.openBackup(path) } : null
    },
    onSuccess: setFound,
    onError: (e) => toast.problem(e),
  })
  const restore = useMutation({
    mutationFn: (path: string) => api.restoreBackup(path),
    onSuccess: (added) => {
      setFound(null)
      for (const queryKey of [["reports"], ["report"], ["forms"], ["form"], ["check"], ["preview"], ["people"]]) void client.invalidateQueries({ queryKey })
      const count = added.reports.length + added.corrections + added.facts
      toast.done(count === 0 ? "Everything in the backup is here already" : `${holds(added)} ${count === 1 ? "was" : "were"} added`)
    },
  })
  const shown = last.current
  return (
    <>
      <PanelRow icon={Save} title="Save a backup" text="All your reports with their Excel and Word files, your corrections and what you wrote for documents, in one file. For a new computer, or if this one breaks.">
        <Button size="sm" pending={make.isPending} onClick={() => make.mutate()}>
          Save a backup
        </Button>
      </PanelRow>
      <PanelRow icon={ArchiveRestore} title="Bring back a backup" text="Adds what is missing here. What you already have stays as it is.">
        <Button size="sm" pending={look.isPending} onClick={() => look.mutate()}>
          Open a backup
        </Button>
      </PanelRow>
      <Dialog
        open={!!found}
        onClose={() => {
          setFound(null)
          restore.reset()
        }}
        busy={restore.isPending}
        title="Bring back this backup?"
        description={shown && `Saved ${moment(shown.info.savedAt)}. It holds ${holds(shown.info)}.`}
        footer={
          <Button variant="primary" pending={restore.isPending} onClick={() => shown && restore.mutate(shown.path)}>
            Add them
          </Button>
        }
      >
        {shown && shown.info.reports.length > 0 && (
          <ul {...stylex.props(styles.names)}>
            {shown.info.reports.slice(0, 12).map((name, i) => (
              <li key={`${i}-${name}`}>{name}</li>
            ))}
            {shown.info.reports.length > 12 && <li>and {shown.info.reports.length - 12} more</li>}
          </ul>
        )}
        <Notice>Reports that make files by the clock go on doing so here. Turn that off on one of the computers if both are in use.</Notice>
        {restore.error && <ProblemNotice error={restore.error} />}
      </Dialog>
    </>
  )
}

const styles = stylex.create({
  names: { display: "flex", flexDirection: "column", gap: space[1], maxHeight: 220, overflowY: "auto", paddingInlineStart: space[5], listStyleType: "disc", fontSize: font.ui, color: colors.mutedForeground, overflowWrap: "anywhere" },
})
