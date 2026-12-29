// Changes to a design, each giving a new one. The rules of what a cell stands for match
// `build` on the Rust side (src-tauri/src/report/build.rs).
import type { Auto } from "./bindings/Auto"
import type { CellContent } from "./bindings/CellContent"
import type { Design } from "./bindings/Design"
import type { Format } from "./bindings/Format"
import type { Layout } from "./bindings/Layout"
import type { ListDesign } from "./bindings/ListDesign"
import type { Part } from "./bindings/Part"
import type { SheetDesign } from "./bindings/SheetDesign"
import type { SheetView } from "./bindings/SheetView"
import type { Split } from "./bindings/Split"
import { cellName, parseCell } from "./format"

export const plainFormat: Format = {
  writeAs: "auto",
  date: "excel",
  digits: "asIs",
  code: false,
  replace: {},
  picked: null,
  separator: null,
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
  groupLetter: { label: "Group letter", hint: "क, ख, ग… for the groups" },
  count: { label: "How many", hint: "The number of entries" },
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
  design.sheets.find((s) => s.name === name) ?? { name, list: null, cells: {} }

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
  const [, open, letter, close] = /^(\s*\(?)([\u0915-\u0939])(\)?[\s.:)-]*)/u.exec(written.text) ?? []
  // A letter on its own, not the first one of a word.
  const parts = letter && close ? [...(open ? [textPart(open)] : []), autoPart("groupLetter"), textPart(close), fieldPart(by)] : [fieldPart(by)]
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
  const used = design.sheets.flatMap((s) => Object.keys(s.cells).toSorted(byPlace).flatMap((c) => keysIn(s.cells[c]?.parts ?? [])))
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

/** Takes away a linked form and everything that used its answers. */
export function removeLink(design: Design, id: string): Design {
  const gone = (key: string | null | undefined) => !!key?.startsWith(`${id}:`)
  const parts = (list: Part[]) => list.filter((p) => !(p.kind === "field" && gone(p.key)))
  return {
    ...design,
    links: design.links.filter((l) => l.id !== id),
    fileName: parts(design.fileName),
    split: design.split.kind === "perValue" && gone(design.split.key) ? { kind: "oneFile" } : design.split,
    sheets: design.sheets.map((s) => ({
      ...s,
      cells: Object.fromEntries(
        Object.entries(s.cells)
          .map(([cell, c]) => [cell, { parts: parts(c.parts) }] as const)
          .filter(([, c]) => c.parts.length > 0),
      ),
      list: s.list && {
        ...s.list,
        filters: s.list.filters.filter((f) => !gone(f.key)),
        sort: s.list.sort.filter((x) => !gone(x.key)),
        newestPer: gone(s.list.newestPer) ? null : s.list.newestPer,
        group: s.list.group && gone(s.list.group.by) ? null : s.list.group,
      },
    })),
  }
}
