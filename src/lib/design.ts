// Changes to a design, each giving a new one. The rules of what a cell stands for match
// `build` on the Rust side (src-tauri/src/report/build.rs).
import type { Across } from "./bindings/Across"
import type { Ask } from "./bindings/Ask"
import type { Auto } from "./bindings/Auto"
import type { BlankView } from "./bindings/BlankView"
import type { CellContent } from "./bindings/CellContent"
import type { Design } from "./bindings/Design"
import type { Filter } from "./bindings/Filter"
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
import { cellName, columnName, parseCell, plural } from "./format"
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
  rowNumber: { label: "Row number", hint: "1, 2, 3… for the entries" },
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

/** A field of an Excel file: what someone writes under this name. */
export const blankPart = (name: string): Part => ({ kind: "blank", name })

export const isInWords = (writeAs: WriteAs) => writeAs === "words" || writeAs === "wordsEnglish"

/** What only offices in Nepal write. */
const ofNepal: readonly string[] = ["bs", "bsFull", "bsLong", "bsMonth", "bsYear", "words", "kattha", "bigha", "dhur", "ropani", "aana", " र ", " तथा "]

/** The choices people have: elsewhere those of Nepal only where one is set already. */
export const forCountry = <T extends { value: string }>(options: readonly T[], nepal: boolean, now: string): T[] => options.filter((o) => nepal || o.value === now || !ofNepal.includes(o.value))

/** What a cell of the template turns into. */
export type Zone = "list" | "old" | "head" | "foot" | "fixed"

const isBetween = (n: number, from: number, to: number) => n >= from && n <= to

export const zoneOf = (lists: readonly ListDesign[], row: number, col: number): Zone => lists.map((l) => zoneIn(l, row, col)).find((zone) => zone !== "fixed") ?? "fixed"

function zoneIn({ row: from, lastRow: to, across, group }: ListDesign, row: number, col: number): Zone {
  if (across && !isBetween(row, from, to)) return "fixed"
  // A list that grows to the right has columns where the others have rows.
  const at = across ? col : row
  const [first, last] = across ? [across.col, across.lastCol] : [from, to]
  const [head, foot] = !group ? [] : across ? [across.headCol, across.footCol] : [group.headRow, group.footRow]
  if (at === first) return "list"
  if (at > first && at <= last) return "old"
  if (head && at >= head && at < first) return "head"
  if (foot && at > last && at <= foot) return "foot"
  return "fixed"
}

/** What a whole row turns into. The rows of a list that grows to the right are only marked as its own. */
export const rowZone = (lists: readonly ListDesign[], row: number): Zone =>
  lists.map((l): Zone => (!l.across ? zoneIn(l, row, 0) : isBetween(row, l.row, l.lastRow) ? "head" : "fixed")).find((zone) => zone !== "fixed") ?? "fixed"

/** What a column turns into in the rows of a list. */
export const columnZone = (list: ListDesign | null, col: number): Zone => (list?.across ? zoneIn(list, list.row, col) : "fixed")

/** The list that writes a cell for every entry. */
export const listWith = (lists: readonly ListDesign[], row: number, col: number): ListDesign | undefined => lists.find((l) => zoneIn(l, row, col) === "list")

/** "row 7", or "column C, rows 3 to 9". */
export function placeOf({ row, lastRow, across }: ListDesign): string {
  if (!across) return `row ${row}`
  return `column ${columnName(across.col)}, ${row === lastRow ? `row ${row}` : `rows ${row} to ${lastRow}`}`
}

/** How far above a table its title can stand. */
const TITLE_ROWS = 3

/** The words that stand on their own above a row: "Suitable applications". Not a line that asks for something, such as "Date: ....". */
function titleAbove(view: SheetView, row: number, within = TITLE_ROWS): string {
  for (const above of view.rows.filter((r) => r.row < row && r.row >= row - within).toReversed()) {
    const [only, ...more] = above.cells.filter((c) => c.text.trim() || c.formula)
    const text = only?.text.trim().replace(/\s+/g, " ") ?? ""
    if (!only || /[.…_]{2,}$/.test(text)) continue
    return more.length === 0 && !only.formula && /\p{L}/u.test(text) ? text.replace(/\s*[:：]$/, "") : ""
  }
  return ""
}

/** What the file calls a table. Empty when it does not say. */
export const tableTitle = (view: SheetView, table: Layout): string => titleAbove(view, table.header[0])

/** What the file calls a list, by the table it fills. Empty when it does not say. */
export function listTitle(view: SheetView, lists: readonly ListDesign[], tables: readonly Layout[], list: ListDesign): string {
  const table = tableOf(lists, tables, list)
  // One that starts well below a table is not that table.
  if (table && list.row <= table.lastRow + 1) return tableTitle(view, table)
  const [from, to] = blockOf(list)
  const { across } = list
  const hasTitles = !!across && view.rows.some((r) => isBetween(r.row, from, to) && titleBeside(view, r.row, across.col))
  // What is further above one on its own is about something else, such as a signature.
  return titleAbove(view, from, hasTitles ? TITLE_ROWS : 1)
}

/** The rows of a list in the file, with the heading and the subtotal of its groups. */
export const blockOf = ({ row, lastRow, across, group }: ListDesign): [number, number] => (across ? [row, lastRow] : [group?.headRow ?? row, group?.footRow ?? lastRow])

