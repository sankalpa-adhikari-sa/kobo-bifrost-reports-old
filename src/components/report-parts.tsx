// What the reports list and a report's own page share.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { Copy, PencilLine, SlidersHorizontal, Trash2 } from "lucide-react"
import { type ReactNode, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, Input } from "@/components/ui/controls"
import { Confirm, Dialog } from "@/components/ui/dialog"
import type { MenuEntry } from "@/components/ui/menu"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { ReportInfo } from "@/lib/bindings/ReportInfo"
import type { Schedule } from "@/lib/bindings/Schedule"
import { clock } from "@/lib/format"
import { space } from "@/styles/tokens.stylex"

export const weekdays = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]

export function scheduleText(s: Schedule): string | null {
  if (s.every === "hour") return "Every hour"
  if (s.every === "day") return `Every day at ${clock(s.time)}`
  if (s.every === "week") return `Every ${weekdays[s.weekday]} at ${clock(s.time)}`
  return null
}

type Asking = { what: "rename" | "delete"; report: ReportInfo }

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
      { label: "Rename", icon: PencilLine, onClick: () => setAsking({ what: "rename", report: r }) },
      { label: "Make a copy", icon: Copy, onClick: () => duplicate.mutate(r) },
      "separator",
      { label: "Delete", icon: Trash2, danger: true, onClick: () => setAsking({ what: "delete", report: r }) },
    ],
    windows: report && (
      <>
        <RenameDialog key={`${report.id}-${report.name}`} report={report} open={asking?.what === "rename"} onClose={close} />
        <Confirm
          open={asking?.what === "delete"}
          onClose={close}
          title={`Delete “${report.name}”?`}
          description="Its setup is lost. The Excel files it already created stay in their folder."
          action="Delete report"
          pending={remove.isPending}
          onConfirm={() => remove.mutate(report)}
        />
      </>
    ),
  }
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
        <Field label="Name" help="Names in the Excel file name stay as you set them up.">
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
  submit: { alignSelf: "flex-end" },
})
