// Changes to a design, each giving a new one. The rules of what a cell stands for match
// `build` on the Rust side (src-tauri/src/report/build.rs).
import type { Ask } from "./bindings/Ask"
import type { Auto } from "./bindings/Auto"
import type { BlankView } from "./bindings/BlankView"
import type { CellContent } from "./bindings/CellContent"
import type { Design } from "./bindings/Design"
import type { Format } from "./bindings/Format"
import type { Layout } from "./bindings/Layout"
import type { ListDesign } from "./bindings/ListDesign"
import type { Part } from "./bindings/Part"
import type { PartDesign } from "./bindings/PartDesign"
import type { SheetDesign } from "./bindings/SheetDesign"
import type { SheetView } from "./bindings/SheetView"
import type { Split } from "./bindings/Split"
import type { WordDesign } from "./bindings/WordDesign"
import type { WordView } from "./bindings/WordView"
import type { WriteAs } from "./bindings/WriteAs"
import { cellName, parseCell } from "./format"
import type { Question } from "./questions"

export const plainFormat: Format = {
  writeAs: "auto",
  date: "excel",
  digits: "asIs",
  code: false,
  replace: {},
  picked: null,
  separator: null,
  lastSeparator: null,
  otherwise: null,
  empty: "",
  pick: "newest",
  decimals: null,
  photo: false,
  area: null,
}

export const autoNames: Record<Auto, { label: string; hint: string }> = {
  rowNumber: { label: "Row number", hint: "1, 2, 3… down the list" },
  numberInGroup: { label: "Number in the group", hint: "Starts again at 1 in every group" },
  groupNumber: { label: "Group number", hint: "1, 2, 3… for the groups" },
  groupLetter: { label: "Nepali group letter", hint: "क, ख, ग… for the groups" },
  groupLatin: { label: "Group letter", hint: "A, B, C… for the groups" },
  count: { label: "How many", hint: "The number of entries" },
  inRows: { label: "In which rows", hint: "The numbers of these submissions in the file’s list: 1, 4, 5" },
  today: { label: "Today’s date", hint: "The day the file is made" },
}

export const fieldPart = (key: string, format: Partial<Format> = {}): Part => ({
  kind: "field",
  key,
  format: { ...plainFormat, ...format },
})
export const autoPart = (what: Auto, format: Partial<Format> = {}): Part => ({
  kind: "auto",
  what,
  format: { ...plainFormat, ...format },
})
export const textPart = (text: string): Part => ({ kind: "text", text })
export const sumPart = (formula: string, format: Partial<Format> = {}): Part => ({
  kind: "sum",
  formula,
  format: { ...plainFormat, writeAs: "money", ...format },
})

export const isInWords = (writeAs: WriteAs) => writeAs === "words" || writeAs === "wordsEnglish"

/** What only offices in Nepal write. */
const ofNepal: readonly string[] = ["bs", "bsFull", "bsLong", "bsMonth", "bsYear", "words", "kattha", "bigha", "dhur", "ropani", "aana", " र ", " तथा "]

/** The choices people have: elsewhere those of Nepal only where one is set already. */
export const forCountry = <T extends { value: string }>(options: readonly T[], nepal: boolean, now: string): T[] => options.filter((o) => nepal || o.value === now || !ofNepal.includes(o.value))

/** What a row of the template turns into. */
export type Zone = "list" | "old" | "head" | "foot" | "fixed"

export function zoneOf(list: ListDesign | null | undefined, row: number): Zone {
  if (!list) return "fixed"
  if (row === list.row) return "list"
  if (row > list.row && row <= list.lastRow) return "old"
  const { headRow, footRow } = list.group ?? {}
  if (headRow && row >= headRow && row < list.row) return "head"
  if (footRow && row > list.lastRow && row <= footRow) return "foot"
  return "fixed"
}

export const sheetIn = (design: Design, name: string): SheetDesign =>
  design.sheets.find((s) => s.name === name) ?? { name, list: null, cells: {}, added: [] }