/** Between which rows a list can grow without getting into another one. */
export function roomFor(lists: readonly ListDesign[], list: ListDesign): [number, number] {
  const others = lists.filter((l) => l.row !== list.row).map(blockOf)
  return [Math.max(0, ...others.map(([, to]) => to).filter((to) => to < list.row)) + 1, Math.min(1_000_001, ...others.map(([from]) => from).filter((from) => from > list.row)) - 1]
}

export const isFree = (lists: readonly ListDesign[], from: number, to: number) => lists.map(blockOf).every(([a, b]) => to < a || from > b)

/** The list a row belongs to, or the one closest to it. */
export function nearestList(lists: readonly ListDesign[], row: number | null): ListDesign | null {
  if (row === null) return lists[0] ?? null
  const distance = (l: ListDesign) => {
    const [from, to] = blockOf(l)
    return Math.max(from - row, row - to, 0)
  }
  return lists.toSorted((a, b) => distance(a) - distance(b))[0] ?? null
}

/** The table of the file that a list fills: the one right above it. Null when it has no headings of its own there. */
export function tableOf(lists: readonly ListDesign[], tables: readonly Layout[], list: ListDesign): Layout | null {
  const table = list.across ? undefined : tables.findLast((t) => t.header[1] < list.row)
  return table && !lists.some((l) => l.row < list.row && blockOf(l)[1] > table.header[1]) ? table : null
}

/** The tables that no list fills yet. */
export function openTables({ lists, cells }: SheetDesign, tables: readonly Layout[]): Layout[] {
  const taken = new Set(lists.map((l) => tableOf(lists, tables, l)))
  // Someone who filled single cells of it does not want a list there. Fields were found by the app.
  const single = Object.keys(cells).flatMap((c) => (hasOnlyFields(cells[c]) ? [] : [parseCell(c).row]))
  return tables.filter((t) => !taken.has(t) && isFree(lists, t.row, t.lastRow) && !single.some((row) => row >= t.row && row <= t.lastRow))
}

/** Whether a list can start in a row besides those of the open tables: not in another list, nor in the headings of a table. */
export const canStart = (sheet: SheetDesign, tables: readonly Layout[], row: number) =>
  isFree(sheet.lists, row, row) && !tables.some((t) => row >= t.header[0] && row <= t.header[1]) && !openTables(sheet, tables).some((t) => row >= t.row && row <= t.lastRow)

export const sheetIn = (design: Design, name: string): SheetDesign =>
  design.sheets.find((s) => s.name === name) ?? { name, lists: [], cells: {}, added: [] }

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

/** The same for what goes into it; what it is about stays. */
export const setParts = (design: Design, sheet: string, cell: string, parts: Part[]): Design => setCell(design, sheet, cell, { ...sheetIn(design, sheet).cells[cell], parts })

export const listAt = (row: number, lastRow = row): ListDesign => ({
  row,
  lastRow: Math.max(row, lastRow),
  across: null,
  group: null,
  repeat: null,
  filters: [],
  sort: [],
  newestPer: null,
  growRows: true,
  skipUnasked: false,
})

/** One that grows to the right: these rows, with the entries from a column on. */
export const listAcross = (row: number, lastRow: number, col: number, lastCol = col): ListDesign => ({ ...listAt(row, lastRow), across: { col, lastCol, headCol: null, footCol: null } })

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

/** One more list, with what goes into its columns. What is set up already stays. */
export const addList = (design: Design, sheet: string, list: ListDesign, cells: SheetDesign["cells"] = {}): Design =>
  changeSheet(design, sheet, (s) => {
    const next = { ...s, lists: withList(s.lists, list) }
    return { ...next, cells: { ...cells, ...cellsWithin(s, next.lists) } }
  })

/**
 * The cells of a sheet once it has these lists. A new list writes its entries over the fields that were
 * found in its rows; what someone put there stays.
 */
function cellsWithin({ lists, cells }: SheetDesign, next: readonly ListDesign[]): SheetDesign["cells"] {
  const added = next.filter((l) => !lists.includes(l))
  const inEntry = (cell: string) => {
    const { row, col } = parseCell(cell)
    return ["list", "old"].includes(zoneOf(added, row, col))
  }
  return Object.fromEntries(Object.entries(cells).filter(([cell, content]) => !(hasOnlyFields(content) && inEntry(cell))))
}

/** What the app recognised on a sheet, with the fields that are there. */
export const withSuggested = (design: Design, found: SheetDesign): Design =>
  changeSheet(design, found.name, (s) => ({ ...found, added: s.added, cells: { ...cellsWithin(s, found.lists), ...found.cells } }))

const withList = (lists: readonly ListDesign[], list: ListDesign) => [...lists, list].toSorted((a, b) => a.row - b.row)

/**
 * Puts a list in the place of another one, or besides the others. The one it replaces hands on which submissions
 * are in it, and in which order. Where the rows belong to another list already, it gets fewer.
 */
export function startList(design: Design, sheet: string, { lists: [list], cells }: Pick<SheetDesign, "lists" | "cells">, near: number, instead: ListDesign | null = null): Design {
  if (!list) return design
  const base = instead ? removeList(design, sheet, instead.row) : design
  const { lists } = sheetIn(base, sheet)
  if (!isFree(lists, near, near)) return design
  const [from, to] = roomFor(lists, { ...list, row: near })
  const { filters, sort, newestPer, repeat, growRows } = instead ?? list
  const group = instead?.group ? { by: instead.group.by, headRow: null, footRow: null } : list.group
  const next = { ...list, filters, sort, newestPer, repeat, growRows, group, row: Math.max(from, list.row), lastRow: Math.min(to, list.lastRow) }
  const own = Object.entries(cells).filter(([cell]) => {
    const { row, col } = parseCell(cell)
    return zoneIn(next, row, col) === "list"
  })
  return addList(base, sheet, next, Object.fromEntries(own))
}

