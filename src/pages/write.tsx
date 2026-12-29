// Before a Word file is made: what only a person knows, such as what was found and decided.
import * as stylex from "@stylexjs/stylex"
import { keepPreviousData, useQuery } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { CircleCheckBig, Eraser, Eye, FileText, ListFilter } from "lucide-react"
import { useEffect, useMemo, useRef, useState } from "react"

import { useClaude } from "@/components/claude"
import { LinkButton } from "@/components/link-button"
import { doing, share, useRun } from "@/components/run"
import { Button } from "@/components/ui/button"
import { Field } from "@/components/ui/controls"
import { Empty, Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { Page, Panel } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { queries } from "@/lib/api"
import type { Ask } from "@/lib/bindings/Ask"
import type { Design } from "@/lib/bindings/Design"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Progress } from "@/lib/bindings/Progress"
import type { Report } from "@/lib/bindings/Report"
import type { WordDesign } from "@/lib/bindings/WordDesign"
import { fileOf, inTable, setWord, wordOf } from "@/lib/design"
import { plural } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

import { useCatalog } from "./design/frame"
import { useDesignHistory } from "./design/history"
import { FilterValue, filterName, needsValue } from "./design/rules"
import { DraftContext } from "./draft"
import { AskField, AskFields, isOpen } from "./write-fields"
import { Files } from "./write-files"

const route = getRouteApi("/reports/$id/write")

export function WritePage() {
  const { id } = route.useParams()
  const report = useQuery(queries.report(id))
  const form = useQuery({ ...queries.form(report.data?.info.formUid ?? ""), enabled: !!report.data })
  const error = report.error ?? form.error
  if (error || !report.data || !form.data) {
    return (
      <Page title={error ? "This report cannot be opened" : "Opening the report"}>
        {error ? (
          <ProblemNotice error={error} action={<Button onClick={() => void (report.error ? report.refetch() : form.refetch())}>Try again</Button>} />
        ) : (
          <ProgressBar label="Reading the form and the file…" value={null} />
        )}
      </Page>
    )
  }
  return <Loaded key={id} report={report.data} form={form.data} />
}

/** Every visit gets the new submissions once. */
let visits = 0

/** The value, once it stayed the same for a moment. */
function useSettled<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value)
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), ms)
    return () => clearTimeout(timer)
  }, [value, ms])
  return settled
}

type Change = (change: (word: WordDesign) => Partial<WordDesign>, tag?: string) => void

