// Everyone in a form, with how far their documents are.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery } from "@tanstack/react-query"
import { getRouteApi, useNavigate } from "@tanstack/react-router"
import { ClipboardPen, FileText, Plus, RefreshCw, UserRound, UserRoundCheck, Users } from "lucide-react"
import { useEffect, useMemo, useState } from "react"

import { type Column, DataTable, type Grouping, NameCell, type View } from "@/components/data-table"
import { LinkButton } from "@/components/link-button"
import { doing, share } from "@/components/run"
import { type Shown, SubmissionDialog } from "@/components/submission-dialog"
import { Button } from "@/components/ui/button"
import { Select } from "@/components/ui/controls"
import { Empty, ProblemNotice, ProgressBar, Tile } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { answersChanged, api, queries } from "@/lib/api"
import type { DocumentName } from "@/lib/bindings/DocumentName"
import type { PersonRow } from "@/lib/bindings/PersonRow"
import type { Progress } from "@/lib/bindings/Progress"
import type { ReportInfo } from "@/lib/bindings/ReportInfo"
import type { Stage } from "@/lib/bindings/Stage"
import type { FilterField } from "@/lib/filters"
import { capital, moment, periodOf, periods } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

const route = getRouteApi("/people")

export const stages: Record<Stage, string> = { made: "Made", toMake: "To make", notFor: "Not for this person" }

const count = (p: PersonRow, stage: Stage) => p.documents.filter((s) => s === stage).length
const isDone = (p: PersonRow) => count(p, "made") > 0 && count(p, "toMake") === 0

const views: View<PersonRow>[] = [
  { value: "all", label: "All" },
  { value: "none", label: "Nothing made yet", has: (p) => count(p, "made") === 0 && count(p, "toMake") > 0 },
  { value: "some", label: "Some to make", has: (p) => count(p, "made") > 0 && count(p, "toMake") > 0 },
  { value: "done", label: "All made", has: isDone },
]

const groupings: Grouping<PersonRow>[] = [{ value: "sent", label: "When it was sent", of: (p) => periodOf(p.submitted), rank: (g) => periods.indexOf(g) }]

const columnsOf = (documents: readonly DocumentName[]): Column<PersonRow>[] => [
  {
    id: "name",
    label: "Name",
    sort: (p) => p.who,
    cell: (p) => <NameCell tile={<Tile icon={isDone(p) ? UserRoundCheck : UserRound} tone={isDone(p) ? "good" : "idle"} />} name={p.who} about={p.about} />,
  },
  { id: "documents", label: "Documents", width: 190, sort: (p) => count(p, "made"), downFirst: true, cell: (p) => <Documents person={p} documents={documents} /> },
  { id: "last", label: "Last document", width: 150, from: 760, sort: (p) => p.lastFileAt, downFirst: true, cell: (p) => capital(moment(p.lastFileAt)) },
  { id: "sent", label: "Sent", width: 144, from: 620, sort: (p) => p.submitted, downFirst: true, cell: (p) => capital(moment(p.submitted)) },
]

/** A dot for each document, and how many there are. */
function Documents({ person, documents }: { person: PersonRow; documents: readonly DocumentName[] }) {
  const all = person.documents.length - count(person, "notFor")
  if (all === 0) return <span {...stylex.props(styles.quiet)}>None for this person</span>
  return (
    <span title={documents.map((d, i) => `${d.name}: ${stages[person.documents[i] ?? "toMake"].toLowerCase()}`).join("\n")} {...stylex.props(styles.documents)}>
      {all <= 8 && (
        <span aria-hidden {...stylex.props(styles.dots)}>
          {person.documents.map((s, i) => s !== "notFor" && <span key={documents[i]?.report ?? i} {...stylex.props(styles.dot, s === "made" && styles.dotMade)} />)}
        </span>
      )}
      <span>
        {count(person, "made")} of {all} made
      </span>
    </span>
  )
}

const KEPT = "people.form"

/** Forms that have documents for each person, by name. */
function formsWith(reports: readonly ReportInfo[]) {
  const forms = new Map(reports.filter((r) => r.perPerson && r.ready).map((r) => [r.formUid, r.formName]))
  return [...forms].map(([value, label]) => ({ value, label })).sort((a, b) => a.label.localeCompare(b.label))
}