export function changeSheet(design: Design, name: string, change: (sheet: SheetDesign) => SheetDesign): Design {
  const next = change(sheetIn(design, name))
  const known = design.sheets.some((s) => s.name === name)
  return { ...design, sheets: known ? design.sheets.map((s) => (s.name === name ? next : s)) : [...design.sheets, next] }
}

export const removeSheet = (design: Design, name: string): Design => ({
  ...design,
  sheets: design.sheets.filter((s) => s.name !== name),
})

export function setCell(design: Design, sheet: string, cell: string, content: CellContent | null): Design {
  return changeSheet(design, sheet, (s) => {
    const { [cell]: _, ...others } = s.cells
    return { ...s, cells: content && content.parts.length > 0 ? { ...others, [cell]: content } : others }
  })
}

export const listAt = (row: number, lastRow = row): ListDesign => ({
  row,
  lastRow: Math.max(row, lastRow),
  group: null,
  repeat: null,
  filters: [],
  sort: [],
  newestPer: null,
  growRows: true,
  skipUnasked: false,
})

/** The cell shown at a place: the first cell of a merged area for any cell inside it. */
export function anchorOf(view: SheetView, row: number, col: number): { row: number; col: number } {
  for (const r of view.rows) {
    if (r.row > row) break
    for (const c of r.cells) {
      if (!c.span) continue
      if (col >= c.col && col < c.col + c.span[0] && row >= r.row && row < r.row + c.span[1]) return { row: r.row, col: c.col }
    }
  }
  return { row, col }
}

export function cellAt(view: SheetView, row: number, col: number) {
  return view.rows.find((r) => r.row === row)?.cells.find((c) => c.col === col)
}

/**
 * Where something dropped on a cell goes. On a column's heading or on an old entry people mean
 * the column, so it goes to the list's row; the list is made when the sheet had none yet.
 */
export function landing(sheet: SheetDesign, view: SheetView, layout: Layout | null | undefined, row: number, col: number) {
  const list = sheet.list ?? (layout ? listAt(layout.row, layout.lastRow) : null)
  const at = anchorOf(view, row, col)
  if (list) {
    const inList = row >= list.row && row <= list.lastRow
    const inHeader = !!layout && row >= layout.header[0] && row <= layout.header[1]
    if (inList || inHeader) return { list, cell: cellName(list.row, inList ? col : at.col) }
  }
  return { list: sheet.list, cell: cellName(at.row, at.col) }
}

/** "Name: ........" keeps its "Name:" when an answer goes into it. */
export function keptText(text: string): string {
  const kept = text.replace(/[\s.…_-]+$/u, "").trimEnd()
  return /[:：ः]$/u.test(kept) || (kept !== text.trimEnd() && kept !== "") ? `${kept} ` : ""
}

/** Puts one thing into a cell, replacing what was mapped there. */
export function drop(design: Design, view: SheetView, layout: Layout | null | undefined, at: { row: number; col: number }, part: Part) {
  const sheet = sheetIn(design, view.name)
  const { list, cell } = landing(sheet, view, layout, at.row, at.col)
  const { row, col } = parseCell(cell)
  const there = cellAt(view, row, col)
  const kept = zoneOf(list, row) === "fixed" && there && !there.formula ? keptText(there.text) : ""
  const parts = kept ? [textPart(kept), part] : [part]
  const next = changeSheet(design, view.name, (s) => ({ ...s, list, cells: { ...s.cells, [cell]: { parts } } }))
  return { design: next, cell }
}

/** Moves a cell's content; two filled cells trade places. */
export function moveCell(design: Design, view: SheetView, layout: Layout | null | undefined, from: string, at: { row: number; col: number }) {
  const sheet = sheetIn(design, view.name)
  const { list, cell } = landing(sheet, view, layout, at.row, at.col)
  const content = sheet.cells[from]
  if (!content || cell === from) return { design, cell: from }
  const { [from]: _, [cell]: replaced, ...others } = sheet.cells
  const cells = { ...others, [cell]: content, ...(replaced ? { [from]: replaced } : {}) }
  return { design: changeSheet(design, view.name, (s) => ({ ...s, list, cells })), cell }
}