function Loaded({ report, form }: { report: Report; form: FormDetail }) {
  const { id } = report.info
  const history = useDesignHistory(id, report.design)
  const { design } = history
  const word = wordOf(design)
  const run = useRun()
  const catalog = useCatalog(form, design)
  const [visit] = useState(() => ++visits)
  const fresh = useRef(false)
  const [progress, setProgress] = useState<Progress>()

  // What is written changes nothing about what there is to write.
  const { filters, chosen, parts, blanks } = word
  // biome-ignore lint/correctness/useExhaustiveDependencies: only these change what is asked
  const asking = useMemo((): Design => setWord(design, { written: {}, without: [] }), [filters, chosen, parts, blanks])
  const settled = useSettled(asking, 250)
  const refresh = () => !fresh.current
  const asked = useQuery({ ...queries.asks(id, settled, visit, refresh, setProgress), placeholderData: keepPreviousData })
  if (asked.data && !asked.isPlaceholderData) fresh.current = true

  const change: Change = (next, tag) => history.change((d) => setWord(d, next(wordOf(d))), tag)
  const { data, error } = asked
  const files = data?.files ?? []
  const making = files.length > 0 ? files.filter((f) => !word.without.includes(f.path)).length : 1
  // Nobody has to write anything for a file that is not made.
  const asks = useMemo(() => (data?.asks ?? []).filter((a) => !fileOf(a.path) || !word.without.includes(fileOf(a.path))), [data, word.without])
  const groups = useMemo(() => grouped(asks.filter((a) => !inTable(a))), [asks])
  const open = asks.filter((a) => isOpen(a, word)).length
  const asksText = asks.some((a) => a.photos.length === 0)
  const settable = filters.map((f, i) => [f, i] as const).filter(([f]) => needsValue(f.op))

  const empty = () => {
    const { written, without } = word
    change(() => ({ written: {}, without: [] }))
    toast.done("All fields are empty", { action: { label: "Undo", onClick: () => change(() => ({ written, without })) } })
  }
  // What a draft is about: the report as it is here, saved or not.
  const forDraft = useClaude() ? async () => ({ design, person: null }) : null
  const create = async () => {
    await history.flush()
    // The answers were downloaded for this page.
    run(report.info, "saved")
  }

  return (
    <Page
      title={report.info.name}
      description="Write what only you know. Everything else comes from the submissions."
      actions={
        <>
          <LinkButton to="/reports/$id/design" params={{ id }} search={{ view: "result" }} icon={Eye}>
            See the result
          </LinkButton>
          {/* What is written for each submission belongs to it, also in its other documents. */}
          {asksText && files.length === 0 && Object.keys(word.written).length > 0 && (
            <Button icon={Eraser} onClick={empty}>
              Empty all fields
            </Button>
          )}
        </>
      }
    >
      <Panel
        title="Submissions"
        about={data && `${data.used.toLocaleString("en")} of ${plural(data.total, "submission")}`}
        tools={
          <LinkButton size="sm" variant="ghost" icon={ListFilter} to="/reports/$id/design" params={{ id }} search={{ tab: "submissions" }}>
            Conditions
          </LinkButton>
        }
      >
        <AskFields>
          {settable.map(([f, i]) => (
            <Field key={`${i}-${f.key}`} label={filterName(f, catalog)}>
              <FilterValue
                filter={f}
                catalog={catalog}
                language={design.language}
                onChange={(value, typing) => change((w) => ({ filters: w.filters.map((x, n) => (n === i ? { ...x, value } : x)) }), typing ? `filter-${i}` : undefined)}
              />
            </Field>
          ))}
          {settable.length === 0 && <p {...stylex.props(styles.quiet)}>{filters.length > 0 ? "Those that match the conditions of the report." : "All submissions are used."}</p>}
        </AskFields>
        {data?.used === 0 && (
          <div {...stylex.props(styles.inside)}>
            <Notice tone="warn">{data.total === 0 ? "This form has no submissions yet." : "No submission matches. Change the dates or choices above."}</Notice>
          </div>
        )}
      </Panel>

      {data?.offline && <Notice tone="warn">There is no internet connection. The answers are the ones downloaded last time.</Notice>}
      {asked.isPending && <ProgressBar label={doing(progress)} value={share(progress)} />}
      {error && <ProblemNotice error={error} action={<Button onClick={() => void asked.refetch()}>Try again</Button>} />}
      {data && files.length > 0 && <Files files={files} asks={data.asks} word={word} change={change} />}
      {data && asks.length === 0 && making > 0 && (
        <Empty small icon={CircleCheckBig} title="There is nothing to write">
          The app fills in everything else by itself.
        </Empty>
      )}

      <DraftContext value={forDraft}>
        {groups.map((g) => (
          <Panel key={`${g.file}-${g.heading}`} title={g.heading || (files.length > 1 && !g.file ? "The same in every file" : "The whole file")} about={g.name}>
            {g.abouts.map(({ about, asks }) => (
              <div key={about} {...stylex.props(styles.about)}>
                {about && !g.heading.includes(about) && <h3 {...stylex.props(styles.aboutTitle)}>{about}</h3>}
                <AskFields>
                  {asks.map((a) => (
                    <AskField key={a.path} ask={a} report={id} word={word} change={change} />
                  ))}
                </AskFields>
              </div>
            ))}
          </Panel>
        ))}
      </DraftContext>

      {data && (
        <div {...stylex.props(styles.end)}>
          <p {...stylex.props(styles.quiet)}>{open > 0 ? `${plural(open, "field")} ${open === 1 ? "is" : "are"} empty. They stay marked in the file, so you can also finish it in Word.` : "Everything is written. It is kept for the next time."}</p>
          <Button variant="primary" size="lg" icon={FileText} disabled={data.used === 0 || making === 0} onClick={() => void create()}>
            {files.length > 1 ? `Create ${plural(making, "Word file")}` : "Create Word file"}
          </Button>
        </div>
      )}
    </Page>
  )
}

type Group = { file: string; name: string; heading: string; asks: Ask[]; abouts: { about: string; asks: Ask[] }[] }

/** In the order of the file, under its headings. */
function grouped(asks: readonly Ask[]): Group[] {
  const groups: Group[] = []
  for (const a of asks) {
    // Two people can have the same name.
    const file = fileOf(a.path)
    let group = groups.find((g) => g.file === file && g.heading === a.heading)
    if (!group) groups.push((group = { file, name: a.file, heading: a.heading, asks: [], abouts: [] }))
    group.asks.push(a)
    const about = group.abouts.find((x) => x.about === a.about)
    if (about) about.asks.push(a)
    else group.abouts.push({ about: a.about, asks: [a] })
  }
  return groups
}

const styles = stylex.create({
  inside: { paddingInline: space[4], paddingBottom: space[4] },
  quiet: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  about: { borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  aboutTitle: { paddingInline: space[4], paddingTop: space[4], fontSize: font.sm, fontWeight: 600 },
  end: {
    position: "sticky",
    bottom: 0,
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    justifyContent: "space-between",
    gap: space[3],
    marginTop: "auto",
    marginInline: -32,
    marginBottom: -40,
    paddingInline: space[8],
    paddingBlock: space[3.5],
    borderTopWidth: 1,
    borderTopStyle: "solid",
    borderTopColor: colors.border,
    backgroundColor: colors.background,
  },
})
