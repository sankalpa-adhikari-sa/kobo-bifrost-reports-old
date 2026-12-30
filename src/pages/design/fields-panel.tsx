// What people write into an Excel file themselves: every field of the file, written or not.
import * as stylex from "@stylexjs/stylex"
import { keepPreviousData, useMutation, useQuery } from "@tanstack/react-query"
import { CircleDashed, PencilLine, Search, Undo2 } from "lucide-react"
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, Input, Select } from "@/components/ui/controls"
import { Empty, ProgressBar } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { Design } from "@/lib/bindings/Design"
import { addMarked, blanksIn, changeBack, type FieldPlace, isUnwritten, type MarkedCell, marksLeft, type SheetField, sheetFields } from "@/lib/design"
import { plural } from "@/lib/format"
import { FieldState, SheetFieldInput } from "@/pages/sheet-field"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { ChangedDot } from "./chips"
import { useEditor, useSheet } from "./context"

/** Whether a field is in a cell with marks. */
export const has = ({ parts }: MarkedCell, name: string) => blanksIn(parts).includes(name)

/** What is in marks with nothing made of it yet: what people write, and what the answers of a list replace. */
export function useMarksLeft(): { unused: MarkedCell[]; answers: MarkedCell[] } {
  const { report, design } = useEditor()
  const { sheets, layouts } = useSheet()
  const left = useMemo(() => marksLeft(design, sheets, layouts), [design, sheets, layouts])
  // Which of them are fields and which belong to a table that is no list yet, the app knows better.
  const found = useQuery({ ...queries.fields(report.info.id, design), enabled: left.once.length > 0, placeholderData: keepPreviousData }).data
  const unused = useMemo(() => left.once.filter((m) => found?.sheets.find((s) => s.name === m.sheet)?.cells[m.cell]), [left, found])
  return { unused, answers: left.answers }
}