export function PeoplePage() {
  const reports = useQuery(queries.reports)
  const wanted = route.useSearch().form ?? localStorage.getItem(KEPT)
  const forms = useMemo(() => formsWith(reports.data ?? []), [reports.data])
  const uid = (forms.find((f) => f.value === wanted) ?? forms[0])?.value
  useEffect(() => {
    if (uid) localStorage.setItem(KEPT, uid)
  }, [uid])
  if (uid) return <Loaded key={uid} uid={uid} forms={forms} />
  return (
    <Page title="People" description={about}>
      {reports.error ? (
        <ProblemNotice error={reports.error} />
      ) : (
        reports.data && (
          <Empty
            icon={Users}
            title="No documents for people yet"
            action={
              <LinkButton to="/new" variant="primary" size="lg" icon={Plus}>
                New report
              </LinkButton>
            }
          >
            Make a report from a Word letter to one person, such as an agreement. The app makes it for everyone in the form, and they all show up here with their documents.
          </Empty>
        )
      )}
    </Page>
  )
}

const about = "Everyone in a form, with the documents that are made for each of them."

function Loaded({ uid, forms }: { uid: string; forms: { value: string; label: string }[] }) {
  const people = useQuery(queries.people(uid))
  const navigate = useNavigate()
  const [progress, setProgress] = useState<Progress>()
  const [shown, setShown] = useState<Shown | null>(null)
  const refresh = useMutation({
    mutationFn: () => api.refreshForm(uid, setProgress),
    onSuccess: () => answersChanged(uid),
    onError: (e) => toast.problem(e),
    onSettled: () => setProgress(undefined),
  })
  const documents = people.data?.documents
  const columns = useMemo(() => columnsOf(documents ?? []), [documents])
  const filters = useMemo(
    () =>
      (documents ?? []).map((d, i): FilterField<PersonRow> => {
        const value = (p: PersonRow) => stages[p.documents[i] ?? "toMake"]
        const of = (label: string) => ({ value: label, label, count: people.data?.people.filter((p) => value(p) === label).length })
        return { key: String(d.report), label: d.name, icon: FileText, value, options: Object.values(stages).map(of).filter((o) => o.count) }
      }),
    [documents, people.data],
  )
  const open = (p: PersonRow) => void navigate({ to: "/people/$uid/$id", params: { uid, id: p.id } })
  return (
    <Page
      title="People"
      description={about}
      actions={
        <>
          {forms.length > 1 && <Select aria-label="Form" value={uid} options={forms} onChange={(form) => void navigate({ to: "/people", search: { form } })} style={styles.form} />}
          <Button icon={RefreshCw} pending={refresh.isPending} onClick={() => refresh.mutate()}>
            Get new submissions
          </Button>
          <LinkButton to="/new" search={{ form: uid }} variant="primary" icon={Plus}>
            New document
          </LinkButton>
        </>
      }
    >
      {refresh.isPending && progress && <ProgressBar label={doing(progress)} value={share(progress)} />}
      {people.error ? (
        <ProblemNotice error={people.error} action={<Button onClick={() => void people.refetch()}>Try again</Button>} />
      ) : (
        <DataTable
          name={`people-${uid}`}
          rows={people.data?.people}
          columns={columns}
          rowKey={(p) => p.id}
          rowName={(p) => p.who}
          text={searched}
          searchLabel="Search people"
          views={views}
          filters={filters}
          groupings={groupings}
          onOpen={open}
          menu={(p) => [
            { label: "Open", icon: UserRound, onClick: () => open(p) },
            { label: "Read or correct the answers", icon: ClipboardPen, onClick: () => setShown({ id: p.id, who: p.who }) },
          ]}
          empty={
            <Empty icon={Users} title="No submissions yet">
              People show up here after the form is filled in for the first time.
            </Empty>
          }
        />
      )}
      <SubmissionDialog uid={uid} shown={shown} language={0} onClose={() => setShown(null)} />
    </Page>
  )
}

const searched = (p: PersonRow) => `${p.who} ${p.about}`

const styles = stylex.create({
  form: { width: 240 },
  quiet: { color: colors.mutedForeground },
  documents: { display: "inline-flex", alignItems: "center", gap: space[2], fontSize: font.ui, fontVariantNumeric: "tabular-nums" },
  dots: { display: "inline-flex", gap: 3 },
  dot: { boxSizing: "border-box", width: 8, height: 8, borderWidth: 1.5, borderStyle: "solid", borderColor: colors.mutedForeground, borderRadius: radius.full, opacity: 0.6 },
  dotMade: { borderColor: colors.primary, backgroundColor: colors.primary, opacity: 1 },
})
