import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { getRouteApi, Link, useNavigate } from "@tanstack/react-router"
import { CalendarClock, ClipboardList, Clock, Ellipsis, Files, GitCompare, Grid2x2Check, ListChecks, SlidersHorizontal } from "lucide-react"

import { BackgroundSwitch } from "@/components/background-switch"
import { fileKind } from "@/components/file-kind"
import { FilesTable } from "@/components/files-table"
import { LinkButton } from "@/components/link-button"
import { scheduleText, useReportActions, weekdays } from "@/components/report-parts"
import { useRun } from "@/components/run"
import { Summary } from "@/components/summary"
import { Button } from "@/components/ui/button"
import { Input, Select, Switch } from "@/components/ui/controls"
import { Empty, Notice, Pill, ProblemNotice } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { Menu } from "@/components/ui/menu"
import { Page, Panel, PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { ReportInfo } from "@/lib/bindings/ReportInfo"
import type { Schedule } from "@/lib/bindings/Schedule"
import { capital, moment } from "@/lib/format"
import { colors, font } from "@/styles/tokens.stylex"

const route = getRouteApi("/reports/$id")

export function ReportPage() {
  const { id } = route.useParams()
  const reports = useQuery(queries.reports)
  const files = useQuery({ ...queries.files(id), staleTime: 0 })
  const run = useRun()
  const navigate = useNavigate()
  const { menuOf, windows } = useReportActions({ onDeleted: () => void navigate({ to: "/" }) })
  const report = reports.data?.find((r) => r.id === id)
  if (!report) {
    return (
      <Page title={reports.isPending ? "…" : "This report does not exist any more"}>
        {reports.error && <ProblemNotice error={reports.error} />}
      </Page>
    )
  }
  const { ready } = report
  const { name: kind, icon: KindIcon } = fileKind(report.word)
  return (
    <Page
      title={report.name}
      state={ready ? <Pill tone="good">Ready</Pill> : <Pill tone="warn">Not set up yet</Pill>}
      description={`Fills your ${kind} file with the answers of a form.`}
      actions={
        <>
          <LinkButton to="/reports/$id/design" params={{ id }} variant={ready ? "outline" : "primary"} icon={SlidersHorizontal}>
            Set up
          </LinkButton>
          <Button variant={ready ? "primary" : "outline"} icon={KindIcon} disabled={!ready} onClick={() => run(report)}>
            Create {kind} file
          </Button>
          <Menu trigger={<IconButton size="icon" icon={Ellipsis} label={`More for ${report.name}`} />} items={menuOf(report).slice(1)} />
        </>
      }
    >
      {!ready && <Notice tone="warn">This report is not ready yet. Open “Set up” and choose which answers go into the {kind} file.</Notice>}
      <Summary
        items={[
          {
            icon: ClipboardList,
            label: "Form",
            value: (
              <Link to="/forms/$uid" params={{ uid: report.formUid }} title={report.formName} {...stylex.props(styles.link)}>
                {report.formName}
              </Link>
            ),
          },
          { icon: KindIcon, label: `${kind} file`, value: <span title={report.templateName}>{report.templateName}</span> },
          { icon: Grid2x2Check, label: report.word ? "Blanks filled by the app" : "Cells filled in", value: report.cells.toLocaleString("en") },
          { icon: Clock, label: "Last file", value: report.lastFileAt ? capital(moment(report.lastFileAt)) : "None yet" },
        ]}
      />
      <Panel>
        {ready && report.perPerson && (
          <PanelRow icon={Files} title="One file for each submission" text="See which ones are made, or make one together with the other documents of that submission.">
            <LinkButton size="sm" to="/forms/$uid" params={{ uid: report.formUid }}>
              Open submissions
            </LinkButton>
          </PanelRow>
        )}
        {ready && (
          <PanelRow icon={ListChecks} title="Check the answers" text="Finds missing answers, submissions sent twice and unusual numbers or dates, so you can correct them before the file is made.">
            <LinkButton size="sm" to="/reports/$id/check" params={{ id }}>
              Check now
            </LinkButton>
          </PanelRow>
        )}
        <ScheduleForm report={report} />
      </Panel>
      {files.error ? (
        <ProblemNotice error={files.error} />
      ) : (
        <FilesTable
          of="report"
          title="Files made from this report"
          files={files.data}
          empty={
            <Empty small icon={KindIcon} title="No files yet">
              The files you create from this report show up here.
            </Empty>
          }
        />
      )}
      {windows}
    </Page>
  )
}

function ScheduleForm({ report }: { report: ReportInfo }) {
  const client = useQueryClient()
  const { schedule } = report
  const save = useMutation({
    mutationFn: (next: Schedule) => api.setSchedule(report.id, next),
    // Shown at once, taken back when it could not be saved.
    onMutate: (next) =>
      client.setQueryData(queries.reports.queryKey, (all) => all?.map((r) => (r.id === report.id ? { ...r, schedule: next } : r))),
    onError: (e) => toast.problem(e),
    onSettled: () => client.invalidateQueries({ queryKey: queries.reports.queryKey }),
  })
  const on = schedule.every !== "never"
  const set = (change: Partial<Schedule>) => save.mutate({ ...schedule, ...change })
  return (
    <>
      <PanelRow
        icon={CalendarClock}
        tone={on ? "good" : "idle"}
        title="Create it automatically"
        text={
          on
            ? `${scheduleText(schedule)}. If the app was not running at that time, the file is made when it starts.${report.asks ? " What you wrote last time goes into it again." : ""}`
            : "A new file every hour, day or week."
        }
      >
        <Select
          aria-label="How often"
          value={schedule.every}
          onChange={(every) => set({ every })}
          options={[
            { value: "never", label: "Only when I click" },
            { value: "hour", label: "Every hour" },
            { value: "day", label: "Every day" },
            { value: "week", label: "Every week" },
          ]}
          style={styles.select}
        />
        {schedule.every === "week" && (
          <>
            <span {...stylex.props(styles.word)}>on</span>
            <Select
              aria-label="Day"
              value={String(schedule.weekday)}
              onChange={(day) => set({ weekday: Number(day) })}
              options={weekdays.map((label, i) => ({ value: String(i), label }))}
              style={styles.day}
            />
          </>
        )}
        {(schedule.every === "day" || schedule.every === "week") && (
          <>
            <span {...stylex.props(styles.word)}>at</span>
            <Input type="time" aria-label="Time" value={schedule.time} onValueChange={(time) => time && set({ time })} style={styles.time} />
          </>
        )}
      </PanelRow>
      {on && (
        <PanelRow icon={GitCompare} title="Only when something changed" text="No new file while the submissions are the same as last time.">
          <Switch bare label="Only when something changed" checked={schedule.onlyNew} onChange={(onlyNew) => set({ onlyNew })} />
        </PanelRow>
      )}
      {on && <BackgroundSwitch ofReport />}
    </>
  )
}

const styles = stylex.create({
  link: { outline: "none", textDecorationLine: { default: "none", ":hover": "underline", ":focus-visible": "underline" }, textUnderlineOffset: 3, color: colors.primary },
  select: { width: 190 },
  day: { width: 140 },
  time: { width: 120 },
  word: { fontSize: font.ui, color: colors.mutedForeground },
})