/** Takes a list away with everything in its rows. */
export function removeList(design: Design, sheet: string, row: number): Design {
  return changeSheet(design, sheet, (s) => {
    const list = s.lists.find((l) => l.row === row)
    if (!list) return s
    const cells = Object.entries(s.cells).filter(([cell]) => zoneIn(list, parseCell(cell).row, parseCell(cell).col) === "fixed")
    return { ...s, lists: s.lists.filter((l) => l !== list), cells: Object.fromEntries(cells.map(([cell, c]) => [cell, c?.ofList === row ? { parts: c.parts } : c])) }
  })
}

/**
 * Where something dropped on a cell goes. On a column's heading or on an old entry people mean
 * the column, so it goes to the list's row; the list is made when the table had none yet.
 */
export function landing(sheet: SheetDesign, view: SheetView, tables: readonly Layout[], row: number, col: number) {
  const { lists } = sheet
  const at = anchorOf(view, row, col)
  const inside = lists.find((l) => row >= l.row && row <= l.lastRow)
  if (inside?.across) {
    const first = inside.across.col
    const zone = zoneIn(inside, row, col)
    // A title beside the entries stands for its row, but not one that goes over them.
    const title = zone === "fixed" && at.col + (cellAt(view, at.row, at.col)?.span?.[0] ?? 1) <= first
    return { lists, cell: title || zone === "list" || zone === "old" ? cellName(anchorOf(view, row, first).row, first) : cellName(at.row, at.col) }
  }
  if (inside) return { lists, cell: cellName(inside.row, col) }
  const table = tables.find((t) => row >= t.header[0] && row <= t.header[1])
  const list = table && lists.find((l) => tableOf(lists, tables, l) === table)
  if (list) return { lists, cell: cellName(list.row, at.col) }
  const open = openTables(sheet, tables).find((t) => t === table || (row >= t.row && row <= t.lastRow))
  if (open) return { lists: withList(lists, listAt(open.row, open.lastRow)), cell: cellName(open.row, open === table ? at.col : col) }
  return { lists, cell: cellName(at.row, at.col) }
}

/** "Name: ........" keeps its "Name:" when an answer goes into it. */
export function keptText(text: string): string {
  const kept = text.replace(/[\s.…_-]+$/u, "").trimEnd()
  return /[:：ः]$/u.test(kept) || (kept !== text.trimEnd() && kept !== "") ? `${kept} ` : ""
}

/**
 * Puts one thing into a cell, replacing what was mapped there. In a cell with fields it takes the place of one:
 * the one with this name, or the first.
 */
export function drop(design: Design, view: SheetView, tables: readonly Layout[], at: { row: number; col: number }, part: Part, name = "") {
  const sheet = sheetIn(design, view.name)
  const { lists, cell } = landing(sheet, view, tables, at.row, at.col)
  const { row, col } = parseCell(cell)
  const there = cellAt(view, row, col)
  const cells = cellsWithin(sheet, lists)
  const now = cells[cell]?.parts ?? []
  const fields = now.filter((p) => p.kind === "blank")
  const field = fields.find((p) => isAlike(p.name, name)) ?? fields[0]
  const kept = zoneOf(lists, row, col) === "fixed" && there && !there.formula ? keptText(there.text) : ""
  const parts = field ? now.map((p) => (p === field ? part : p)) : kept ? [textPart(kept), part] : [part]
  const next = changeSheet(design, view.name, (s) => ({ ...s, lists, cells: { ...cells, [cell]: { ...cells[cell], parts } } }))
  return { design: next, cell }
}

/** Moves a cell's content; two filled cells trade places. */
export function moveCell(design: Design, view: SheetView, tables: readonly Layout[], from: string, at: { row: number; col: number }) {
  const sheet = sheetIn(design, view.name)
  const { lists, cell } = landing(sheet, view, tables, at.row, at.col)
  const content = sheet.cells[from]
  if (!content || cell === from) return { design, cell: from }
  const { [from]: _, [cell]: replaced, ...others } = { ...cellsWithin(sheet, lists), [from]: content }
  const cells = { ...others, [cell]: content, ...(replaced ? { [from]: replaced } : {}) }
  return { design: changeSheet(design, view.name, (s) => ({ ...s, lists, cells })), cell }
}

// ---- Columns that are not in the file. The rules match `add` on the Rust side (src-tauri/src/report/columns.rs). ----

/** The first and last column of what a cell of the list shows: more than one when they are merged. */
export function columnAt(view: SheetView, list: ListDesign | null, col: number): [number, number] {
  if (!list) return [col, col]
  const at = anchorOf(view, list.row, col)
  return [at.col, at.col + (cellAt(view, at.row, at.col)?.span?.[0] ?? 1) - 1]
}

/** Where a column added beside another one has its heading. Null when a wide heading takes it in. */
export function headingRow(view: SheetView, table: Layout | null, [first, last]: [number, number]): number | null {
  if (!table) return null
  const at = anchorOf(view, table.header[1], first)
  const wide = cellAt(view, at.row, at.col)?.span?.[0] ?? 1
  return at.col < first || at.col + wide - 1 > last ? null : at.row
}