// ---- Columns that are not in the file. The rules match `add` on the Rust side (src-tauri/src/report/columns.rs). ----

/** The first and last column of what a cell of the list shows: more than one when they are merged. */
export function columnAt(view: SheetView, list: ListDesign | null, col: number): [number, number] {
  if (!list) return [col, col]
  const at = anchorOf(view, list.row, col)
  return [at.col, at.col + (cellAt(view, at.row, at.col)?.span?.[0] ?? 1) - 1]
}

/** Where a column added beside another one has its heading. Null when a wide heading takes it in. */
export function headingRow(view: SheetView, layout: Layout | null | undefined, [first, last]: [number, number]): number | null {
  if (!layout) return null
  const at = anchorOf(view, layout.header[1], first)
  const wide = cellAt(view, at.row, at.col)?.span?.[0] ?? 1
  return at.col < first || at.col + wide - 1 > last ? null : at.row
}

/**
 * Puts a new column beside another one of the list. Everything that is set up after it moves one
 * to the right, except what a title shows that begins there and gets wider.
 */
export function addColumn(design: Design, view: SheetView, layout: Layout | null | undefined, beside: number, side: "before" | "after", heading: string) {
  // Its own rows say which cells are merged, so the list is made when there was none yet.
  const list = sheetIn(design, view.name).list ?? (layout ? listAt(layout.row, layout.lastRow) : null)
  const [first, last] = columnAt(view, list, beside)
  const col = side === "after" ? last + 1 : first
  const row = headingRow(view, layout, [first, last])
  const next = changeSheet(design, view.name, (s) => {
    const cells: SheetDesign["cells"] = {}
    for (const [cell, content] of Object.entries(s.cells)) {
      const at = parseCell(cell)
      const title = side === "before" && at.col === first && first + (cellAt(view, at.row, at.col)?.span?.[0] ?? 1) - 1 > last
      cells[at.col >= col && !title ? cellName(at.row, at.col + 1) : cell] = content
    }
    if (row && heading.trim()) cells[cellName(row, col)] = { parts: [textPart(heading.trim())] }
    const added = [...s.added.map((a) => (a.col >= col ? { ...a, col: a.col + 1 } : a)), { col, likeNext: side === "before" }]
    return { ...s, list, cells, added: added.toSorted((a, b) => a.col - b.col) }
  })
  return { design: next, cell: cellName(list?.row ?? row ?? 1, col) }
}

/** Takes an added column out again, with what was set up in it. */
export function removeColumn(design: Design, view: SheetView, col: number): Design {
  return changeSheet(design, view.name, (s) => {
    const cells: SheetDesign["cells"] = {}
    for (const [cell, content] of Object.entries(s.cells)) {
      const at = parseCell(cell)
      // A title that begins here goes on over the next column.
      const title = (cellAt(view, at.row, at.col)?.span?.[0] ?? 1) > 1
      if (at.col === col && !title) continue
      cells[at.col > col ? cellName(at.row, at.col - 1) : cell] = content
    }
    return { ...s, cells, added: s.added.filter((a) => a.col !== col).map((a) => (a.col > col ? { ...a, col: a.col - 1 } : a)) }
  })
}

/** The same for designs whose sheets have the same columns. */
export const columnsKey = (design: Design): string => JSON.stringify(design.sheets.filter((s) => s.added.length > 0).map((s) => [s.name, s.added]))

/** Gives the list other rows. What was in its row moves along. */
export function setListRows(design: Design, sheet: string, row: number, lastRow: number): Design {
  return changeSheet(design, sheet, (s) => {
    if (!s.list) return { ...s, list: listAt(row, lastRow) }
    const before = s.list.row
    const cells: SheetDesign["cells"] = {}
    for (const [cell, content] of Object.entries(s.cells)) {
      const at = parseCell(cell)
      if (at.row !== before) cells[cell] ??= content
      else cells[cellName(row, at.col)] = content
    }
    return { ...s, cells, list: { ...s.list, row, lastRow: Math.max(row, lastRow) } }
  })
}

