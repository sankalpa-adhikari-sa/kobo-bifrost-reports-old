import { useMutation, useQueryClient } from "@tanstack/react-query"
import { CalendarClock, FileSpreadsheet, FileX2, FolderOpen, ListX, MousePointerClick } from "lucide-react"
import { type ReactNode, useMemo } from "react"

import { fileKind, isWordFile } from "@/components/file-kind"
import { type Column, DataTable, type Grouping, NameCell, type View } from "@/components/data-table"
import { Button } from "@/components/ui/button"
import { Pill, Tile } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api } from "@/lib/api"
import type { FileInfo } from "@/lib/bindings/FileInfo"
import { type FilterField, optionsIn } from "@/lib/filters"
import { capital, moment, periodOf, periods } from "@/lib/format"

const how = (f: FileInfo) => (f.automatic ? "Automatically" : "By hand")

const columns: Column<FileInfo>[] = [
  {
    id: "name",
    label: "File",
    sort: (f) => f.name,
    cell: (f) => <NameCell tile={<Tile icon={f.missing ? FileX2 : fileKind(isWordFile(f.name)).icon} tone={f.missing ? "warn" : "good"} />} name={f.name} about={f.missing && "Moved or deleted"} />,
  },
  { id: "report", label: "Report", width: "20%", from: 720, sort: (f) => f.reportName, cell: (f) => f.reportName },
  { id: "created", label: "Created", width: 144, sort: (f) => f.createdAt, downFirst: true, cell: (f) => capital(moment(f.createdAt)) },
  { id: "submissions", label: "Submissions", width: 124, from: 660, sort: (f) => f.submissions, downFirst: true, end: true, cell: (f) => f.submissions.toLocaleString("en") },
  { id: "how", label: "Made", width: 136, from: 860, sort: how, cell: (f) => (f.automatic ? <Pill icon={CalendarClock}>{how(f)}</Pill> : how(f)) },
  {
    id: "open",
    width: 76,
    end: true,
    cell: (f) => (
      <Button size="sm" disabled={f.missing} aria-label={`Open ${f.name}`} onClick={() => api.openFile(f.id).catch(toast.problem)}>
        Open
      </Button>
    ),
  },
]
const columnsOf = {
  report: columns.filter((c) => c.id !== "report"),
  submission: columns.filter((c) => !["submissions", "how"].includes(c.id)),
}

const views: View<FileInfo>[] = [
  { value: "all", label: "All" },
  { value: "automatic", label: "Automatic", has: (f) => f.automatic },
  { value: "hand", label: "By hand", has: (f) => !f.automatic },
]

const groupings: Grouping<FileInfo>[] = [
  { value: "day", label: "When", of: (f) => periodOf(f.createdAt), rank: (g) => periods.indexOf(g) },
  { value: "report", label: "Report", of: (f) => f.reportName },
]

const fields = (files: readonly FileInfo[], ofReport: boolean): FilterField<FileInfo>[] => {
  const field = (key: string, label: string, icon: FilterField<FileInfo>["icon"], value: (f: FileInfo) => string) => ({ key, label, icon, value, options: optionsIn(files, value) })
  return [
    ofReport ? field("how", "Made", MousePointerClick, how) : field("report", "Report", FileSpreadsheet, (f) => f.reportName),
    field("state", "File", FileX2, (f) => (f.missing ? "Moved or deleted" : "In its folder")),
  ]
}

/** Files the app made, everywhere or of one report or submission. */
export function FilesTable({ files, of, title, empty }: { files: readonly FileInfo[] | undefined; of?: "report" | "submission"; title?: string; empty?: ReactNode }) {
  const client = useQueryClient()
  const forget = useMutation({
    mutationFn: api.forgetFile,
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ["files"] })
      void client.invalidateQueries({ queryKey: ["person"] })
      void client.invalidateQueries({ queryKey: ["people"] })
    },
    onError: (e) => toast.problem(e),
  })
  const filters = useMemo(() => fields(files ?? [], of === "report"), [files, of])
  return (
    <DataTable
      name={of ? `${of}-files` : "files"}
      title={title}
      rows={files}
      columns={of ? columnsOf[of] : columns}
      rowKey={(f) => f.id}
      rowName={(f) => f.name}
      text={searched}
      searchLabel="Search files"
      views={of ? undefined : views}
      filters={filters}
      groupings={of === "report" ? groupings.slice(0, 1) : groupings}
      defaultGroup={of ? "" : "day"}
      menu={(f) => [
        { label: "Open", icon: fileKind(isWordFile(f.name)).icon, disabled: f.missing, onClick: () => void api.openFile(f.id).catch(toast.problem) },
        { label: "Show in folder", icon: FolderOpen, disabled: f.missing, onClick: () => void api.showFile(f.id).catch(toast.problem) },
        "separator",
        { label: "Take off this list", icon: ListX, onClick: () => forget.mutate(f.id) },
      ]}
      empty={empty}
    />
  )
}

const searched = (f: FileInfo) => `${f.name} ${f.reportName}`
