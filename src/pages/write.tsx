// Before a Word file is made: what only a person knows, such as what was found and decided.
import * as stylex from "@stylexjs/stylex"
import { keepPreviousData, useQuery } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { Check, CircleCheckBig, Eraser, Eye, EyeOff, FileText, ImageOff, ListFilter, Plus, Trash2 } from "lucide-react"
import { type ClipboardEvent, useEffect, useMemo, useRef, useState } from "react"

import { LinkButton } from "@/components/link-button"
import { doing, share, useRun } from "@/components/run"
import { Button } from "@/components/ui/button"
import { Field, Input, Select, TextArea } from "@/components/ui/controls"
import { Empty, Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { Page, Panel } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { queries } from "@/lib/api"
import type { Ask } from "@/lib/bindings/Ask"
import type { AskPhoto } from "@/lib/bindings/AskPhoto"
import type { Design } from "@/lib/bindings/Design"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Progress } from "@/lib/bindings/Progress"
import type { Report } from "@/lib/bindings/Report"
import type { WordDesign } from "@/lib/bindings/WordDesign"
import { fileOf, inTable, pasteRows, setWord, wordOf, writeRows, writtenRows } from "@/lib/design"
import { plural } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useCatalog } from "./design/frame"
import { useDesignHistory } from "./design/history"
import { FilterValue, filterName, needsValue } from "./design/rules"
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
    // Which files are made stays.
    change((w) => ({ written: {}, without: w.without.filter((p) => files.some((f) => f.path === p)) }))
    toast.done("All fields are empty", { action: { label: "Undo", onClick: () => change(() => ({ written, without })) } })
  }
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
          {asksText && Object.keys(word.written).length > 0 && (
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
        <div {...stylex.props(styles.fields)}>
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
        </div>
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

      {groups.map((g) => (
        <Panel key={`${g.file}-${g.heading}`} title={g.heading || (files.length > 1 && !g.file ? "The same in every file" : "The whole file")} about={g.name}>
          {g.abouts.map(({ about, asks }) => (
            <div key={about} {...stylex.props(styles.about)}>
              {about && !g.heading.includes(about) && <h3 {...stylex.props(styles.aboutTitle)}>{about}</h3>}
              <div {...stylex.props(styles.fields, styles.inAbout)}>
                {asks.map((a) =>
                  a.rows.length > 0 ? (
                    <Rows key={a.path} ask={a} word={word} change={change} />
                  ) : a.photos.length > 0 ? (
                    <Photos key={a.path} ask={a} report={id} chosen={word.chosen[a.path]} change={change} />
                  ) : (
                    <OneField key={a.path} ask={a} word={word} change={change} />
                  ),
                )}
              </div>
            </div>
          ))}
        </Panel>
      ))}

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

function isOpen(ask: Ask, word: WordDesign): boolean {
  if (ask.photos.length > 0) return false
  if (ask.rows.length > 0) return writtenRows(word.written, ask.path, ask.rows.map((r) => r.name)).length === 0
  return !word.written[ask.path]?.trim() && !word.without.includes(ask.path)
}

const NEARBY = 48

/** The words around a blank, so people know which one it is. */
function sentence({ name, before, after }: Ask): string {
  // Other blanks of the sentence would only confuse.
  const plain = (text: string) => text.replace(/\[[^\]]*\]/g, "…").replace(/\s+/g, " ")
  const [b, a] = [plain(before).trimStart(), plain(after).trimEnd()]
  // The letter of a list, or the label once more, says nothing new.
  const words = `${b}${a}`.replace(/[^\p{L}\p{M}]/gu, "")
  if (words.length < 3 || name.replace(/[^\p{L}\p{M}]/gu, "").includes(words)) return ""
  // Whole words: a piece of one cannot be read.
  const start = b.length > NEARBY ? `… ${b.slice(-NEARBY).replace(/^\S*\s+/, "")}` : b
  const end = a.length > NEARBY ? `${a.slice(0, NEARBY).replace(/\s+\S*$/, "")} …` : a
  return `${start}＿＿＿${end}`
}

function OneField({ ask, word, change }: { ask: Ask; word: WordDesign; change: Change }) {
  const value = word.written[ask.path] ?? ""
  const out = word.without.includes(ask.path)
  const set = (text: string) => change((w) => ({ written: { ...w.written, [ask.path]: text } }), `write-${ask.path}`)
  const long = ask.long || value.includes("\n") || value.length > 70
  return (
    <div {...stylex.props(styles.one, long && styles.wide)}>
      <Field
        label={<span {...stylex.props(styles.label, ask.line && styles.beside, out && styles.out)}>{ask.name}</span>}
        help={out ? "This line is not in the file." : sentence(ask)}
      >
        {!out &&
          (ask.choices.length > 0 ? (
            <Select value={value} onChange={set} options={[{ value: "", label: "Choose…" }, ...ask.choices.map((c) => ({ value: c, label: c }))]} />
          ) : long ? (
            <TextArea value={value} onValueChange={set} />
          ) : (
            <Input value={value} onValueChange={set} />
          ))}
      </Field>
      {ask.line && (
        <Button
          size="sm"
          variant="ghost"
          icon={out ? Eye : EyeOff}
          aria-label={`${out ? "Put this line back" : "Leave this line out"}: ${ask.name}`}
          onClick={() => change((w) => ({ without: out ? w.without.filter((p) => p !== ask.path) : [...w.without, ask.path] }))}
          style={styles.leave}
        >
          {out ? "Put this line back" : "Leave this line out"}
        </Button>
      )}
    </div>
  )
}

/** A table whose rows people write. Cells copied from Excel or Word can be pasted into it. */
function Rows({ ask, word, change }: { ask: Ask; word: WordDesign; change: Change }) {
  const names = ask.rows.map((r) => r.name)
  const rows = writtenRows(word.written, ask.path, names)
  const [shown, setShown] = useState(() => Math.max(1, rows.length))
  const count = Math.max(shown, rows.length)
  const all = Array.from({ length: count }, (_, n) => rows[n] ?? names.map(() => ""))
  const write = (next: string[][], tag?: string) => change((w) => ({ written: writeRows(w.written, ask.path, names, next) }), tag)
  const paste = (e: ClipboardEvent, row: number, column: number) => {
    const text = e.clipboardData.getData("text/plain")
    if (!/[\t\n]./.test(text)) return
    e.preventDefault()
    write(pasteRows(all, text, row, column, names.length))
  }
  return (
    <div {...stylex.props(styles.wide)}>
      <div {...stylex.props(styles.scroll)}>
        <table {...stylex.props(styles.table)}>
          <thead>
            <tr>
              <th {...stylex.props(styles.number)} />
              {ask.rows.map((r) => (
                <th key={r.name} {...stylex.props(styles.head)}>
                  {r.label}
                </th>
              ))}
              <th {...stylex.props(styles.last)} />
            </tr>
          </thead>
          <tbody>
            {all.map((row, n) => (
              // Rows have no identity of their own.
              <tr key={n}>
                <td {...stylex.props(styles.number)}>{n + 1}</td>
                {ask.rows.map((r, c) => {
                  const set = (text: string) =>
                    write(
                      all.map((x, i) => (i === n ? x.map((t, k) => (k === c ? text : t)) : x)),
                      `row-${ask.path}-${n}-${c}`,
                    )
                  const label = `${r.label}, row ${n + 1}`
                  return (
                    <td key={r.name} {...stylex.props(styles.cell)}>
                      {r.choices.length > 0 ? (
                        <Select aria-label={label} value={row[c] ?? ""} onChange={set} options={[{ value: "", label: "Choose…" }, ...r.choices.map((x) => ({ value: x, label: x }))]} />
                      ) : (
                        <Input aria-label={label} value={row[c] ?? ""} onValueChange={set} onPaste={(e) => paste(e, n, c)} />
                      )}
                    </td>
                  )
                })}
                <td {...stylex.props(styles.last)}>
                  <IconButton
                    variant="ghost"
                    icon={Trash2}
                    label={`Remove row ${n + 1}`}
                    disabled={count === 1 && !row.some(Boolean)}
                    onClick={() => {
                      write(all.filter((_, i) => i !== n))
                      setShown(Math.max(1, count - 1))
                    }}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div {...stylex.props(styles.under)}>
        <Button size="sm" icon={Plus} onClick={() => setShown(count + 1)}>
          Add a row
        </Button>
        <span {...stylex.props(styles.quiet)}>You can also paste rows from Excel.</span>
      </div>
    </div>
  )
}

function Photos({ ask, report, chosen, change }: { ask: Ask; report: number; chosen: string[] | undefined; change: Change }) {
  const now = ask.photos.filter((p) => p.chosen).map((p) => p.tag)
  const mine = chosen && (chosen.length === 0 || ask.photos.some((p) => chosen.includes(p.tag))) ? chosen : now
  const count = ask.photos.filter((p) => mine.includes(p.tag)).length
  const toggle = (tag: string) =>
    // In the order of the file, whatever the order of the clicks.
    change((w) => ({ chosen: { ...w.chosen, [ask.path]: ask.photos.map((p) => p.tag).filter((t) => (t === tag ? !mine.includes(t) : mine.includes(t))) } }))
  return (
    <div {...stylex.props(styles.wide)}>
      <p {...stylex.props(styles.quiet)}>
        Click the photos that go into the file. {count} of {ask.photos.length} chosen.
      </p>
      <div {...stylex.props(styles.photos)}>
        {ask.photos.map((p) => (
          <Photo key={p.tag} photo={p} report={report} on={mine.includes(p.tag)} onClick={() => toggle(p.tag)} />
        ))}
      </div>
    </div>
  )
}

function Photo({ photo, report, on, onClick }: { photo: AskPhoto; report: number; on: boolean; onClick: () => void }) {
  const ref = useRef<HTMLButtonElement>(null)
  // Photos are downloaded one by one, only the ones someone gets to see.
  const [seen, setSeen] = useState(false)
  useEffect(() => {
    if (!ref.current) return
    const watch = new IntersectionObserver((all) => all.some((e) => e.isIntersecting) && setSeen(true), { rootMargin: "200px" })
    watch.observe(ref.current)
    return () => watch.disconnect()
  }, [])
  const picture = useQuery({ ...queries.photo(report, photo.photo), enabled: seen })
  return (
    <button ref={ref} type="button" role="checkbox" aria-checked={on} aria-label={photo.title} onClick={onClick} {...stylex.props(styles.photo, on && styles.photoOn)}>
      <span {...stylex.props(styles.frame)}>
        {picture.data ? <img src={picture.data} alt="" {...stylex.props(styles.image)} /> : (picture.error || picture.data === null) && <ImageOff size={20} aria-label="Could not be downloaded" />}
      </span>
      <span {...stylex.props(styles.caption)}>{photo.title}</span>
      {on && (
        <span {...stylex.props(styles.tick)}>
          <Check size={14} strokeWidth={3} aria-hidden />
        </span>
      )}
    </button>
  )
}

const ring = `0 0 0 2px color-mix(in oklch, ${colors.ring} 45%, transparent)`

const styles = stylex.create({
  fields: { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))", alignItems: "start", columnGap: space[4], rowGap: space[4], padding: space[4] },
  inAbout: { paddingTop: space[3] },
  inside: { paddingInline: space[4], paddingBottom: space[4] },
  wide: { gridColumn: "1 / -1", minWidth: 0 },
  quiet: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  about: { borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  aboutTitle: { paddingInline: space[4], paddingTop: space[4], fontSize: font.sm, fontWeight: 600 },
  one: { position: "relative", minWidth: 0 },
  label: { display: "block", minHeight: 20 },
  // Room for the button.
  beside: { paddingInlineEnd: 158 },
  leave: { position: "absolute", insetInlineEnd: 0, top: -4, fontWeight: 400, color: colors.mutedForeground },
  out: { textDecorationLine: "line-through", color: colors.mutedForeground },
  scroll: { overflowX: "auto" },
  table: { width: "100%", borderCollapse: "collapse" },
  head: { paddingInline: space[1], paddingBottom: space[1.5], fontSize: font.ui, fontWeight: 500, textAlign: "start" },
  number: { width: 28, fontSize: font.xs, color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
  cell: { minWidth: 120, padding: space[1] },
  last: { width: 36, textAlign: "end" },
  under: { display: "flex", alignItems: "center", gap: space[3], marginTop: space[2], paddingInlineStart: 32 },
  photos: { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(150px, 1fr))", gap: space[3], maxHeight: 460, marginTop: space[3], overflowY: "auto", padding: 3 },
  photo: {
    position: "relative",
    display: "flex",
    flexDirection: "column",
    overflow: "hidden",
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, ":hover": colors.mutedForeground },
    borderRadius: radius.lg,
    cursor: "pointer",
    outline: "none",
    boxShadow: { default: null, ":focus-visible": ring },
  },
  photoOn: { borderColor: { default: colors.primary, ":hover": colors.primary }, boxShadow: { default: `0 0 0 1px ${colors.primary}`, ":focus-visible": ring } },
  frame: { display: "grid", placeItems: "center", aspectRatio: "4 / 3", overflow: "hidden", backgroundColor: colors.muted, color: colors.mutedForeground },
  image: { width: "100%", height: "100%", objectFit: "cover" },
  caption: { overflow: "hidden", paddingInline: space[2], paddingBlock: space[1.5], fontSize: font.xs, textAlign: "start", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  tick: { position: "absolute", insetInlineEnd: 6, top: 6, display: "grid", placeItems: "center", width: 22, height: 22, borderRadius: radius.full, color: colors.primaryForeground, backgroundColor: colors.primary },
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