/** The list that a cell is in or closest to, and its table. Without a list: the table the cell is in, or the first. */
export function around({ lists }: SheetDesign, tables: readonly Layout[], row: number | null): { list: ListDesign | null; table: Layout | null } {
  const list = nearestList(lists, row)
  if (list) return { list, table: tableOf(lists, tables, list) }
  return { list, table: tables.find((t) => row !== null && row >= t.header[0] && row <= t.lastRow) ?? tables[0] ?? null }
}

/**
 * Puts a new column beside the one of a cell. Everything that is set up after it moves one
 * to the right, except what a title shows that begins there and gets wider.
 */
export function addColumn(design: Design, view: SheetView, tables: readonly Layout[], beside: { row: number; col: number }, side: "before" | "after", heading: string) {
  // Its own rows say which cells are merged, so the list is made when there was none yet.
  const sheet = sheetIn(design, view.name)
  const { list: own, table } = around(sheet, tables, beside.row)
  const list = own ?? (table && listAt(table.row, table.lastRow))
  const lists = own || !list ? sheet.lists : [list]
  const [first, last] = columnAt(view, list, beside.col)
  const col = side === "after" ? last + 1 : first
  const row = headingRow(view, table, [first, last])
  const next = changeSheet(design, view.name, (s) => {
    const cells: SheetDesign["cells"] = {}
    for (const [cell, content] of Object.entries(s.cells)) {
      const at = parseCell(cell)
      const title = side === "before" && at.col === first && first + (cellAt(view, at.row, at.col)?.span?.[0] ?? 1) - 1 > last
      cells[at.col >= col && !title ? cellName(at.row, at.col + 1) : cell] = content
    }
    if (row && heading.trim()) cells[cellName(row, col)] = { parts: [textPart(heading.trim())] }
    const added = [...s.added.map((a) => (a.col >= col ? { ...a, col: a.col + 1 } : a)), { col, likeNext: side === "before" }]
    const moved = lists.map((l) => withColumns(l, (c) => (c >= col ? c + 1 : c)))
    return { ...s, lists: moved, cells, added: added.toSorted((a, b) => a.col - b.col) }
  })
  return { design: next, cell: cellName(list?.row ?? row ?? 1, col) }
}

const withColumns = (list: ListDesign, to: (col: number) => number): ListDesign => {
  const { across } = list
  if (!across) return list
  const maybe = (col: number | null) => col && to(col)
  return { ...list, across: { col: to(across.col), lastCol: to(across.lastCol), headCol: maybe(across.headCol), footCol: maybe(across.footCol) } }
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
    const lists = s.lists.map((l) => withColumns(l, (c) => (c > col ? c - 1 : c)))
    return { ...s, lists, cells, added: s.added.filter((a) => a.col !== col).map((a) => (a.col > col ? { ...a, col: a.col - 1 } : a)) }
  })
}

/** The same for designs whose sheets have the same columns. */
export const columnsKey = (design: Design): string => JSON.stringify(design.sheets.filter((s) => s.added.length > 0).map((s) => [s.name, s.added]))

/** Gives a list other rows. What was in its row moves along, unless it grows to the right and only has more or fewer. */
export function setListRows(design: Design, sheet: string, before: number, row: number, lastRow: number): Design {
  return changeSheet(design, sheet, (s) => {
    const right = s.lists.some((l) => l.row === before && l.across)
    const cells: SheetDesign["cells"] = {}
    for (const [cell, content] of Object.entries(s.cells)) {
      const at = parseCell(cell)
      if (right || at.row !== before) cells[cell] ??= content?.ofList === before ? { ...content, ofList: row } : content
      else cells[cellName(row, at.col)] = content
    }
    return { ...s, cells, lists: s.lists.map((l) => (l.row === before ? { ...l, row, lastRow: Math.max(row, lastRow) } : l)) }
  })
}

/** Gives a list that grows to the right other columns. What was in its column moves along. */
export function setListColumns(design: Design, sheet: string, row: number, next: Partial<Across>): Design {
  return changeSheet(design, sheet, (s) => {
    const list = s.lists.find((l) => l.row === row)
    if (!list?.across) return s
    const across = { ...list.across, ...next }
    across.lastCol = Math.max(across.col, across.lastCol)
    // They stand before and after the entries.
    if (across.headCol && across.headCol >= across.col) across.headCol = null
    if (across.footCol && across.footCol <= across.lastCol) across.footCol = null
    const cells: SheetDesign["cells"] = {}
    for (const [cell, content] of Object.entries(s.cells)) {
      const at = parseCell(cell)
      if (zoneIn(list, at.row, at.col) === "list") cells[cellName(at.row, across.col)] = content
      else cells[cell] ??= content
    }
    return { ...s, cells, lists: s.lists.map((l) => (l === list ? { ...l, across } : l)) }
  })
}

/** Changes the list in a row. */
export const setList = (design: Design, sheet: string, row: number, change: Partial<ListDesign>): Design =>
  changeSheet(design, sheet, (s) => ({ ...s, lists: s.lists.map((l) => (l.row === row ? { ...l, ...change } : l)) }))

/**
 * Groups the list in a row by a question, or not at all. A heading the file already has above the first
 * entry is filled in the way it is written there: "(क) सिँचाइ" becomes "(letter) name".
 */