export const setList = (design: Design, sheet: string, change: Partial<ListDesign>): Design =>
  changeSheet(design, sheet, (s) => (s.list ? { ...s, list: { ...s.list, ...change } } : s))

/**
 * Groups the list by a question, or not at all. A heading the file already has above the first
 * entry is filled in the way it is written there: "(क) सिँचाइ" becomes "(letter) name".
 */
export function setGroup(design: Design, view: SheetView, layout: Layout | null | undefined, by: string | null): Design {
  const { list, cells } = sheetIn(design, view.name)
  if (!list) return design
  if (!by) return setList(design, view.name, { group: null })
  if (list.group) return setList(design, view.name, { group: { ...list.group, by } })
  const headRow = layout?.headRow && layout.headRow < list.row ? layout.headRow : null
  const next = setList(design, view.name, { group: { by, headRow, footRow: null } })
  const written = view.rows.find((r) => r.row === headRow)?.cells.find((c) => c.text.trim() && !c.formula)
  if (!headRow || !written || Object.keys(cells).some((c) => parseCell(c).row === headRow)) return next
  // "A farmer" begins with a word, "A. Farmers" with a letter.
  const [, open, letter, close] = /^(\s*\(?)([\u0915-\u0939]|[A-Z](?=[).:-]))(\)?[\s.:)-]*)/u.exec(written.text) ?? []
  // A letter on its own, not the first one of a word.
  const parts = letter && close ? [...(open ? [textPart(open)] : []), autoPart(letter < "a" ? "groupLatin" : "groupLetter"), textPart(close), fieldPart(by)] : [fieldPart(by)]
  return setCell(next, view.name, cellName(headRow, written.col), { parts })
}

export function keysIn(parts: readonly Part[]): string[] {
  return parts.flatMap((p) => (p.kind === "field" ? [p.key] : []))
}

/** Which cells of a sheet hold each question. */
export function whereUsed(sheet: SheetDesign): Map<string, string[]> {
  const used = new Map<string, string[]>()
  for (const [cell, content] of Object.entries(sheet.cells)) {
    for (const key of keysIn(content.parts)) used.set(key, [...(used.get(key) ?? []), cell])
  }
  return used
}

/** Another answer to "how many files". What told the files apart until now leaves the file name. */
export function splitAs(design: Design, kind: Split["kind"], names: ReadonlySet<string>): Design {
  const together = design.split.kind === "oneFile"
  const fileName = together ? design.fileName : design.fileName.filter((p, i, all) => p.kind !== "field" && !(p.kind === "text" && !p.text.trim() && all[i + 1]?.kind === "field"))
  const next = { ...design, fileName }
  if (kind === "perSubmission") return splitAll(next, names)
  return { ...next, split: kind === "perValue" ? { kind, key: "" } : { kind } }
}

/** One file for every answer to a question, with that answer in the file's name. */
export function splitBy(design: Design, key: string): Design {
  const before = design.split.kind === "perValue" ? design.split.key : ""
  const named = design.fileName.some((p) => p.kind === "field" && p.key === key)
  const renamed = design.fileName.map((p) => (before && p.kind === "field" && p.key === before ? { ...p, key } : p))
  const added = renamed.some((p) => p.kind === "field" && p.key === key) ? renamed : [...renamed, textPart(" "), fieldPart(key)]
  return { ...design, split: { kind: "perValue", key }, fileName: named || !key ? design.fileName : added }
}

