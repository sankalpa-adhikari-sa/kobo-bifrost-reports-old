import * as stylex from "@stylexjs/stylex"
import { useQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { CalendarClock, ClipboardList, FileSpreadsheet, Plus, SlidersHorizontal } from "lucide-react"
import { useMemo } from "react"

import { type Column, DataTable, type Grouping, NameCell, type View } from "@/components/data-table"
import { fileKind } from "@/components/file-kind"
import { LinkButton } from "@/components/link-button"
import { OpenShared } from "@/components/open-shared"
import { scheduleText, useReportActions } from "@/components/report-parts"
import { useRun } from "@/components/run"
import { Button } from "@/components/ui/button"
import { Empty, Pill, ProblemNotice, Tile } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { queries } from "@/lib/api"
import type { ReportInfo } from "@/lib/bindings/ReportInfo"
import { type FilterField, optionsIn } from "@/lib/filters"
import { capital, moment } from "@/lib/format"
import { space } from "@/styles/tokens.stylex"

const isReady = (r: ReportInfo) => r.ready
const isAutomatic = (r: ReportInfo) => r.schedule.every !== "never"
const formOf = (r: ReportInfo) => r.formName
const howOften = (r: ReportInfo) => ({ never: "Only when I click", hour: "Every hour", day: "Every day", week: "Every week" })[r.schedule.every]
const searched = (r: ReportInfo) => `${r.name} ${r.formName} ${r.templateName}`

const columns: Column<ReportInfo>[] = [
  {
    id: "name",
    label: "Report",
    sort: (r) => r.name,
    cell: (r) => <NameCell tile={<Tile icon={fileKind(r.word).icon} tone={isReady(r) ? "good" : "warn"} />} name={r.name} about={isReady(r) ? r.templateName : "Not set up yet"} />,
  },
  { id: "form", label: "Form", width: "17%", from: 760, sort: formOf, cell: formOf },
  {
    id: "schedule",
    label: "Created automatically",
    width: 196,
    from: 900,
    sort: (r) => scheduleText(r.schedule),
    cell: (r) => isAutomatic(r) && <Pill icon={CalendarClock}>{scheduleText(r.schedule)}</Pill>,
  },
  { id: "last", label: "Last file", width: 130, from: 620, sort: (r) => r.lastFileAt, downFirst: true, cell: (r) => capital(moment(r.lastFileAt)) },
  { id: "action", width: 160, end: true, cell: (r) => <Action report={r} /> },
]

const views: View<ReportInfo>[] = [
  { value: "all", label: "All" },
  { value: "automatic", label: "Automatic", has: isAutomatic },
  { value: "unready", label: "Not set up yet", has: (r) => !isReady(r) },
]

const groupings: Grouping<ReportInfo>[] = [{ value: "form", label: "Form", of: formOf }]

export function ReportsPage() {
  const reports = useQuery(queries.reports)
  const navigate = useNavigate()
  const { menuOf, windows } = useReportActions()
  const filters = useMemo(
    (): FilterField<ReportInfo>[] => [
      { key: "form", label: "Form", icon: ClipboardList, value: formOf, options: optionsIn(reports.data ?? [], formOf) },
      { key: "often", label: "How often", icon: CalendarClock, value: howOften, options: optionsIn(reports.data ?? [], howOften) },
    ],
    [reports.data],
  )
  return (
    <Page
      title="Reports"
      description="Each report fills one of your Excel or Word files with the answers of a form."
      actions={
        reports.data?.length !== 0 && (
          <>
            <OpenShared />
            <LinkButton to="/new" variant="primary" icon={Plus}>
              New report
            </LinkButton>
          </>
        )
      }
    >
      {reports.error ? (
        <ProblemNotice error={reports.error} />
      ) : (
        <DataTable
          name="reports"
          rows={reports.data}
          columns={columns}
          rowKey={(r) => r.id}
          rowName={(r) => r.name}
          text={searched}
          searchLabel="Search reports"
          views={views}
          filters={filters}
          groupings={groupings}
          onOpen={(r) => void navigate({ to: "/reports/$id", params: { id: r.id } })}
          menu={menuOf}
          empty={
            <Empty
              icon={FileSpreadsheet}
              title="Make your first report"
              action={
                <div {...stylex.props(styles.start)}>
                  <LinkButton to="/new" variant="primary" size="lg" icon={Plus}>
                    New report
                  </LinkButton>
                  <OpenShared size="lg" />
                </div>
              }
            >
              Choose a form and the Excel or Word file you already use. Show once where each answer goes, and from then on one click fills it.
            </Empty>
          }
        />
      )}
      {windows}
    </Page>
  )
}

function Action({ report }: { report: ReportInfo }) {
  const run = useRun()
  return isReady(report) ? (
    <Button size="sm" icon={fileKind(report.word).icon} onClick={() => run(report)}>
      Create {fileKind(report.word).name} file
    </Button>
  ) : (
    <LinkButton size="sm" to="/reports/$id/design" params={{ id: report.id }} icon={SlidersHorizontal}>
      Finish setting up
    </LinkButton>
  )
}

const styles = stylex.create({
  start: { display: "flex", flexWrap: "wrap", justifyContent: "center", gap: space[2] },
})