export function setGroup(design: Design, view: SheetView, tables: readonly Layout[], row: number, by: string | null): Design {
  const { lists, cells } = sheetIn(design, view.name)
  const list = lists.find((l) => l.row === row)
  if (!list) return design
  if (!by) return setList(design, view.name, row, { group: null })
  if (list.group) return setList(design, view.name, row, { group: { ...list.group, by } })
  if (list.across) return setList(design, view.name, row, { group: { by, headRow: null, footRow: null } })
  const table = tableOf(lists, tables, list)
  const headRow = table?.headRow && table.headRow < row ? table.headRow : null
  const next = setList(design, view.name, row, { group: { by, headRow, footRow: null } })
  const written = view.rows.find((r) => r.row === headRow)?.cells.find((c) => c.text.trim() && !c.formula)
  if (!headRow || !written || Object.keys(cells).some((c) => parseCell(c).row === headRow && !hasOnlyFields(cells[c]))) return next
  // "A farmer" begins with a word, "A. Farmers" with a letter.
  const [, open, letter, close] = /^(\s*\(?)([\u0915-\u0939]|[A-Z](?=[).:-]))(\)?[\s.:)-]*)/u.exec(written.text) ?? []
  // A letter on its own, not the first one of a word.
  const parts = letter && close ? [...(open ? [textPart(open)] : []), autoPart(letter < "a" ? "groupLatin" : "groupLetter"), textPart(close), fieldPart(by)] : [fieldPart(by)]
  return setCell(next, view.name, cellName(headRow, written.col), { parts })
}

/** What a row is about, by the words beside its entries: those closest to them. */
export function titleBeside(view: SheetView, row: number, col: number): string {
  const covering = view.rows.filter((r) => r.row <= row).flatMap((r) => r.cells.filter((c) => row < r.row + (c.span?.[1] ?? 1) && c.col + (c.span?.[0] ?? 1) <= col))
  const words = covering.filter((c) => /\p{L}/u.test(c.text)).toSorted((a, b) => a.col - b.col)
  return words.at(-1)?.text.trim().replace(/\s+/g, " ") ?? ""
}

// ---- Fields that people write into in an Excel file. They are found on the Rust side (src-tauri/src/report/blanks.rs). ----

export const isField = (part: Part) => part.kind === "blank"

/** Words with a field between them, and nothing of the submissions. */
export const hasOnlyFields = (content: CellContent | undefined): boolean => !!content && content.parts.some(isField) && content.parts.every((p) => isField(p) || p.kind === "text")

const letters = (text: string) => text.toLocaleLowerCase().replace(/[^\p{L}\p{M}\p{N}]/gu, "")
const isAlike = (a: string, b: string) => letters(a) !== "" && letters(a) === letters(b)

export type FieldPlace = { sheet: string; cell: string }
export type SheetField = {
  name: string
  /** Its cells, each once; none when only the file's name has it. */
  places: FieldPlace[]
  /** The words around it in the first of them. */
  before: string
  after: string
}

/** The fields of a design in the order of the file. All with one name are one: they have the same text. */
export function sheetFields({ sheets, fileName }: Design, order: readonly string[] = []): SheetField[] {
  const found = new Map<string, SheetField>()
  const add = (parts: readonly Part[], place?: FieldPlace) => {
    const words = (some: readonly Part[]) => some.map((p) => (p.kind === "text" ? p.text : "…")).join("")
    parts.forEach((p, i) => {
      if (p.kind !== "blank") return
      const field = found.get(p.name)
      if (!field) found.set(p.name, { name: p.name, places: place ? [place] : [], before: words(parts.slice(0, i)), after: words(parts.slice(i + 1)) })
      else if (place && !field.places.some((x) => x.sheet === place.sheet && x.cell === place.cell)) field.places.push(place)
    })
  }
  const at = (name: string) => (order.includes(name) ? order.indexOf(name) : order.length)
  for (const s of sheets.toSorted((a, b) => at(a.name) - at(b.name))) {
    for (const cell of Object.keys(s.cells).toSorted(byPlace)) add(s.cells[cell]?.parts ?? [], { sheet: s.name, cell })
  }
  add(fileName)
  return [...found.values()]
}

const isLeft = ({ blanks }: Design, name: string) => blanks.without.includes(name)

/** Nobody wrote into it yet, nor said that it stays empty. */
export const isUnwritten = (design: Design, name: string) => !design.blanks.written[name]?.trim() && !isLeft(design, name)

/** Writes a field. In all its cells it is the same. */
export const writeField = (design: Design, name: string, text: string): Design => ({ ...design, blanks: { ...design.blanks, written: { ...design.blanks.written, [name]: text } } })

/** Leaves a field empty in the file, or not. What was written into it is kept. */
export function leaveField(design: Design, name: string, on: boolean): Design {
  const others = design.blanks.without.filter((n) => n !== name)
  return { ...design, blanks: { ...design.blanks, without: on ? [...others, name] : others } }
}

/** Where a field is given another name: in one cell, in the name of the file or everywhere. */
export type Where = FieldPlace | "fileName" | "everywhere"