/** One file for every submission. The first of `names` that the file uses tells the files apart. */
function splitAll(design: Design, names: ReadonlySet<string>): Design {
  const split = { ...design, split: { kind: "perSubmission" as const } }
  if (keysIn(design.fileName).some((k) => names.has(k))) return split
  const inWord = Object.values(design.word?.blanks ?? {}).flatMap((c) => keysIn(c?.parts ?? []))
  const used = [...design.sheets.flatMap((s) => Object.keys(s.cells).toSorted(byPlace).flatMap((c) => keysIn(s.cells[c]?.parts ?? []))), ...inWord]
  const name = used.find((k) => names.has(k))
  return name ? { ...split, fileName: [...design.fileName, textPart(" "), fieldPart(name)] } : split
}

const byPlace = (a: string, b: string) => {
  const [x, y] = [parseCell(a), parseCell(b)]
  return x.row - y.row || x.col - y.col
}

/** A new link's id: the first `l1`, `l2`… that is free. */
export function nextLinkId(design: Design): string {
  for (let n = 1; ; n++) if (!design.links.some((l) => l.id === `l${n}`)) return `l${n}`
}

type Rules = Pick<WordDesign, "filters" | "sort" | "newestPer">

/** Takes away a linked form and everything that used its answers. */
export function removeLink(design: Design, id: string): Design {
  const gone = (key: string | null | undefined) => !!key?.startsWith(`${id}:`)
  const parts = (list: Part[]) =>
    list
      .filter((p) => !(p.kind === "field" && gone(p.key)))
      .map((p) => (p.kind === "field" && gone(p.format.otherwise) ? { ...p, format: { ...p.format, otherwise: null } } : p))
  const contents = <T extends Record<string, CellContent | undefined>>(all: T) =>
    Object.fromEntries(
      Object.entries(all)
        .map(([at, c]) => [at, { parts: parts(c?.parts ?? []) }] as const)
        .filter(([, c]) => c.parts.length > 0),
    )
  const rules = (r: Rules): Rules => ({
    filters: r.filters.filter((f) => !gone(f.key)),
    sort: r.sort.filter((x) => !gone(x.key)),
    newestPer: gone(r.newestPer) ? null : r.newestPer,
  })
  const about = (p: PartDesign) => (p.each.kind === "value" ? p.each.key : p.each.kind === "entry" ? p.each.repeat : null)
  const { word } = design
  return {
    ...design,
    links: design.links.filter((l) => l.id !== id),
    fileName: parts(design.fileName),
    split: design.split.kind === "perValue" && gone(design.split.key) ? { kind: "oneFile" } : design.split,
    sheets: design.sheets.map((s) => ({
      ...s,
      cells: contents(s.cells),
      list: s.list && { ...s.list, ...rules(s.list), group: s.list.group && gone(s.list.group.by) ? null : s.list.group },
    })),
    word: word && {
      ...word,
      ...rules(word),
      blanks: contents(word.blanks),
      parts: Object.fromEntries(Object.entries(word.parts).filter(([, p]) => p && !gone(about(p)))),
    },
  }
}

// ---- Word files. The rules match `Writer` on the Rust side (src-tauri/src/report/word.rs). ----

const noWord: WordDesign = { filters: [], sort: [], newestPer: null, blanks: {}, helpers: {}, parts: {}, perFile: [], written: {}, without: [], chosen: {} }

export const wordOf = (design: Design): WordDesign => design.word ?? noWord

export const setWord = (design: Design, change: Partial<WordDesign>): Design => ({ ...design, word: { ...wordOf(design), ...change } })

/** What goes into a blank; without anything the app asks for it every time. */
export function setBlank(design: Design, id: string, parts: Part[]): Design {
  const { [id]: _, ...others } = wordOf(design).blanks
  return setWord(design, { blanks: parts.length > 0 ? { ...others, [id]: { parts } } : others })
}

export const setPart = (design: Design, id: string, part: PartDesign): Design => setWord(design, { parts: { ...wordOf(design).parts, [id]: part } })

/** Someone can write it by hand, one copy after another. */
export const isSimple = (view: WordView, id: string) => !view.parts.find((p) => p.id === id)?.nested && !view.blanks.some((b) => b.part === id && b.picture)

