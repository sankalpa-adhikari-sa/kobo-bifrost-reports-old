// What Claude proposed, as people look it over and use it.
import type { CellContent } from "./bindings/CellContent"
import type { Design } from "./bindings/Design"
import type { FoundField } from "./bindings/FoundField"
import type { NewBlank } from "./bindings/NewBlank"
import type { Person } from "./bindings/Person"
import type { PersonAsk } from "./bindings/PersonAsk"
import type { PersonTexts } from "./bindings/PersonTexts"
import type { Proposal } from "./bindings/Proposal"
import type { WantedField } from "./bindings/WantedField"
import { setBlank, setCell, sheetIn, wordOf } from "./design"
import { changeDocument, changeShared, documentTexts, sharedTexts } from "./person"
import { sentence } from "./sentence"

const there = (design: Design, sheet: string | null, id: string): CellContent | undefined => (sheet === null ? wordOf(design).blanks[id] : sheetIn(design, sheet).cells[id])

const same = (a: CellContent | undefined, b: CellContent) => JSON.stringify(a?.parts) === JSON.stringify(b.parts)

const put = (design: Design, sheet: string | null, id: string, content: CellContent) =>
  sheet === null ? setBlank(design, id, content.parts) : setCell(design, sheet, id, content.parts.length > 0 ? content : null)

/** Fills what is still open. */
export const applyProposals = (design: Design, sheet: string | null, found: readonly Proposal[]): Design =>
  found.reduce((d, p) => (there(d, sheet, p.id)?.parts.length ? d : put(d, sheet, p.id, p.content)), design)

/** Empties again what nobody changed since. */
export const dropProposals = (design: Design, sheet: string | null, found: readonly Proposal[]): Design =>
  found.reduce((d, p) => (same(there(d, sheet, p.id), p.content) ? put(d, sheet, p.id, { parts: [] }) : d), design)

/** One name for a template, with the places it stands for. */
export type Named = { name: string; places: NewBlank[] }

/** More different texts than this are the rows of a table. */
const FEW = 3

/** Each text by itself, so that two dates can get two names; the rows of a table are one. */
export function byName(blanks: readonly NewBlank[]): Named[] {
  const texts = new Map<string, Set<string>>()
  for (const { name, text } of blanks) texts.set(name, (texts.get(name) ?? new Set()).add(text))
  const out = new Map<string, Named>()
  for (const b of blanks) {
    const key = JSON.stringify([b.name, (texts.get(b.name)?.size ?? 0) > FEW ? "" : b.text])
    const named = out.get(key) ?? { name: b.name, places: [] }
    named.places.push(b)
    out.set(key, named)
  }
  return [...out.values()]
}

/** A field of a person's page that a paper can answer. */
export type PaperField = { id: string; name: string; hint: string; choices: string[]; now: string; set: (texts: PersonTexts, text: string) => PersonTexts }

/** Whole passages are for people to write, and tables have no single answer. */
const isPlain = ({ long, rows, photos }: PersonAsk["ask"]) => !long && rows.length === 0 && photos.length === 0

export function paperFields(person: Person, texts: PersonTexts): PaperField[] {
  const name = (report: number) => person.documents.find((d) => d.report === report)?.name ?? ""
  const hint = (ask: PersonAsk["ask"], report: number) => [`in the document “${name(report)}”`, sentence(ask)].filter(Boolean).join(": ")
  const shared = person.asks
    .filter((a) => isPlain(a.ask))
    .map((a): PaperField => {
      const { path } = a.ask
      const set = (t: PersonTexts, text: string) => changeShared(t, a, (w) => ({ written: { ...w.written, [path]: text } }))
      return { id: path, name: a.ask.name, hint: hint(a.ask, a.documents[0] ?? 0), choices: a.ask.choices, now: sharedTexts(texts, a).written[path] ?? "", set }
    })
  const single = person.documents.flatMap((d) =>
    d.asks.filter(isPlain).map((ask): PaperField => {
      const { path } = ask
      const set = (t: PersonTexts, text: string) => changeDocument(t, d.report, (w) => ({ written: { ...w.written, [path]: text } }))
      // Two letters can each have a number of their own with the same name.
      return { id: `${d.report} ${path}`, name: ask.name, hint: hint(ask, d.report), choices: ask.choices, now: documentTexts(texts, d.report).written[path] ?? "", set }
    }),
  )
  return [...shared, ...single]
}

export const wanted = (fields: readonly PaperField[]): WantedField[] => fields.map(({ id, name, hint, choices }) => ({ path: id, name, hint, choices }))

/** Something found, with what it would replace. It is ticked when nothing speaks against it. */
export type Finding = { field: PaperField; text: string; quote: string; sure: boolean; on: boolean }

export function findingsOf(fields: readonly PaperField[], found: readonly FoundField[]): Finding[] {
  return fields.flatMap((field) => {
    const f = found.find((x) => x.path === field.id)
    return f && f.text !== field.now.trim() ? [{ field, text: f.text, quote: f.quote, sure: f.sure, on: f.sure && !field.now.trim() }] : []
  })
}
