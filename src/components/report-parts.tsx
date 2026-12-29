// What the reports list and a report's own page share.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { save } from "@tauri-apps/plugin-dialog"
import { Copy, ListChecks, PencilLine, Share2, SlidersHorizontal, Trash2 } from "lucide-react"
import { type ReactNode, useRef, useState } from "react"

import { fileKind } from "@/components/file-kind"
import { Button } from "@/components/ui/button"
import { Field, Input } from "@/components/ui/controls"
import { Confirm, Dialog } from "@/components/ui/dialog"
import type { MenuEntry } from "@/components/ui/menu"
import { Notice } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { ReportInfo } from "@/lib/bindings/ReportInfo"
import type { Schedule } from "@/lib/bindings/Schedule"
import { clock } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

export const weekdays = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]

export function scheduleText(s: Schedule): string | null {
  if (s.every === "hour") return "Every hour"
  if (s.every === "day") return `Every day at ${clock(s.time)}`
  if (s.every === "week") return `Every ${weekdays[s.weekday]} at ${clock(s.time)}`
  return null
}

type Asking = { what: "rename" | "delete" | "share"; report: ReportInfo }

/** What can be done with a report, for its menu, and the windows that some of it opens. */
export function useReportActions({ onDeleted }: { onDeleted?: () => void } = {}): { menuOf: (report: ReportInfo) => MenuEntry[]; windows: ReactNode } {
  const client = useQueryClient()
  const navigate = useNavigate()
  const [asking, setAsking] = useState<Asking | null>(null)
  // Kept while its window fades out.
  const last = useRef(asking)
  if (asking) last.current = asking
  const report = last.current?.report
  const close = () => setAsking(null)
  const changed = () => client.invalidateQueries({ queryKey: queries.reports.queryKey })

  const remove = useMutation({
    mutationFn: (r: ReportInfo) => api.deleteReport(r.id),
    onSuccess: (_, r) => {
      close()
      void changed()
      void client.invalidateQueries({ queryKey: ["files"] })
      toast.done(`“${r.name}” was deleted`)
      onDeleted?.()
    },
    onError: (e) => toast.problem(e),
  })
  const duplicate = useMutation({
    mutationFn: (r: ReportInfo) => api.duplicateReport(r.id),
    onSuccess: (id) => {
      void changed()
      void navigate({ to: "/reports/$id", params: { id } })
    },
    onError: (e) => toast.problem(e),
  })

  return {
    menuOf: (r) => [
      { label: "Set up", icon: SlidersHorizontal, onClick: () => void navigate({ to: "/reports/$id/design", params: { id: r.id } }) },
      { label: "Check the answers", icon: ListChecks, onClick: () => void navigate({ to: "/reports/$id/check", params: { id: r.id } }) },
      { label: "Rename", icon: PencilLine, onClick: () => setAsking({ what: "rename", report: r }) },
      { label: "Make a copy", icon: Copy, onClick: () => duplicate.mutate(r) },
      { label: "Share the setup", icon: Share2, onClick: () => setAsking({ what: "share", report: r }) },
      "separator",
      { label: "Delete", icon: Trash2, danger: true, onClick: () => setAsking({ what: "delete", report: r }) },
    ],
    windows: report && (
      <>
        <RenameDialog key={`${report.id}-${report.name}`} report={report} open={asking?.what === "rename"} onClose={close} />
        <ShareDialog report={report} open={asking?.what === "share"} onClose={close} />
        <Confirm
          open={asking?.what === "delete"}
          onClose={close}
          title={`Delete “${report.name}”?`}
          description="Its setup is lost. The files it already created stay in their folder."
          action="Delete report"
          pending={remove.isPending}
          onConfirm={() => remove.mutate(report)}
        />
      </>
    ),
  }
}

function ShareDialog({ report, open, onClose }: { report: ReportInfo; open: boolean; onClose: () => void }) {
  const share = useMutation({
    mutationFn: async () => {
      const path = await save({
        title: "Save the shared report",
        defaultPath: `${report.name.replace(/[\\/:*?"<>|]/g, " ").trim()}.koboreport`,
        filters: [{ name: "Shared report", extensions: ["koboreport"] }],
      })
      if (path) await api.shareReport(report.id, path)
      return !!path
    },
    onSuccess: (saved) => {
      if (!saved) return
      onClose()
      toast.done(`“${report.name}” was saved`, { description: "Send the file to your colleague." })
    },
    onError: (e) => toast.problem(e),
  })
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={`Share “${report.name}”`}
      description="Makes one file with the setup of this report. A colleague opens it on the Reports page of their app."
      footer={
        <Button variant="primary" pending={share.isPending} onClick={() => share.mutate()}>
          Save the file
        </Button>
      }
    >
      <Notice tone="warn">Your {fileKind(report.word).name} file “{report.templateName}” goes along as it is, with any names or numbers already written in it.</Notice>
      <p {...stylex.props(styles.about)}>Submissions, created files and your token are not in it. Your colleague needs their own KoboToolbox account that can see the form.</p>
    </Dialog>
  )
}

function RenameDialog({ report, open, onClose }: { report: ReportInfo; open: boolean; onClose: () => void }) {
  const client = useQueryClient()
  const [name, setName] = useState(report.name)
  const rename = useMutation({
    mutationFn: () => api.renameReport(report.id, name),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: queries.reports.queryKey })
      void client.invalidateQueries({ queryKey: ["report", report.id] })
      onClose()
    },
    onError: (e) => toast.problem(e),
  })
  return (
    <Dialog open={open} onClose={onClose} title="Rename report">
      <form
        {...stylex.props(styles.form)}
        onSubmit={(e) => {
          e.preventDefault()
          rename.mutate()
        }}
      >
        <Field label="Name" help="The names of its files stay as you set them up.">
          <Input value={name} onValueChange={setName} autoFocus onFocus={(e) => e.currentTarget.select()} />
        </Field>
        <Button type="submit" variant="primary" pending={rename.isPending} disabled={!name.trim()} style={styles.submit}>
          Save
        </Button>
      </form>
    </Dialog>
  )
}

const styles = stylex.create({
  form: { display: "flex", flexDirection: "column", gap: space[4] },
  about: { fontSize: font.ui, lineHeight: 1.55, color: colors.mutedForeground },
  submit: { alignSelf: "flex-end" },
})