/** Another name for a field. When others have that name already, it gets their text, unless they have none. */
export function renameField(design: Design, from: string, to: string, where: Where = "everywhere"): Design {
  const known = new Set(sheetFields(design).map((f) => f.name))
  if (!to || to === from || !known.has(from)) return design
  const here = (sheet: string, cell: string) => where === "everywhere" || (where !== "fileName" && where.sheet === sheet && where.cell === cell)
  // One that now has the text of another field keeps what it was, so people can tell later.
  const renamed = (was = known.has(to) && !namedByApp.test(from) ? from : to): Part => (was === to ? blankPart(to) : { kind: "blank", name: to, was })
  const parts = (list: Part[]) => (list.some((p) => p.kind === "blank" && p.name === from) ? list.map((p) => (p.kind === "blank" && p.name === from ? renamed(p.was) : p)) : list)
  const { written, without } = design.blanks
  const next: Design = {
    ...design,
    fileName: where === "everywhere" || where === "fileName" ? parts(design.fileName) : design.fileName,
    sheets: design.sheets.map((s) => ({ ...s, cells: Object.fromEntries(Object.entries(s.cells).map(([cell, c]) => [cell, c && here(s.name, cell) ? { ...c, parts: parts(c.parts) } : c])) })),
    blanks: {
      ...design.blanks,
      written: { ...written, ...(!written[to]?.trim() && written[from] ? { [to]: written[from] } : {}) },
      without: !known.has(to) && without.includes(from) ? [...without, to] : without,
    },
  }
  return sheetFields(next).some((f) => f.name === from) ? next : forgetField(next, from)
}

/** A name that nobody chose says nothing later. */
const namedByApp = /^(Cell [A-Z]+\d+|Field)( \d+)?$/

/** A field that has the place of another one: `was`. Without a cell it is in the name of the file. */
export type Replaced = { name: string; was: string; place: FieldPlace | null; index: number }

/** The fields that were given the text of another one, piece by piece. */
export function replacedFields(design: Design, views: readonly SheetView[]): Replaced[] {
  const cells = design.sheets.flatMap((s) => Object.entries(s.cells).map(([cell, c]) => ({ sheet: s.name, cell, parts: c?.parts ?? [] })))
  const all = [...cells.flatMap((c) => c.parts), ...design.fileName].flatMap((p) => (p.kind === "blank" ? [p.name] : []))
  const isShared = (name: string) => all.indexOf(name) !== all.lastIndexOf(name)
  const at = (parts: readonly Part[], place: FieldPlace | null, inFile: readonly (string | undefined)[] = []) =>
    parts.flatMap((p, index) => {
      if (p.kind !== "blank") return []
      const was = p.was ?? (isShared(p.name) ? inFile[index] : undefined)
      return was && was !== p.name ? [{ name: p.name, was, place, index }] : []
    })
  return [
    ...cells.flatMap(({ sheet, cell, parts }) => {
      const view = parts.some(isField) && views.find((v) => v.name === sheet)
      return at(parts, { sheet, cell }, view ? namesInFile(parts, markedCell(view, cell, design.blanks.marks)) : [])
    }),
    ...at(design.fileName, null),
  ]
}

/**
 * What the fields of a cell are called in the file, for reports in which `was` was not kept yet.
 * Nothing when some were taken out or replaced: it could be any of them.
 */
function namesInFile(parts: readonly Part[], marked: MarkedCell | null): (string | undefined)[] {
  const names = (some: readonly Part[]) => some.flatMap((p) => (p.kind === "blank" ? [p.was ?? p.name] : []))
  const own = names(parts)
  const left: (string | undefined)[] = names(marked?.parts ?? [])
  if (own.length !== left.length || !parts.every((p) => isField(p) || p.kind === "text")) return []
  // Those that still have their name, first the ones that did not move either.
  const found = own.map((name, i) => {
    if (left[i] !== name) return undefined
    left[i] = undefined
    return name
  })
  own.forEach((name, i) => {
    const at = found[i] ? -1 : left.indexOf(name)
    if (at < 0) return
    found[i] = name
    left[at] = undefined
  })
  const others = left.filter((name) => name !== undefined)
  const inFile = found.map((name) => name ?? others.shift())
  return parts.map((p) => (isField(p) ? inFile.shift() : undefined))
}

/** Makes a field again what it was before it got the text of another one, which stays where it is used. */
export function changeBack(design: Design, { name, was, place, index }: Replaced): Design {
  const now = place ? (sheetIn(design, place.sheet).cells[place.cell]?.parts ?? []) : design.fileName
  const part = now[index]
  if (part?.kind !== "blank" || part.name !== name) return design
  const parts = now.map((p, i) => (i === index ? blankPart(was) : p))
  const put = (d: Design): Design => (place ? setParts(d, place.sheet, place.cell, parts) : { ...d, fileName: parts })
  const next = put(design)
  // Nothing else has this name any more: its text comes along.
  return sheetFields(next).some((f) => f.name === name) ? next : put(renameField(design, name, was, place ?? "fileName"))
}

/** What was written into a field that is no longer there. */
function forgetField(design: Design, name: string): Design {
  const { [name]: _, ...written } = design.blanks.written
  return { ...design, blanks: { ...design.blanks, written, without: design.blanks.without.filter((n) => n !== name) } }
}

/** Something in brackets that nobody has to write, such as a remark: the file keeps it as it is. */
export function noField(design: Design, name: string): Design {
  const [open, close] = design.blanks.marks
  const parts = (list: Part[]) => (list.some((p) => p.kind === "blank" && p.name === name) ? list.map((p) => (p.kind === "blank" && p.name === name ? textPart(`${open}${p.was ?? name}${close}`) : p)) : list)
  const cells = (s: SheetDesign) =>
    Object.fromEntries(
      Object.entries(s.cells).flatMap(([cell, c]) => {
        const next = c && { ...c, parts: parts(c.parts) }
        // Without anything to fill in, the cell stays as it is in the file.
        return c && hasOnlyFields(c) && next?.parts.every((p) => p.kind === "text") ? [] : [[cell, next] as const]
      }),
    )
  return forgetField({ ...design, sheets: design.sheets.map((s) => ({ ...s, cells: cells(s) })), fileName: design.fileName.filter((p) => !(p.kind === "blank" && p.name === name)) }, name)
}