/** What a part is written again for, also when nobody said so. */
export function partDesign(view: WordView, word: WordDesign, id: string): PartDesign {
  const simple = isSimple(view, id)
  const design = word.parts[id] ?? { each: { kind: simple ? "written" : "asIs" }, mostFirst: false, atMost: null }
  return design.each.kind === "written" && !simple ? { ...design, each: { kind: "asIs" } } : design
}

/** A blank here stands for one submission, or one entry of it, and not for many. */
export function isOne(view: WordView, word: WordDesign, blank: BlankView): boolean {
  if (!blank.part) return false
  const { kind } = partDesign(view, word, blank.part).each
  return kind === "submission" || kind === "entry"
}

/** A blank's name inside of its part, as a calculation calls it. */
export const nameIn = (blank: BlankView) => (blank.part && blank.id.startsWith(`${blank.part}|`) ? blank.id.slice(blank.part.length + 1) : blank.id)

/** The blanks a calculation in this one can use: those of its part, and of the parts around it. */
export function sumNames(view: WordView, blank: BlankView): string[] {
  const around: (string | null)[] = []
  for (let id = blank.part; id; id = view.parts.find((p) => p.id === id)?.part ?? null) around.push(id)
  const names = [...around, null].flatMap((part) => view.blanks.filter((b) => b.part === part && !b.picture && b.id !== blank.id).map(nameIn))
  return [...new Set(names)]
}

/** Names in a calculation that no blank has. */
export const unknownNames = (formula: string, names: readonly string[]) => [...formula.matchAll(/\[([^\]]*)\]/g)].map((m) => (m[1] ?? "").trim()).filter((n) => !names.includes(n))

const has = (text: string, words: readonly string[]) => words.some((w) => text.toLocaleLowerCase().includes(w))

/** Of the day and other things the app fills in, and of calculations. */
export const usualFormat = ({ writing }: WordView, kind: Part["kind"]): Partial<Format> => ({ digits: writing.digits, date: writing.date, ...(kind === "sum" && { writeAs: writing.money }) })

/** How an answer is written into a blank, going by the blank's name and the language of the file. */
export function blankFormat(view: WordView, blank: BlankView, question: Question, one: boolean): Partial<Format> {
  if (blank.picture) return { photo: true }
  const { kind } = question.field
  const { writing } = view
  const format: Partial<Format> = { digits: writing.digits }
  if (kind === "date" || kind === "dateTime") {
    const date = has(blank.name, ["महिना", "month"]) ? writing.month : has(blank.name, ["आर्थिक वर्ष", "आ.व.", "fiscal year"]) ? writing.year : writing.date
    const pick = has(blank.name, ["सुरु", "शुरु", "देखि", "start", "from", "first"]) ? "smallest" : "largest"
    return { ...format, date, pick: one ? "newest" : pick }
  }
  if (kind === "number" || kind === "calculated") {
    if (has(blank.name, ["अक्षर"])) format.writeAs = "words"
    else if (has(blank.name, ["in words"])) format.writeAs = writing.words
    else if (has(blank.name, ["रकम", "रु.", "लागत", "amount", "cost", "price"])) format.writeAs = writing.money
  }
  if (one) return format
  if (format.writeAs) return { ...format, pick: "sum" }
  return { ...format, pick: "all", lastSeparator: writing.and }
}

/** What a part is written again for once a question lands in it: people mean a list of the answers. */
function usualDesign(view: WordView, id: string, question: Question): PartDesign {
  const part = view.parts.find((p) => p.id === id)
  const photos = view.blanks.some((b) => b.part === id && b.picture)
  const design = { mostFirst: false, atMost: photos && !part?.rows ? (part?.copies ?? null) : null }
  // A chapter with lists in it is about one answer that many submissions have.
  if (part?.nested) return { ...design, each: { kind: "value", key: question.key }, mostFirst: true }
  const { repeat } = question.field
  return { ...design, each: repeat && !question.key.includes(":") ? { kind: "entry", repeat } : { kind: "submission" } }
}

