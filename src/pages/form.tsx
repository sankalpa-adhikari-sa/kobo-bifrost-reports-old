import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { getRouteApi, useNavigate } from "@tanstack/react-router"
import {
  type SortingState,
  columnResizingFeature,
  columnSizingFeature,
  columnVisibilityFeature,
  createSortedRowModel,
  rowSortingFeature,
  sortFn_alphanumeric,
  tableFeatures,
  useTable,
} from "@tanstack/react-table"
import { useVirtualizer } from "@tanstack/react-virtual"
import { ArrowDown, ArrowUp, Columns3, FileText, Files, Inbox, Languages, Plus, RefreshCw, SearchX } from "lucide-react"
import { useEffect, useMemo, useRef, useState } from "react"

import { useListState } from "@/components/data-table"
import { useDisplayPrefs } from "@/components/display-options"
import { count, Documents, progressOf, stages } from "@/components/documents"
import { FilterChips, FilterMenu, SearchMenu } from "@/components/filter-menu"
import { KindIcon, kindIcons } from "@/components/kind-icon"
import { LinkButton } from "@/components/link-button"
import { doing, share } from "@/components/run"
import { type Shown, SubmissionDialog } from "@/components/submission-dialog"
import { Button } from "@/components/ui/button"
import { SearchInput } from "@/components/ui/controls"
import { Empty, Pill, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { Menu, TickItem } from "@/components/ui/menu"
import { PageHeader, panelStyles } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { answerFilters } from "@/lib/answers"
import { answersChanged, api, queries } from "@/lib/api"
import type { Answers } from "@/lib/bindings/Answers"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { People } from "@/lib/bindings/People"
import type { PersonRow } from "@/lib/bindings/PersonRow"
import type { Progress } from "@/lib/bindings/Progress"
import { type FilterField, isFiltered, matchesFilters, optionsIn } from "@/lib/filters"
import { moment, plural } from "@/lib/format"
import { labelIn } from "@/lib/questions"
import { colors, font, space } from "@/styles/tokens.stylex"

const route = getRouteApi("/forms/$uid")

export function FormPage() {
  const { uid } = route.useParams()
  const client = useQueryClient()
  const form = useQuery(queries.form(uid))
  const [chosen, setLanguage] = useState<number | null>(null)
  const [progress, setProgress] = useState<Progress>()

  const languages = form.data?.schema.languages ?? []
  // Some forms list an empty default language first.
  const labelled = languages.findIndex((_, l) => form.data?.schema.fields.some((f) => !f.name.startsWith("_") && f.labels[l]))
  const language = chosen ?? Math.max(0, labelled)
  const answers = useQuery({ ...queries.answers(uid, language), enabled: !!form.data })

  // Reports that make a file for each submission: its documents.
  const reports = useQuery(queries.reports)
  const hasDocuments = !!reports.data?.some((r) => r.formUid === uid && r.perPerson && r.ready)
  const documents = useQuery({ ...queries.people(uid), enabled: hasDocuments && !!answers.data })

  const refresh = useMutation({
    mutationFn: () => api.refreshForm(uid, setProgress),
    onSuccess: () => answersChanged(uid),
    onError: (e) => toast.problem(e),
    onSettled: () => setProgress(undefined),
  })

  const error = form.error ?? answers.error
  return (
    <div {...stylex.props(styles.page)}>
      <div {...stylex.props(styles.top)}>
        <PageHeader
          title={form.data?.info.name ?? "…"}
          state={form.data && !form.data.info.active && <Pill>Archived</Pill>}
          description={form.data && `${plural(form.data.info.submissions, "submission")} · downloaded ${moment(form.data.info.syncedAt)}`}
          actions={
            <>
              <Button icon={RefreshCw} pending={refresh.isPending} onClick={() => refresh.mutate()}>
                Get new submissions
              </Button>
              <LinkButton to="/new" search={{ form: uid }} variant="primary" icon={Plus}>
                New report
              </LinkButton>
            </>
          }
        />
        {refresh.isPending && progress && <ProgressBar label={doing(progress)} value={share(progress)} />}
        {error && <ProblemNotice error={error} action={<Button onClick={() => client.resetQueries({ queryKey: ["form", uid] })}>Try again</Button>} />}
        {hasDocuments && documents.error && <ProblemNotice error={documents.error} action={<Button onClick={() => void documents.refetch()}>Try again</Button>} />}
        {(form.isPending || answers.isPending) && !error && <ProgressBar label="Downloading the submissions…" value={null} />}
      </div>
      {form.data && answers.data && (
        <div {...stylex.props(panelStyles.panel, styles.panel)}>
          {answers.data.rows.length === 0 ? (
            <Empty icon={Inbox} title="No submissions yet">
              Answers show here after the form is filled in for the first time.
            </Empty>
          ) : (
            <AnswersTable
              detail={form.data}
              answers={answers.data}
              hasDocuments={hasDocuments}
              made={documents.data}
              language={language}
              onLanguage={setLanguage}
            />
          )}
        </div>
      )}
    </div>
  )
}

const features = tableFeatures({
  columnSizingFeature,
  columnResizingFeature,
  columnVisibilityFeature,
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
  sortFns: { alphanumeric: sortFn_alphanumeric },
})

const ROW = 34
const NUMBER = 56
/** The column that no question has. */
const DOCUMENTS = "documents:"

// So that the list is as it was left after looking at one of its submissions.
const left = new Map<string, { sorting: SortingState; top: number }>()

/** For the order of one that is left out: it has no documents. */
const NO_ROW: PersonRow = { id: 0, who: "", about: "", submitted: "", documents: [], lastFileAt: null }

/** What the submissions can be filtered by besides their answers. */
function documentFilters(rows: readonly string[][], { documents }: People, of: (row: string[]) => PersonRow | undefined): FilterField<string[]>[] {
  const field = (key: string, label: string, icon: FilterField<string[]>["icon"], value: (p: PersonRow) => string): FilterField<string[]> => {
    const read = (row: string[]) => {
      const one = of(row)
      return one ? value(one) : "Left out of every report"
    }
    return { key: DOCUMENTS + key, label, icon, value: read, options: optionsIn(rows, read) }
  }
  return [field("", "Documents", Files, progressOf), ...(documents.length > 1 ? documents.map((d, i) => field(String(d.report), d.name, FileText, (p) => stages[p.documents[i] ?? "toMake"])) : [])]
}

type TableProps = { detail: FormDetail; answers: Answers; hasDocuments: boolean; /** Not there while it is read. */ made: People | undefined; language: number; onLanguage: (language: number) => void }

function AnswersTable({ detail, answers, hasDocuments, made, language, onLanguage }: TableProps) {
  const { uid } = detail.info
  const { languages } = detail.schema
  const navigate = useNavigate()
  const scroller = useRef<HTMLDivElement>(null)
  const [shown, setShown] = useState<Shown | null>(null)
  const [state, change] = useListState(`answers-${uid}`)
  const [{ hidden }, setPrefs] = useDisplayPrefs(`answers.${uid}`, { group: "", sort: "", hidden: [] })
  const typed = state.typed.trim().toLocaleLowerCase()
  const madeOf = useMemo(() => {
    const byId = new Map(made?.people.map((p) => [p.id, p]))
    const byRow = new Map(answers.rows.map((row, i) => [row, byId.get(answers.ids[i] ?? 0)]))
    return (row: string[]) => byRow.get(row)
  }, [made, answers])
  const columns = useMemo(() => {
    const fields = new Map(detail.schema.fields.map((f) => [f.key, f]))
    const first = { id: DOCUMENTS, accessorFn: (row: string[]) => String(count(madeOf(row) ?? NO_ROW, "made")), header: "Documents", size: 170, minSize: 70, sortFn: "alphanumeric" as const }
    const questions = answers.columns.map((key, i) => {
      const field = fields.get(key)
      return {
        id: key,
        accessorFn: (row: string[]) => row[i] ?? "",
        header: field ? labelIn(field.labels, language, field.name) : key,
        size: 180,
        minSize: 70,
        sortFn: "alphanumeric" as const,
      }
    })
    return hasDocuments ? [first, ...questions] : questions
  }, [detail, answers.columns, language, hasDocuments, madeOf])
  const filters = useMemo(
    () => [
      ...(hasDocuments && made ? documentFilters(answers.rows, made, madeOf) : []),
      ...answerFilters(detail.schema.fields, answers, language).map(({ field, ...f }): FilterField<string[]> => ({ ...f, icon: kindIcons[field?.kind ?? "text"] })),
    ],
    [detail, answers, language, hasDocuments, made, madeOf],
  )
  const data = useMemo(
    () => answers.rows.filter((row) => matchesFilters(row, filters, state.filters) && (!typed || row.some((a) => a.toLocaleLowerCase().includes(typed)))),
    [answers.rows, filters, state.filters, typed],
  )
  const marks = useMemo(() => {
    const corrected = new Map<string[], Set<number>>()
    for (const [r, c] of answers.corrected) {
      const row = answers.rows[r]
      if (row) corrected.set(row, (corrected.get(row) ?? new Set()).add(c))
    }
    return { corrected, ids: new Map(answers.rows.map((row, i) => [row, answers.ids[i]])), leftOut: new Set(answers.leftOut.map((r) => answers.rows[r])) }
  }, [answers])
  const about = useMemo(() => {
    const fields = new Map(detail.schema.fields.map((f) => [f.key, f]))
    return new Map(answers.columns.map((key, at) => [key, { at, kind: fields.get(key)?.kind }]))
  }, [detail, answers.columns])
  const columnVisibility = useMemo(() => Object.fromEntries(hidden.map((h) => [h, false])), [hidden])

  const table = useTable({ features, columns, data, columnResizeMode: "onChange", initialState: { sorting: left.get(uid)?.sorting ?? [] }, state: { columnVisibility } })

  const rows = table.getRowModel().rows
  const headers = table.getHeaderGroups()[0]?.headers ?? []
  const down = useVirtualizer({ count: rows.length, getScrollElement: () => scroller.current, estimateSize: () => ROW, overscan: 12 })
  const across = useVirtualizer({
    horizontal: true,
    count: headers.length,
    getScrollElement: () => scroller.current,
    estimateSize: (i) => headers[i]?.getSize() ?? 180,
    overscan: 3,
  })
  const sizing = table.state.columnSizing
  // Widths are Table's; Virtual only has to hear that they changed.
  useMemo(() => across.measure(), [across, columns, sizing, columnVisibility])

  const { sorting } = table.state
  // Another order or choice starts at the top. Files made in the meantime are no reason to jump there.
  const order = [answers.rows, state.filters, typed, sorting]
  const seen = useRef(order)
  useEffect(() => {
    const same = order.every((o, i) => o === seen.current[i])
    seen.current = order
    const top = same ? (left.get(uid)?.top ?? 0) : 0
    left.set(uid, { sorting, top })
    scroller.current?.scrollTo({ top })
    // biome-ignore lint/correctness/useExhaustiveDependencies: these are all of them
  }, order)

  const width = NUMBER + across.getTotalSize()
  const filtered = isFiltered(state.filters)
  return (
    <>
      <div {...stylex.props(panelStyles.bar)}>
        <h2 {...stylex.props(panelStyles.title)}>Answers</h2>
        <span aria-live="polite">{data.length < answers.rows.length ? `${data.length.toLocaleString("en")} of ${answers.rows.length.toLocaleString("en")}` : answers.rows.length.toLocaleString("en")}</span>
        <div {...stylex.props(panelStyles.tools)}>
          <SearchInput label="Search answers" value={state.typed} onChange={(typed) => change({ typed })} />
          {filters.length > 0 && <FilterMenu fields={filters} value={state.filters} onChange={(filters) => change({ filters })} />}
          <SearchMenu label="Find a question" none="No question with that name." trigger={<IconButton icon={Columns3} label="Columns" active={hidden.length > 0} />}>
            {columns.map((c) => (
              <TickItem key={c.id} label={c.header} checked={!hidden.includes(c.id)} onChange={(on) => setPrefs({ hidden: on ? hidden.filter((h) => h !== c.id) : [...hidden, c.id] })} />
            ))}
          </SearchMenu>
          {languages.length > 1 && (
            <Menu
              trigger={<IconButton icon={Languages} label="Language of the questions" />}
              items={languages.map((l, i) => ({
                label: l || "Default language",
                on: i === language,
                onClick: () => {
                  onLanguage(i)
                  // They name answers in the language before.
                  if (i !== language) change({ filters: {} })
                },
              }))}
            />
          )}
        </div>
      </div>
      {filtered && (
        <div {...stylex.props(styles.chips)}>
          <FilterChips fields={filters} value={state.filters} onChange={(filters) => change({ filters })} />
        </div>
      )}
      <div ref={scroller} onScroll={(e) => left.set(uid, { sorting, top: e.currentTarget.scrollTop })} tabIndex={0} role="grid" aria-label="Answers" aria-rowcount={rows.length + 1} {...stylex.props(styles.table)}>
        <div role="row" {...stylex.props(styles.head)} style={{ width }}>
          <div {...stylex.props(styles.corner)} />
          {across.getVirtualItems().map((v) => {
            const header = headers[v.index]
            if (!header) return null
            const sorted = header.column.getIsSorted()
            const kind = about.get(header.id)?.kind
            return (
              <div key={header.id} role="columnheader" aria-sort={sorted === "asc" ? "ascending" : sorted ? "descending" : "none"} {...stylex.props(styles.th)} style={{ left: NUMBER + v.start, width: v.size }}>
                <button type="button" onClick={header.column.getToggleSortingHandler()} title={String(header.column.columnDef.header)} {...stylex.props(styles.sort)}>
                  {kind && <KindIcon kind={kind} size={13} />}
                  {header.id === DOCUMENTS && <Files size={13} aria-hidden />}
                  <span {...stylex.props(styles.cut)}>{String(header.column.columnDef.header)}</span>
                  {sorted === "asc" && <ArrowUp size={13} aria-hidden />}
                  {sorted === "desc" && <ArrowDown size={13} aria-hidden />}
                </button>
                <div onMouseDown={header.getResizeHandler()} onTouchStart={header.getResizeHandler()} onDoubleClick={() => header.column.resetSize()} {...stylex.props(styles.grip)} />
              </div>
            )
          })}
        </div>
        <div style={{ height: down.getTotalSize(), width, position: "relative" }}>
          {down.getVirtualItems().map((r) => {
            const row = rows[r.index]
            if (!row) return null
            const id = marks.ids.get(row.original)
            const corrected = marks.corrected.get(row.original)
            const leftOut = marks.leftOut.has(row.original)
            const show = (key?: string) => id !== undefined && setShown({ id, key })
            // One without documents has only its answers to look at.
            const open = () => (hasDocuments && !leftOut && id !== undefined ? void navigate({ to: "/forms/$uid/$id", params: { uid, id } }) : show())
            const documents = madeOf(row.original)
            return (
              <div key={row.id} role="row" aria-rowindex={r.index + 2} {...stylex.props(styles.tr, leftOut && styles.leftOut)} title={leftOut ? "Left out of every report" : undefined} style={{ transform: `translateY(${r.start}px)`, width }}>
                <button type="button" aria-label={`Open submission ${r.index + 1}`} title={hasDocuments && !leftOut ? "Open this submission and its documents" : "Read or correct this submission"} onClick={open} {...stylex.props(styles.number)}>
                  {r.index + 1}
                </button>
                {across.getVirtualItems().map((v) => {
                  const key = headers[v.index]?.id ?? ""
                  if (key === DOCUMENTS) {
                    return (
                      <div key={v.key} role="gridcell" onClick={open} {...stylex.props(styles.td)} style={{ left: NUMBER + v.start, width: v.size }}>
                        {made && documents && <Documents of={documents} documents={made.documents} />}
                      </div>
                    )
                  }
                  const at = about.get(key)?.at ?? 0
                  const changed = corrected?.has(at)
                  return (
                    <div
                      key={v.key}
                      role="gridcell"
                      data-selectable
                      title={changed ? "Corrected here" : undefined}
                      // Not when the click was the end of marking a text to copy it.
                      onClick={() => getSelection()?.isCollapsed !== false && show(key.startsWith("_") ? undefined : key)}
                      {...stylex.props(styles.td, changed && styles.corrected)}
                      style={{ left: NUMBER + v.start, width: v.size }}
                    >
                      {row.original[at]}
                    </div>
                  )
                })}
              </div>
            )
          })}
        </div>
        {rows.length === 0 && (
          <div {...stylex.props(styles.none)}>
            <Empty small icon={SearchX} title="No submission matches" action={<Button onClick={() => change({ typed: "", filters: {} })}>{typed && filtered ? "Clear the search and filters" : typed ? "Clear the search" : "Clear filters"}</Button>} />
          </div>
        )}
      </div>
      <SubmissionDialog uid={uid} shown={shown} language={language} documents={hasDocuments} onClose={() => setShown(null)} />
    </>
  )
}

const styles = stylex.create({
  page: { display: "flex", flexDirection: "column", gap: space[5], height: "100%", paddingInline: space[8], paddingTop: space[6], paddingBottom: space[6] },
  top: { display: "flex", flexDirection: "column", flexShrink: 0, gap: space[4] },
  panel: { flexShrink: 1, flexGrow: 1, minHeight: 0 },
  chips: { flexShrink: 0, paddingBlock: space[2], paddingInline: space[4], borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  table: { flexGrow: 1, minHeight: 0, overflow: "auto", outline: "none", fontSize: font.ui },
  head: { position: "sticky", top: 0, zIndex: 2, height: ROW, minWidth: "100%", backgroundColor: colors.card, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  corner: { position: "sticky", left: 0, zIndex: 3, width: NUMBER, height: "100%", backgroundColor: colors.card },
  th: { position: "absolute", top: 0, height: "100%", display: "flex" },
  sort: {
    display: "flex",
    alignItems: "center",
    gap: space[1],
    width: "100%",
    paddingInline: space[2],
    fontWeight: 500,
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    outline: "none",
    cursor: "pointer",
    textDecoration: { default: "none", ":focus-visible": "underline" },
  },
  cut: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  grip: { position: "absolute", top: 6, bottom: 6, right: 0, width: 7, cursor: "col-resize", borderRightWidth: 1, borderRightStyle: "solid", borderRightColor: { default: colors.border, ":hover": colors.primary } },
  tr: { position: "absolute", top: 0, left: 0, height: ROW, minWidth: "100%", borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border, backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.muted} 50%, transparent)` } },
  leftOut: { opacity: 0.45, textDecorationLine: "line-through" },
  corrected: { fontWeight: 600, color: colors.primary },
  number: { position: "sticky", left: 0, zIndex: 1, display: "flex", alignItems: "center", justifyContent: "flex-end", width: NUMBER, height: "100%", paddingInlineEnd: space[3], cursor: "pointer", outline: "none", textDecorationLine: { default: "none", ":focus-visible": "underline" }, color: { default: colors.mutedForeground, ":hover": colors.foreground, ":focus-visible": colors.foreground }, backgroundColor: colors.card, fontSize: font.xs, fontVariantNumeric: "tabular-nums" },
  td: { position: "absolute", top: 0, cursor: "pointer", height: "100%", paddingInline: space[2], lineHeight: `${ROW}px`, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  none: { position: "sticky", left: 0, width: "100%" },
})