/** Gives every cell of a field one of its own, with the text it has now: three people who sign are not the same one. */
export function splitField(design: Design, views: readonly SheetView[], name: string): Design {
  const places = sheetFields(design, views.map((v) => v.name)).find((f) => f.name === name)?.places ?? []
  if (places.length < 2) return design
  const titles = places.map(({ sheet, cell }) => {
    const view = views.find((v) => v.name === sheet)
    return view ? titleOf(design, view, cell) : ""
  })
  let next = design
  places.forEach((place, i) => {
    const title = titles[i]
    const wanted = title && titles.filter((t) => t === title).length === 1 ? `${name} – ${title}` : `${name} ${i + 1}`
    const own = freeName(next, wanted)
    // The text moves with the last one, so all have it.
    next = renameField(next, name, own, place)
    if (i === 0) next = renameField(next, name, own, "fileName")
  })
  return next
}

/** A name that no field has yet. */
export function freeName(design: Design, wanted: string): string {
  const taken = new Set(sheetFields(design).map((f) => f.name))
  const name = wanted.trim() || "Field"
  for (let n = 1; ; n++) {
    const next = n === 1 ? name : `${name} ${n}`
    if (!taken.has(next)) return next
  }
}

/** The words that say what a cell is for: right before it in its row, or above it. */
export function titleOf(design: Design, view: SheetView, cell: string): string {
  const sheet = sheetIn(design, view.name)
  const { row, col } = parseCell(cell)
  const cells = view.rows.filter((r) => r.row <= row && r.row >= row - TITLE_ROWS).flatMap((r) => r.cells.map((c) => ({ ...c, row: r.row, last: c.col + (c.span?.[0] ?? 1) - 1 })))
  const words = cells.filter((c) => /\p{L}/u.test(c.text) && !c.formula && !sheet.cells[cellName(c.row, c.col)] && !hasMarks(c.text, design.blanks.marks))
  // Beside an entry of a list is another answer.
  const before = zoneOf(sheet.lists, row, col) === "fixed" && words.find((c) => c.row === row && c.last === col - 1)
  // A line over most of the sheet is about all of it.
  const above = words.filter((c) => c.row < row && c.col <= col && c.last >= col && (c.last - c.col + 1) * 2 <= view.columns.length).at(-1)
  return ((before || above)?.text ?? "").trim().replace(/\s+/g, " ").replace(/[\s:：ः.…_-]+$/u, "")
}

/**
 * Makes a field of a cell that has none in the file. "Place: Town" becomes "Place: " and a field named Place
 * that has "Town" in it already; any other text can be written anew as a whole.
 */
export function makeField(design: Design, view: SheetView, cell: string): Design {
  const sheet = sheetIn(design, view.name)
  const parts = sheet.cells[cell]?.parts ?? []
  const { row, col } = parseCell(cell)
  const there = cellAt(view, row, col)
  const title = titleOf(design, view, cell)
  if (parts.length > 0 || zoneOf(sheet.lists, row, col) !== "fixed" || !there || there.formula || !there.text.trim()) {
    const spaced = parts.length > 0 && parts.at(-1)?.kind !== "text" ? [...parts, textPart(" ")] : parts
    return setParts(design, view.name, cell, [...spaced, blankPart(freeName(design, title || `Cell ${cell}`))])
  }
  const [, label = "", colon = "", value = ""] = /^([^:：]*\p{L}[^:：]*)([:：]\s*|ः\s+)(.*)$/su.exec(there.text) ?? []
  const name = freeName(design, label.trim().replace(/\s+/g, " ") || title || `Cell ${cell}`)
  const next = setParts(design, view.name, cell, label ? [textPart(`${label}${colon.trimEnd()} `), blankPart(name)] : [blankPart(name)])
  // "Date: ........" has nothing in it yet.
  const text = (label ? value : there.text).replace(/^[\s.…_-]+$/u, "").trim()
  return text ? writeField(next, name, text) : next
}

/** The longest name of a field, as in report/blanks.rs. */
const LONGEST = 200

/** A text of the file cut at its marks, as report/blanks.rs does it: "Place: " and "[place]". */
export function markedIn(text: string, [open, close]: readonly [string, string]): { text: string; marked: boolean }[] {
  const pieces: { text: string; marked: boolean }[] = []
  if (!open || !close) return [{ text, marked: false }]
  const isName = (inside: string) => /\p{L}/u.test(inside) && [...inside.trim()].length <= LONGEST && !((open === "<" || open === close) && inside.trim() !== inside)
  let done = 0
  let at = 0
  for (;;) {
    const first = text.indexOf(open, at)
    const end = first < 0 ? -1 : text.indexOf(close, first + open.length)
    if (end < 0) break
    // The innermost of several: "[see [place]".
    const start = open === close ? first : Math.max(first, text.lastIndexOf(open, end - open.length))
    if (isName(text.slice(start + open.length, end))) {
      if (start > done) pieces.push({ text: text.slice(done, start), marked: false })
      done = end + close.length
      pieces.push({ text: text.slice(start, done), marked: true })
      at = done
    } else at = open === close ? end : end + close.length
  }
  if (done < text.length) pieces.push({ text: text.slice(done), marked: false })
  return pieces
}

