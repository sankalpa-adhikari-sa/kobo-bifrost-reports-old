import { useQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { Archive, ClipboardList, Plus, RefreshCw, TableProperties, UserRound } from "lucide-react"
import { useMemo } from "react"

import { type Column, DataTable, type Grouping, NameCell, type View } from "@/components/data-table"
import { useForms } from "@/components/form-list"
import { Button } from "@/components/ui/button"
import { Empty, ProblemNotice, Tile } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { queries } from "@/lib/api"
import type { FormInfo } from "@/lib/bindings/FormInfo"
import { type FilterField, optionsIn } from "@/lib/filters"
import { capital, moment } from "@/lib/format"

type Row = FormInfo & { reports: number }

const stateOf = (f: Row) => (f.active ? "Open" : "Archived")
const ownerOf = (f: Row) => f.owner
const downloadedOf = (f: Row) => (f.syncedAt ? "Downloaded" : "Not downloaded")
const named = (f: Row) => f.name

const columns: Column<Row>[] = [
  { id: "name", label: "Form", sort: named, cell: (f) => <NameCell tile={<Tile icon={f.active ? ClipboardList : Archive} tone={f.active ? "good" : "idle"} />} name={f.name} about={!f.active && "Archived"} /> },
  { id: "submissions", label: "Submissions", width: 128, end: true, sort: (f) => f.submissions, downFirst: true, cell: (f) => f.submissions.toLocaleString("en") },
  { id: "last", label: "Last submission", width: 164, sort: (f) => f.lastSubmission, downFirst: true, cell: (f) => capital(moment(f.lastSubmission)) },
  { id: "reports", label: "Reports", width: 108, from: 760, end: true, sort: (f) => f.reports, downFirst: true, cell: (f) => f.reports || "" },
  { id: "downloaded", label: "Downloaded", width: 164, from: 900, sort: (f) => f.syncedAt, downFirst: true, cell: (f) => capital(moment(f.syncedAt)) },
  { id: "owner", label: "Owner", width: 140, hidden: true, sort: ownerOf, cell: ownerOf },
]

const views: View<Row>[] = [
  { value: "all", label: "All" },
  { value: "used", label: "Used in a report", has: (f) => f.reports > 0 },
  { value: "archived", label: "Archived", has: (f) => !f.active },
]

const groupings: Grouping<Row>[] = [
  { value: "state", label: "State", of: stateOf },
  { value: "owner", label: "Owner", of: ownerOf },
]

export function FormsPage() {
  const forms = useForms()
  const reports = useQuery(queries.reports)
  const navigate = useNavigate()
  const rows = useMemo(() => forms.list?.map((f): Row => ({ ...f, reports: reports.data?.filter((r) => r.formUid === f.uid).length ?? 0 })), [forms.list, reports.data])
  const filters = useMemo(
    () =>
      (
        [
          ["owner", "Owner", UserRound, ownerOf],
          ["downloaded", "Submissions", TableProperties, downloadedOf],
        ] as const
      ).map(([key, label, icon, value]): FilterField<Row> => ({ key, label, icon, value, options: optionsIn(rows ?? [], value) })),
    [rows],
  )
  const open = (f: Row) => void navigate({ to: "/forms/$uid", params: { uid: f.uid } })
  return (
    <Page
      title="Forms"
      description="The deployed forms of your KoboToolbox account. Open one to look at its answers."
      actions={
        <Button icon={RefreshCw} pending={forms.refreshing} onClick={forms.refresh}>
          Look for new forms
        </Button>
      }
    >
      {forms.error && <ProblemNotice error={forms.error} />}
      {!(forms.error && !rows?.length) && (
        <DataTable
          name="forms"
          rows={rows}
          columns={columns}
          rowKey={(f) => f.uid}
          rowName={named}
          text={named}
          searchLabel="Search forms"
          views={views}
          filters={filters}
          groupings={groupings}
          onOpen={open}
          menu={(f) => [
            { label: "Look at the answers", icon: TableProperties, onClick: () => open(f) },
            { label: "New report from this form", icon: Plus, onClick: () => void navigate({ to: "/new", search: { form: f.uid } }) },
          ]}
          empty={
            <Empty icon={ClipboardList} title="No forms yet">
              A form shows here once it is deployed in KoboToolbox.
            </Empty>
          }
        />
      )}
    </Page>
  )
}