/**
 * Puts one thing into a blank, replacing what was there. `repeated`: the part around it was not
 * set up yet, so from now on it is written again for this.
 */
export function dropInBlank(design: Design, view: WordView, blank: BlankView, part: Part, question?: Question) {
  let next = design
  let repeated: PartDesign | null = null
  if (question && blank.part && ["written", "asIs"].includes(partDesign(view, wordOf(design), blank.part).each.kind)) {
    repeated = usualDesign(view, blank.part, question)
    next = setPart(design, blank.part, repeated)
  }
  const one = isOne(view, wordOf(next), blank)
  const format = question ? blankFormat(view, blank, question, one) : usualFormat(view, part.kind)
  const written = part.kind === "text" ? part : { ...part, format: { ...part.format, ...format } }
  return { design: setBlank(next, blank.id, [written]), repeated }
}

/** Which questions go into the blanks, and into how many. */
export function whereInWord(word: WordDesign): Map<string, number> {
  const used = new Map<string, number>()
  for (const content of Object.values(word.blanks)) {
    for (const key of keysIn(content?.parts ?? [])) used.set(key, (used.get(key) ?? 0) + 1)
  }
  return used
}

/** The rows someone wrote into a table, up to the last one with something in it. */
export function writtenRows(written: WordDesign["written"], path: string, names: readonly string[]): string[][] {
  const rows: string[][] = []
  for (const [key, text] of Object.entries(written)) {
    if (!text || !key.startsWith(path)) continue
    const [n, name] = [Number.parseInt(key.slice(path.length), 10), key.slice(key.indexOf("|", path.length) + 1)]
    const column = names.indexOf(name)
    if (!(n > 0) || column < 0) continue
    while (rows.length < n) rows.push(names.map(() => ""))
    const row = rows[n - 1]
    if (row) row[column] = text
  }
  return rows
}

export function writeRows(written: WordDesign["written"], path: string, names: readonly string[], rows: readonly (readonly string[])[]): WordDesign["written"] {
  const mine = (key: string) => key.startsWith(path) && names.includes(key.slice(key.indexOf("|", path.length) + 1))
  const others = Object.entries(written).filter(([key]) => !mine(key))
  const next = rows.flatMap((row, n) => names.flatMap((name, c) => (row[c] ? [[`${path}${n + 1}|${name}`, row[c]] as const] : [])))
  return Object.fromEntries([...others, ...next])
}

/** Several cells copied from a table land in the cells right of and below the one they are pasted into. */
export function pasteRows(rows: readonly (readonly string[])[], text: string, row: number, column: number, columns: number): string[][] {
  const next = rows.map((r) => [...r])
  const lines = text.replace(/\r\n?/g, "\n").replace(/\n$/, "").split("\n")
  lines.forEach((line, i) => {
    while (next.length <= row + i) next.push(Array.from({ length: columns }, () => ""))
    line.split("\t").forEach((cell, c) => {
      const target = next[row + i]
      if (target && column + c < columns) target[column + c] = cell.trim()
    })
  })
  return next
}

/** What a path starts with when it is about one of several files: `@12|`. */
export const fileOf = (path: string) => (path.startsWith("@") ? path.slice(0, path.indexOf("|") + 1) : "")

/** What is short enough to be asked in a table with a row for every file. */
export const inTable = (ask: Ask) => !!fileOf(ask.path) && !ask.long && ask.rows.length === 0 && ask.photos.length === 0

export type FileColumn = { name: string; label: string; choices: string[] }

/** The columns of that table. A file's path and a column's name are the path of the cell. */
export function fileColumns(asks: readonly Ask[]): FileColumn[] {
  const columns = new Map<string, FileColumn>()
  for (const a of asks) {
    const name = a.path.slice(fileOf(a.path).length)
    if (inTable(a) && !columns.has(name)) columns.set(name, { name, label: a.name, choices: a.choices })
  }
  return [...columns.values()]
}