/** Whether a text of the file has a field in it, going by these marks. */
export const hasMarks = (text: string, marks: readonly [string, string]): boolean => markedIn(text, marks).some((p) => p.marked)

/**
 * The cells of a sheet with something in marks that nothing was made of yet. Not the headings of a list,
 * which have units in brackets, nor its old entries, which are replaced.
 */
export function openMarks({ lists, cells }: SheetDesign, view: SheetView, tables: readonly Layout[], marks: readonly [string, string]): Set<string> {
  const headings = lists.flatMap((l) => tableOf(lists, tables, l) ?? [])
  const found = view.rows
    .filter((r) => !headings.some((t) => isBetween(r.row, ...t.header)))
    .flatMap((r) => r.cells.filter((c) => !c.formula && hasMarks(c.text, marks) && zoneOf(lists, r.row, c.col) !== "old").map((c) => cellName(r.row, c.col)))
  return new Set(found.filter((cell) => !cells[cell]))
}

/** A cell with something in marks, and the pieces it would be made of. */
export type MarkedCell = FieldPlace & { parts: Part[] }

/** Null when there is nothing in marks in it. */
export function markedCell(view: SheetView, cell: string, marks: readonly [string, string]): MarkedCell | null {
  const { row, col } = parseCell(cell)
  const there = cellAt(view, row, col)
  if (!there || there.formula || !hasMarks(there.text, marks)) return null
  const nameOf = (text: string) => text.slice(marks[0].length, -marks[1].length).trim().replace(/\s+/g, " ")
  return { sheet: view.name, cell, parts: markedIn(there.text, marks).map((p) => (p.marked ? blankPart(nameOf(p.text)) : textPart(p.text))) }
}

/** What is in marks on all sheets with nothing made of it yet: written once in the file, or by the answers of a list. */
export function marksLeft(design: Design, views: readonly SheetView[], tables: readonly (readonly Layout[])[]): { once: MarkedCell[]; answers: MarkedCell[] } {
  const all = views.flatMap((view, i) => {
    const sheet = sheetIn(design, view.name)
    return [...openMarks(sheet, view, tables[i] ?? [], design.blanks.marks)].flatMap((cell) => {
      const { row, col } = parseCell(cell)
      const marked = markedCell(view, cell, design.blanks.marks)
      return marked ? [{ marked, inList: zoneOf(sheet.lists, row, col) === "list" }] : []
    })
  })
  return { once: all.flatMap((m) => (m.inList ? [] : [m.marked])), answers: all.flatMap((m) => (m.inList ? [m.marked] : [])) }
}

/** Makes fields of what is in marks. A cell that something was made of already stays. */
export const addMarked = (design: Design, marked: readonly MarkedCell[]): Design =>
  marked.reduce((d, m) => (sheetIn(d, m.sheet).cells[m.cell] ? d : setParts(d, m.sheet, m.cell, m.parts)), design)

/** The names of the fields among some pieces, each once. */
export const blanksIn = (parts: readonly Part[]): string[] => [...new Set(parts.flatMap((p) => (p.kind === "blank" ? [p.name] : [])))]

/** "A3", "A3, B4 and “Costs” C5": the cells of a field. The sheet is said when it is another one than the first. */
export function placesText(places: readonly FieldPlace[]): string {
  const names = places.map(({ sheet, cell }) => (sheet === places[0]?.sheet ? cell : `“${sheet}” ${cell}`))
  if (names.length > 5) return `${names.slice(0, 4).join(", ")} and ${plural(names.length - 4, "more cell")}`
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`
}

export function keysIn(parts: readonly Part[]): string[] {
  return parts.flatMap((p) => (p.kind === "field" ? [p.key] : []))
}

/** Which cells of a sheet hold each question, from the top down. */
export function whereUsed(sheet: SheetDesign): Map<string, string[]> {
  const used = new Map<string, string[]>()
  for (const [cell, content] of Object.entries(sheet.cells).toSorted(([a], [b]) => parseCell(a).row - parseCell(b).row)) {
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

export type Rules = Pick<WordDesign, "filters" | "sort" | "newestPer">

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
        .map(([at, c]) => [at, { ...c, parts: parts(c?.parts ?? []) }] as const)
        .filter(([, c]) => c.parts.length > 0),
    )
  const own = (filters: Filter[]) => filters.filter((f) => !gone(f.key))
  const rules = (r: Rules): Rules => ({
    filters: own(r.filters),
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
      lists: s.lists.map((l) => ({ ...l, ...rules(l), group: l.group && gone(l.group.by) ? null : l.group })),
    })),
    word: word && {
      ...word,
      ...rules(word),
      blanks: contents(word.blanks),
      parts: Object.fromEntries(Object.entries(word.parts).flatMap(([id, p]) => (p && !gone(about(p)) ? [[id, { ...p, filters: own(p.filters) }]] : []))),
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
  const design = word.parts[id] ?? { each: { kind: simple ? "written" : "asIs" }, filters: [], mostFirst: false, atMost: null }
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
  const design = { filters: [], mostFirst: false, atMost: photos && !part?.rows ? (part?.copies ?? null) : null }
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
  const written = part.kind === "text" || part.kind === "blank" ? part : { ...part, format: { ...part.format, ...format } }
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
