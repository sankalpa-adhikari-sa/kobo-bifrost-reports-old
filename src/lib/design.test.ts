import { describe, expect, it } from "vitest"

import type { Design } from "./bindings/Design"
import type { Layout } from "./bindings/Layout"
import type { SheetView } from "./bindings/SheetView"
import { autoPart, drop, fieldPart, keptText, landing, listAt, moveCell, removeLink, setGroup, setListRows, sheetIn, splitAs, splitBy, textPart, whereUsed, zoneOf } from "./design"
import { cellName, clock, columnName, moment, parseCell } from "./format"

const cell = (col: number, text: string, span?: [number, number]) => ({ col, text, style: 0, span })
const view: SheetView = {
  name: "List",
  hidden: false,
  columns: [40, 100, 100, 100],
  styles: [],
  totalRows: 12,
  pictures: [],
  rows: [
    { row: 1, height: 20, cells: [cell(1, "Farmers", [4, 1])] },
    { row: 2, height: 20, cells: [cell(1, "Office: ........")] },
    { row: 4, height: 20, cells: [cell(1, "No"), cell(2, "Name"), cell(3, "Land", [2, 1])] },
    { row: 5, height: 20, cells: [cell(3, "Kattha"), cell(4, "Bigha")] },
  ],
}
const layout: Layout = { header: [4, 5], row: 6, lastRow: 9, headRow: null }
const empty: Design = { sheets: [], language: 0, split: { kind: "oneFile" }, fileName: [], links: [] }

describe("cells", () => {
  it("names cells as Excel does", () => {
    expect([1, 26, 27, 702, 703].map(columnName)).toEqual(["A", "Z", "AA", "ZZ", "AAA"])
    expect(parseCell("AB12")).toEqual({ row: 12, col: 28 })
    expect(cellName(12, 28)).toBe("AB12")
  })
})

describe("dropping", () => {
  it("makes the list when something lands on a heading or an old entry", () => {
    const sheet = sheetIn(empty, "List")
    expect(landing(sheet, view, layout, 4, 2)).toMatchObject({ cell: "B6", list: { row: 6, lastRow: 9 } })
    expect(landing(sheet, view, layout, 8, 4)).toMatchObject({ cell: "D6" })
  })

  it("leaves a cell outside the list where it is, and finds the start of a merged one", () => {
    expect(landing(sheetIn(empty, "List"), view, layout, 1, 3)).toEqual({ list: null, cell: "A1" })
  })

  it("keeps a label that asks for the answer", () => {
    const { design, cell } = drop(empty, view, layout, { row: 2, col: 1 }, fieldPart("office"))
    expect(cell).toBe("A2")
    expect(sheetIn(design, "List").cells.A2?.parts).toEqual([textPart("Office: "), fieldPart("office")])
    expect(keptText("Farmers")).toBe("")
    expect(keptText("श्री ................")).toBe("श्री ")
  })

  it("trades places with a filled cell", () => {
    let design = drop(empty, view, layout, { row: 6, col: 1 }, fieldPart("a")).design
    design = drop(design, view, layout, { row: 6, col: 2 }, fieldPart("b")).design
    const moved = moveCell(design, view, layout, "A6", { row: 9, col: 2 })
    expect(moved.cell).toBe("B6")
    expect([...whereUsed(sheetIn(moved.design, "List"))]).toEqual([
      ["a", ["B6"]],
      ["b", ["A6"]],
    ])
  })
})

describe("the list", () => {
  it("knows what each row turns into", () => {
    const list = { ...listAt(10, 12), group: { by: "x", headRow: 9, footRow: 13 } }
    expect([8, 9, 10, 11, 12, 13, 14].map((r) => zoneOf(list, r))).toEqual(["fixed", "head", "list", "old", "old", "foot", "fixed"])
  })

  it("takes its cells along to another row", () => {
    const design = drop(empty, view, layout, { row: 6, col: 2 }, fieldPart("b")).design
    const moved = sheetIn(setListRows(design, "List", 7, 5), "List")
    expect(Object.keys(moved.cells)).toEqual(["B7"])
    expect(moved.list).toMatchObject({ row: 7, lastRow: 7 })
  })
})

describe("groups", () => {
  const grouped = (heading: string) => {
    const file = { ...view, rows: [...view.rows, { row: 6, height: 20, cells: [cell(1, heading, [4, 1])] }] }
    const design = setListRows(empty, "List", 7, 9)
    return sheetIn(setGroup(design, file, { ...layout, row: 7, headRow: 6 }, "programme"), "List")
  }

  it("fills in the heading the file has", () => {
    const { list, cells } = grouped("(क) सिँचाइ कार्यक्रम")
    expect(list?.group).toEqual({ by: "programme", headRow: 6, footRow: null })
    expect(cells.A6?.parts).toEqual([textPart("("), autoPart("groupLetter"), textPart(") "), fieldPart("programme")])
  })

  it("does not take the first letter of a word for a group letter", () => {
    expect(grouped("कार्यक्रम").cells.A6?.parts).toEqual([fieldPart("programme")])
  })
})

it("names the files after what they are split by", () => {
  const first = splitBy({ ...empty, fileName: [textPart("List")] }, "ward")
  expect(first.fileName).toEqual([textPart("List"), textPart(" "), fieldPart("ward")])
  expect(splitBy(first, "programme")).toMatchObject({ split: { key: "programme" }, fileName: [textPart("List"), textPart(" "), fieldPart("programme")] })
})

it("puts the person in the file names when every submission gets a file", () => {
  const cells = { C6: { parts: [fieldPart("place")] }, B6: { parts: [fieldPart("name")] }, A6: { parts: [fieldPart("count")] } }
  const design: Design = { ...empty, fileName: [textPart("Card")], sheets: [{ name: "List", list: null, cells }] }
  const names = new Set(["name", "place"])
  const named = splitAs(design, "perSubmission", names)
  expect(named).toMatchObject({ split: { kind: "perSubmission" }, fileName: [textPart("Card"), textPart(" "), fieldPart("name")] })
  expect(splitAs(named, "perSubmission", names).fileName).toEqual(named.fileName)
  expect(splitAs(named, "oneFile", names)).toMatchObject({ split: { kind: "oneFile" }, fileName: design.fileName })
})

it("removes what a linked form gave", () => {
  const link = { id: "l1", formUid: "f", formName: "F", thisKey: "a", otherKey: "a" }
  let design: Design = { ...empty, links: [link], split: { kind: "perValue", key: "l1:x" }, fileName: [fieldPart("l1:x"), textPart("!")] }
  design = drop(design, view, layout, { row: 6, col: 2 }, fieldPart("l1:x")).design
  const after = removeLink(design, "l1")
  expect(after).toMatchObject({ links: [], split: { kind: "oneFile" }, fileName: [textPart("!")] })
  expect(sheetIn(after, "List").cells).toEqual({})
})

it("says when something happened", () => {
  const now = new Date(2026, 11, 29, 15, 0)
  const iso = (d: Date) => d.toISOString()
  expect(moment(iso(new Date(2026, 11, 29, 9, 5)), now)).toBe(`today ${clock("09:05")}`)
  expect(moment(iso(new Date(2026, 11, 28, 23, 59)), now)).toBe(`yesterday ${clock("23:59")}`)
  expect(moment(iso(new Date(2026, 10, 2, 9, 5)), now)).toBe("2 Nov 2026")
  expect(moment(null, now)).toBe("")
})
