// Answers of a report that look like mistakes, to correct or to call fine before a file is made.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import type { LucideIcon } from "lucide-react"
import { CalendarX2, Check, CircleDashed, CircleCheckBig, Copy, GitCompare, Hash, PencilLine, RefreshCw } from "lucide-react"
import { useState } from "react"

import { fileKind } from "@/components/file-kind"
import { doing, share, useRun } from "@/components/run"
import { type Shown, SubmissionDialog } from "@/components/submission-dialog"
import { Button } from "@/components/ui/button"
import { Empty, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { Page, Panel } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { answersChanged, api, queries } from "@/lib/api"
import type { Finding } from "@/lib/bindings/Finding"
import type { FindingKind } from "@/lib/bindings/FindingKind"
import type { Progress } from "@/lib/bindings/Progress"
import { plural } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

const route = getRouteApi("/reports/$id/check")

const kinds: Record<FindingKind, { title: string; icon: LucideIcon }> = {
  changed: { title: "Changed in KoboToolbox after you corrected it", icon: GitCompare },
  duplicate: { title: "Maybe sent twice", icon: Copy },
  missing: { title: "Answers that are missing", icon: CircleDashed },
  number: { title: "Unusual numbers", icon: Hash },
  date: { title: "Unusual dates", icon: CalendarX2 },
}

export function CheckPage() {
  const { id } = route.useParams()
  const client = useQueryClient()
  const run = useRun()
  const report = useQuery(queries.reports).data?.find((r) => r.id === id)
  const checked = useQuery(queries.check(id))
  const design = useQuery(queries.report(id)).data?.design
  const [shown, setShown] = useState<Shown | null>(null)
  const [progress, setProgress] = useState<Progress>()
  const uid = report?.formUid ?? ""

  const refresh = useMutation({
    mutationFn: () => api.refreshForm(uid, setProgress),
    onSuccess: () => answersChanged(uid),
    onError: (e) => toast.problem(e),
    onSettled: () => setProgress(undefined),
  })
  const accept = useMutation({
    mutationFn: ({ marks, on }: { marks: string[]; on: boolean }) => api.acceptFindings(id, marks, on),
    onSuccess: (_, { marks, on }) => {
      void client.invalidateQueries({ queryKey: ["check"] })
      if (!on) return
      toast.done(marks.length === 1 ? "It is not shown again" : `${marks.length} are not shown again`, {
        description: "Only when the answer changes.",
        action: { label: "Undo", onClick: () => accept.mutate({ marks, on: false }) },
      })
    },
    onError: (e) => toast.problem(e),
  })
  const leaveOut = useMutation({
    mutationFn: ({ finding, on }: { finding: Finding; on: boolean }) => api.leaveOut(uid, finding.submission, on),
    onSuccess: (_, { finding, on }) => {
      void answersChanged(uid)
      if (on) toast.done(`“${finding.who}” is left out of every report`, { action: { label: "Undo", onClick: () => leaveOut.mutate({ finding, on: false }) } })
    },
    onError: (e) => toast.problem(e),
  })

  const { data, error } = checked
  const count = data?.findings.length ?? 0
  return (
    <Page
      title="Check the answers"
      description="What looks like a mistake in this report. The app only points it out: you decide, and KoboToolbox is never changed."
      actions={
        report && (
          <>
            <Button icon={RefreshCw} pending={refresh.isPending} onClick={() => refresh.mutate()}>
              Get new submissions
            </Button>
            <Button variant="primary" icon={fileKind(report.word).icon} disabled={!data} onClick={() => run(report, count > 0 ? "checked" : undefined)}>
              {count > 0 ? "Create anyway" : `Create ${fileKind(report.word).name} file`}
            </Button>
          </>
        )
      }
    >
      {refresh.isPending && progress && <ProgressBar label={doing(progress)} value={share(progress)} />}
      {error && <ProblemNotice error={error} action={<Button onClick={() => void checked.refetch()}>Try again</Button>} />}
      {checked.isPending && <ProgressBar label="Looking through the answers…" value={null} />}
      {data && !error && count === 0 && (
        <Empty icon={CircleCheckBig} title="Nothing looks odd">
          {plural(data.submissions, "submission")} looked through.
          {data.accepted > 0 && ` ${plural(data.accepted, "thing")} you called fine before ${data.accepted === 1 ? "is" : "are"} not shown.`}
        </Empty>
      )}
      {data &&
        !error &&
        (Object.keys(kinds) as FindingKind[]).map((kind) => (
          <Group
            key={kind}
            kind={kind}
            findings={data.findings.filter((f) => f.kind === kind)}
            busy={accept.isPending}
            onShow={(f) => setShown({ id: f.submission, key: f.key || undefined, edit: f.correctable })}
            onFine={(marks) => accept.mutate({ marks, on: true })}
            onLeaveOut={(finding) => leaveOut.mutate({ finding, on: true })}
          />
        ))}
      {uid && <SubmissionDialog uid={uid} shown={shown} language={design?.language ?? 0} onClose={() => setShown(null)} />}
    </Page>
  )
}

const FIRST = 30

type GroupProps = { kind: FindingKind; findings: Finding[]; busy: boolean; onShow: (f: Finding) => void; onFine: (marks: string[]) => void; onLeaveOut: (f: Finding) => void }

function Group({ kind, findings, busy, onShow, onFine, onLeaveOut }: GroupProps) {
  const [all, setAll] = useState(false)
  if (findings.length === 0) return null
  const { title, icon: Icon } = kinds[kind]
  return (
    <Panel
      title={
        <span {...stylex.props(styles.title)}>
          <Icon size={15} aria-hidden />
          {title}
        </span>
      }
      about={findings.length.toLocaleString("en")}
      tools={
        findings.length > 1 && (
          <Button size="sm" variant="ghost" icon={Check} disabled={busy} onClick={() => onFine(findings.map((f) => f.mark))}>
            All of these are fine
          </Button>
        )
      }
    >
      <ul>
        {findings.slice(0, all ? undefined : FIRST).map((f) => (
          <li key={f.mark} {...stylex.props(styles.row)}>
            <div {...stylex.props(styles.texts)}>
              <span {...stylex.props(styles.who)}>{f.who}</span>
              <span {...stylex.props(styles.about)}>
                {f.label && (
                  <>
                    {f.label}
                    {f.answer && (
                      <>
                        : <b {...stylex.props(styles.answer)}>{f.answer}</b>
                      </>
                    )}
                    {" · "}
                  </>
                )}
                {f.why}
              </span>
            </div>
            <div {...stylex.props(styles.buttons)}>
              <Button size="sm" icon={f.correctable ? PencilLine : undefined} aria-label={f.correctable ? `Correct “${f.label}” of ${f.who}` : `Look at ${f.label || title} of ${f.who}`} onClick={() => onShow(f)}>
                {f.correctable ? "Correct" : "Look at it"}
              </Button>
              {kind === "duplicate" && (
                <Button size="sm" aria-label={`Leave out ${f.who}`} onClick={() => onLeaveOut(f)}>
                  Leave out
                </Button>
              )}
              <Button size="sm" variant="ghost" icon={Check} disabled={busy} aria-label={`It is fine: ${f.label || title} of ${f.who}`} onClick={() => onFine([f.mark])}>
                It is fine
              </Button>
            </div>
          </li>
        ))}
      </ul>
      {!all && findings.length > FIRST && (
        <div {...stylex.props(styles.more)}>
          <Button size="sm" onClick={() => setAll(true)}>
            Show all {findings.length.toLocaleString("en")}
          </Button>
        </div>
      )}
    </Panel>
  )
}

const styles = stylex.create({
  title: { display: "inline-flex", alignItems: "center", gap: space[2] },
  row: {
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    columnGap: space[4],
    rowGap: space[2],
    paddingBlock: space[2.5],
    paddingInline: space[4],
    borderTopWidth: { default: 1, ":first-child": 0 },
    borderTopStyle: "solid",
    borderTopColor: colors.border,
  },
  texts: { display: "flex", flexDirection: "column", flexGrow: 1, flexBasis: 320, minWidth: 0 },
  who: { fontSize: font.sm, fontWeight: 500, overflowWrap: "anywhere" },
  about: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  answer: { fontWeight: 600, color: colors.foreground },
  buttons: { display: "flex", alignItems: "center", gap: space[1.5] },
  more: { display: "flex", justifyContent: "center", padding: space[2.5], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
})