export function FieldsPanel() {
  const { design, change } = useEditor()
  const { sheets, sheet, cell, showCell } = useSheet()
  const { unused, answers } = useMarksLeft()
  const fields = useMemo(() => sheetFields(addMarked(design, unused), sheets.map((s) => s.name)), [design, unused, sheets])
  const done = fields.filter((f) => !isUnwritten(design, f.name)).length
  const notAsked = fields.filter((f) => unused.some((m) => has(m, f.name))).length
  const isHere = (p: FieldPlace) => p.sheet === sheet.name && p.cell === cell

  return (
    <div {...stylex.props(styles.panel)}>
      {fields.length === 0 ? (
        <Empty small icon={PencilLine} title="Nothing to write yet">
          Put a name in marks into your file, such as [place]. Or click any cell, then “Field”.
        </Empty>
      ) : (
        <>
          <div {...stylex.props(styles.top)}>
            <ProgressBar label={done === fields.length ? "Everything is written" : `${done} of ${plural(fields.length, "field")} written`} value={(done / fields.length) * 100} />
            <p {...stylex.props(styles.note)}>What only you know. It is kept for the next file.</p>
          </div>
          {notAsked > 0 && (
            <NotAsked onAsk={() => change((d) => addMarked(d, unused))}>{notAsked === fields.length ? "You are not asked for them" : `You are not asked for ${notAsked} of them`} when you create a file.</NotAsked>
          )}
          <ul {...stylex.props(styles.list)}>
            {fields.map((f) => (
              <OneField key={f.name} field={f} fields={fields} unused={unused.filter((m) => has(m, f.name))} on={f.places.some(isHere)} />
            ))}
          </ul>
        </>
      )}
      {answers.length > 0 && (
        <section {...stylex.props(styles.part)}>
          <h3 {...stylex.props(styles.title)}>For answers from the form</h3>
          <p {...stylex.props(styles.note)}>These are in the row of a list and stay empty for now. Drag a question onto them.</p>
          <ul>
            {answers.map((m) => (
              <li key={`${m.sheet}-${m.cell}`}>
                <button type="button" onClick={() => showCell(m)} {...stylex.props(styles.answer, isHere(m) && styles.answerOn)}>
                  <CircleDashed size={15} aria-hidden {...stylex.props(styles.open)} />
                  <span {...stylex.props(styles.answerName)}>{blanksIn(m.parts).join(", ")}</span>
                  <span {...stylex.props(styles.place)}>{m.sheet === sheet.name ? m.cell : `${m.sheet} ${m.cell}`}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <Marks />
    </div>
  )
}

/** Says that fields are only in the file so far, with a button to be asked for them. */
export function NotAsked({ onAsk, children }: { onAsk: () => void; children: ReactNode }) {
  return (
    <div {...stylex.props(styles.ask)}>
      <span {...stylex.props(styles.askText)}>{children}</span>
      <Button size="sm" onClick={onAsk}>
        Ask me
      </Button>
    </div>
  )
}

/** Which field stood here before it was given the text of another one. `places`: where, when that is not clear. */
export function ChangedFrom({ was, places = [], onBack }: { was: string; places?: readonly FieldPlace[]; onBack: () => void }) {
  return (
    <span {...stylex.props(styles.places)}>
      <ChangedDot />
      {places.length > 0 ? "Also for" : "Changed from"}
      <span {...stylex.props(styles.was)}>{was}</span>
      {places.map((p) => (
        <Place key={`${p.sheet}-${p.cell}`} place={p} />
      ))}
      <IconButton variant="ghost" icon={Undo2} label={`Change back to “${was}”`} onClick={onBack} style={styles.back} />
    </span>
  )
}

/** The cells of a field, to show them on the sheet. */
export function Places({ places, before }: { places: readonly FieldPlace[]; before?: string }) {
  return (
    <span {...stylex.props(styles.places)}>
      {before}
      {places.slice(0, MOST).map((p) => (
        <Place key={`${p.sheet}-${p.cell}`} place={p} />
      ))}
      {places.length > MOST && `and ${places.length - MOST} more`}
    </span>
  )
}

function Place({ place }: { place: FieldPlace }) {
  const { sheet, showCell } = useSheet()
  return (
    <button type="button" title="Show it on the sheet" onClick={() => showCell(place)} {...stylex.props(styles.place, styles.placeButton)}>
      {place.sheet === sheet.name ? place.cell : `${place.sheet} ${place.cell}`}
    </button>
  )
}

/** `unused`: its cells of which nothing is made yet. Writing it makes fields of them. */
function OneField({ field, fields, unused, on }: { field: SheetField; fields: readonly SheetField[]; unused: readonly MarkedCell[]; on: boolean }) {
  const { design, change } = useEditor()
  const { sheets, sheet, replaced } = useSheet()
  const row = useRef<HTMLLIElement>(null)
  useEffect(() => {
    if (on) row.current?.scrollIntoView({ block: "nearest" })
  }, [on])
  const { name, places } = field
  // One on this sheet needs no line of its own.
  const beside = places.length === 1 && places[0]?.sheet === sheet.name ? places[0] : undefined
  // The names people may look for that are now this field.
  const mine = replaced.filter((r) => r.name === name)
  const others = [...new Set(mine.map((r) => r.was))].map((was) => ({ was, all: mine.filter((r) => r.was === was) }))
  return (
    <li ref={row} {...stylex.props(styles.field, on && styles.fieldOn)}>
      <SheetFieldInput
        field={field}
        fields={fields}
        views={sheets}
        design={design}
        change={(next: (design: Design) => Design, tag) => change((d) => next(addMarked(d, unused)), tag)}
        unused={unused.length > 0}
        wide={34}
        icon={
          <span {...stylex.props(styles.state)}>
            <FieldState design={design} name={name} />
          </span>
        }
        corner={beside && <Place place={beside} />}
        about={
          (!beside || others.length > 0) && (
            <span {...stylex.props(styles.about)}>
              {!beside && (places.length > 0 ? <Places places={places} /> : "In the name of the file")}
              {others.map(({ was, all }) => (
                <ChangedFrom key={was} was={was} places={all.flatMap((r) => r.place ?? [])} onBack={() => change((d) => all.reduce(changeBack, d))} />
              ))}
            </span>
          )
        }
      />
    </li>
  )
}

/** Cells of one field that are named; the others are counted. */
const MOST = 5

const usualMarks: [string, string][] = [
  ["[", "]"],
  ["{", "}"],
  ["{{", "}}"],
  ["«", "»"],
  ["<", ">"],
]

/** How the file marks its fields. */
function Marks() {
  const { design, change, report } = useEditor()
  const { marks } = design.blanks
  const [other, setOther] = useState<[string, string] | null>(null)
  const find = useMutation({
    mutationFn: (marks: [string, string]) => api.findFields(report.info.id, design, marks),
    onSuccess: (found, [open, close]) => {
      change(() => found)
      setOther(null)
      const count = sheetFields(found).length
      toast.done(count > 0 ? `This report has ${plural(count, "field")} to write` : `Nothing is marked with ${open} ${close} in this file`)
    },
    onError: (e) => toast.problem(e),
  })
  const known = usualMarks.some(([open, close]) => open === marks[0] && close === marks[1])
  const options = [...usualMarks, ...(known ? [] : [marks])]
  const text = ([open, close]: readonly [string, string]) => `${open}Name${close}`
  return (
    <section {...stylex.props(styles.part, styles.marks)}>
      <Field label="In the file they look like">
        <Select
          value={other ? "other" : text(marks)}
          onChange={(value) => {
            const chosen = options.find((m) => text(m) === value)
            if (chosen) find.mutate(chosen)
            else setOther(["", ""])
          }}
          options={[...options.map((m) => ({ value: text(m), label: text(m) })), { value: "other", label: "Something else…" }]}
        />
      </Field>
      {other && (
        <>
          <div {...stylex.props(styles.own)}>
            <Input aria-label="Before the name" placeholder="Before" value={other[0]} onValueChange={(open) => setOther([open, other[1]])} />
            <span {...stylex.props(styles.ownName)}>Name</span>
            <Input aria-label="After the name" placeholder="After" value={other[1]} onValueChange={(close) => setOther([other[0], close])} />
          </div>
          <Button size="sm" icon={Search} pending={find.isPending} disabled={!other[0].trim() || !other[1].trim()} onClick={() => find.mutate(other)} style={styles.start}>
            Find them in the file
          </Button>
        </>
      )}
    </section>
  )
}

const styles = stylex.create({
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  top: { display: "flex", flexDirection: "column", gap: space[2] },
  note: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  ask: { display: "flex", alignItems: "center", gap: space[2.5], paddingBlock: space[2], paddingInline: space[2.5], borderRadius: radius.lg, backgroundColor: colors.muted },
  askText: { flexGrow: 1, minWidth: 0, fontSize: font.xs, lineHeight: 1.5 },
  // The selected one has a background that reaches a little further than its text.
  list: { display: "flex", flexDirection: "column", gap: space[1], marginInline: -8 },
  field: { padding: space[2], borderRadius: radius.lg },
  fieldOn: { backgroundColor: `color-mix(in oklch, ${colors.primary} 8%, transparent)` },
  state: { display: "flex", marginTop: 2 },
  open: { flexShrink: 0, color: colors.warnIcon },
  places: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[1] },
  about: { display: "flex", flexDirection: "column", gap: 2 },
  was: { minWidth: 0, fontWeight: 500, color: colors.foreground, overflowWrap: "anywhere" },
  back: { width: 22, height: 22, "--button-icon": "13px" },
  place: { flexShrink: 0, paddingInline: 6, borderRadius: radius.sm, fontSize: font.xxs, fontWeight: 500, lineHeight: 1.7, color: colors.mutedForeground, backgroundColor: colors.muted },
  placeButton: { cursor: "pointer", outline: "none", color: { default: colors.mutedForeground, ":hover": colors.foreground }, boxShadow: { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` } },
  part: { display: "flex", flexDirection: "column", gap: space[1.5] },
  title: { fontSize: font.ui, fontWeight: 600 },
  answer: {
    display: "flex",
    alignItems: "center",
    gap: space[2],
    width: "100%",
    minHeight: 32,
    paddingInline: space[2],
    borderRadius: radius.md,
    fontSize: font.ui,
    textAlign: "start",
    cursor: "pointer",
    outline: "none",
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  answerOn: { backgroundColor: `color-mix(in oklch, ${colors.primary} 8%, transparent)` },
  answerName: { flexGrow: 1, minWidth: 0, overflowWrap: "anywhere" },
  marks: { gap: space[2.5], paddingTop: space[4], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
  own: { display: "flex", alignItems: "center", gap: space[2] },
  ownName: { flexShrink: 0, fontSize: font.ui, color: colors.mutedForeground },
  start: { alignSelf: "flex-start" },
})
