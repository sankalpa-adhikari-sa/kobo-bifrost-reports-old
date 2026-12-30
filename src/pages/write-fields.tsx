// What the app asks before a Word file is made: fields, tables whose rows people write, and photos to choose.
import * as stylex from "@stylexjs/stylex"
import { useQuery } from "@tanstack/react-query"
import { Check, Eye, EyeOff, ImageOff, Plus, Trash2 } from "lucide-react"
import { type ClipboardEvent, type ReactNode, useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, Input, Select, TextArea } from "@/components/ui/controls"
import { IconButton } from "@/components/ui/icon-button"
import { queries } from "@/lib/api"
import type { Ask } from "@/lib/bindings/Ask"
import type { AskPhoto } from "@/lib/bindings/AskPhoto"
import type { WordDesign } from "@/lib/bindings/WordDesign"
import { pasteRows, writeRows, writtenRows } from "@/lib/design"
import { sentence } from "@/lib/sentence"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { DraftButton, useDraft } from "./draft"

export type Texts = Pick<WordDesign, "written" | "without" | "chosen">
export type ChangeTexts = (change: (texts: Texts) => Partial<Texts>, tag?: string) => void

/** Fields side by side, as many as there is room for. */
export function AskFields({ children, under }: { children: ReactNode; /** Right below a line that has its own space. */ under?: boolean }) {
  return <div {...stylex.props(styles.fields, under && styles.close)}>{children}</div>
}

export function isOpen(ask: Ask, word: Texts): boolean {
  if (ask.photos.length > 0) return false
  if (ask.rows.length > 0) return writtenRows(word.written, ask.path, ask.rows.map((r) => r.name)).length === 0
  return !word.written[ask.path]?.trim() && !word.without.includes(ask.path)
}

/** Whatever an ask needs: a field, a table to write or photos to choose. */
export function AskField({ ask, report, word, change, note }: { ask: Ask; report: number; word: Texts; change: ChangeTexts; note?: string }) {
  if (ask.rows.length > 0) return <Rows ask={ask} word={word} change={change} />
  if (ask.photos.length > 0) return <Photos ask={ask} report={report} chosen={word.chosen[ask.path]} change={change} />
  return <OneField ask={ask} report={report} word={word} change={change} note={note} />
}

function OneField({ ask, report, word, change, note }: { ask: Ask; report: number; word: Texts; change: ChangeTexts; /** Said instead of the words around it. */ note?: string }) {
  const value = word.written[ask.path] ?? ""
  const out = word.without.includes(ask.path)
  const set = (text: string) => change((w) => ({ written: { ...w.written, [ask.path]: text } }), `write-${ask.path}`)
  const long = ask.long || value.includes("\n") || value.length > 70
  const draft = useDraft(report, ask, value, (text) => change((w) => ({ written: { ...w.written, [ask.path]: text } })))
  return (
    <div {...stylex.props(writeStyles.one, long && writeStyles.wide)}>
      <Field
        label={<span {...stylex.props(writeStyles.label, ask.line && styles.beside, out && writeStyles.out)}>{ask.name}</span>}
        help={out ? "This line is not in the file." : note ?? sentence(ask)}
      >
        {!out &&
          (ask.choices.length > 0 ? (
            <Select value={value} onChange={set} options={[{ value: "", label: "Choose…" }, ...ask.choices.map((c) => ({ value: c, label: c }))]} />
          ) : long ? (
            <TextArea value={value} onValueChange={set} readOnly={draft?.isPending} aria-busy={draft?.isPending} />
          ) : (
            <Input value={value} onValueChange={set} />
          ))}
      </Field>
      {draft && ask.long && !out && <DraftButton draft={draft} name={ask.name} written={!!value.trim()} />}
      {ask.line && (
        <Button
          size="sm"
          variant="ghost"
          icon={out ? Eye : EyeOff}
          aria-label={`${out ? "Put this line back" : "Leave this line out"}: ${ask.name}`}
          onClick={() => change((w) => ({ without: out ? w.without.filter((p) => p !== ask.path) : [...w.without, ask.path] }))}
          style={writeStyles.leave}
        >
          {out ? "Put this line back" : "Leave this line out"}
        </Button>
      )}
    </div>
  )
}

/** A table whose rows people write. Cells copied from Excel or Word can be pasted into it. */
function Rows({ ask, word, change }: { ask: Ask; word: Texts; change: ChangeTexts }) {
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
    <div {...stylex.props(writeStyles.wide)}>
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
        <span {...stylex.props(writeStyles.quiet)}>You can also paste rows from Excel.</span>
      </div>
    </div>
  )
}

function Photos({ ask, report, chosen, change }: { ask: Ask; report: number; chosen: string[] | undefined; change: ChangeTexts }) {
  const now = ask.photos.filter((p) => p.chosen).map((p) => p.tag)
  const mine = chosen && (chosen.length === 0 || ask.photos.some((p) => chosen.includes(p.tag))) ? chosen : now
  const count = ask.photos.filter((p) => mine.includes(p.tag)).length
  const toggle = (tag: string) =>
    // In the order of the file, whatever the order of the clicks.
    change((w) => ({ chosen: { ...w.chosen, [ask.path]: ask.photos.map((p) => p.tag).filter((t) => (t === tag ? !mine.includes(t) : mine.includes(t))) } }))
  return (
    <div {...stylex.props(writeStyles.wide)}>
      <p {...stylex.props(writeStyles.quiet)}>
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

/** For all that people write before a file is made. */
export const writeStyles = stylex.create({
  quiet: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  one: { position: "relative", minWidth: 0 },
  wide: { gridColumn: "1 / -1", minWidth: 0 },
  label: { display: "block", minHeight: 20 },
  out: { textDecorationLine: "line-through", color: colors.mutedForeground },
  leave: { position: "absolute", insetInlineEnd: 0, top: -4, fontWeight: 400, color: colors.mutedForeground },
  /** What comes next, at the bottom of the window. */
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

const styles = stylex.create({
  fields: { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))", alignItems: "start", columnGap: space[4], rowGap: space[4], padding: space[4] },
  close: { paddingTop: space[1] },
  beside: { paddingInlineEnd: 158 },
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
})
