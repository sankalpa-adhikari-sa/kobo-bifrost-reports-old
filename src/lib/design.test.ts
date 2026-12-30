import { describe, expect, it } from "vitest"

import type { Ask } from "./bindings/Ask"
import type { Design } from "./bindings/Design"
import type { Filter } from "./bindings/Filter"
import type { Layout } from "./bindings/Layout"
import type { SheetView } from "./bindings/SheetView"
import type { WordView } from "./bindings/WordView"
import {
  addColumn,
  addList,
  around,
  autoPart,
  blankFormat,
  canStart,
  columnAt,
  columnsKey,
  columnZone,
  drop,
  dropInBlank,
  fieldPart,
  fileColumns,
  fileOf,
  headingRow,
  inTable,
  keptText,
  landing,
  listAcross,
  listAt,
  listTitle,
  listWith,
  moveCell,
  openTables,
  partDesign,
  pasteRows,
  placeOf,
  removeColumn,
  removeLink,
  removeList,
  roomFor,
  rowZone,
  setBlank,
  setCell,
  setGroup,
  setList,
  setListColumns,
  setListRows,
  setParts,
  setWord,
  sheetIn,
  splitAs,
  splitBy,
  startList,
  sumNames,
  tableTitle,
  textPart,
  titleBeside,
  unknownNames,
  whereInWord,
  whereUsed,
  wordOf,
  writeRows,
  writtenRows,
  zoneOf,
} from "./design"
import { cellName, clock, columnName, columnNumber, moment, parseCell } from "./format"
import type { Question } from "./questions"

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
const tables = [layout]
const empty: Design = { sheets: [], language: 0, split: { kind: "oneFile" }, fileName: [], links: [], word: null, blanks: { marks: ["[", "]"], written: {}, without: [] } }

const is = (key: string, value: string): Filter => ({ key, op: "is", value })

describe("cells", () => {
  it("names cells as Excel does", () => {
    expect([1, 26, 27, 702, 703].map(columnName)).toEqual(["A", "Z", "AA", "ZZ", "AAA"])
    expect(parseCell("AB12")).toEqual({ row: 12, col: 28 })
    expect(cellName(12, 28)).toBe("AB12")
    expect(["a", "AB", "12", ""].map(columnNumber)).toEqual([1, 28, Number.NaN, Number.NaN])
  })
})

describe("dropping", () => {
  it("makes the list when something lands on a heading or an old entry", () => {
    const sheet = sheetIn(empty, "List")
    expect(landing(sheet, view, tables, 4, 2)).toMatchObject({ cell: "B6", lists: [{ row: 6, lastRow: 9 }] })
    expect(landing(sheet, view, tables, 8, 4)).toMatchObject({ cell: "D6" })
  })

  it("leaves a cell outside the list where it is, and finds the start of a merged one", () => {
    expect(landing(sheetIn(empty, "List"), view, tables, 1, 3)).toEqual({ lists: [], cell: "A1" })
  })

  it("keeps a label that asks for the answer", () => {
    const { design, cell } = drop(empty, view, tables, { row: 2, col: 1 }, fieldPart("office"))
    expect(cell).toBe("A2")
    expect(sheetIn(design, "List").cells.A2?.parts).toEqual([textPart("Office: "), fieldPart("office")])
    expect(keptText("Farmers")).toBe("")
    expect(keptText("श्री ................")).toBe("श्री ")
  })

  it("trades places with a filled cell", () => {
    let design = drop(empty, view, tables, { row: 6, col: 1 }, fieldPart("a")).design
    design = drop(design, view, tables, { row: 6, col: 2 }, fieldPart("b")).design
    const moved = moveCell(design, view, tables, "A6", { row: 9, col: 2 })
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
    expect([8, 9, 10, 11, 12, 13, 14].map((r) => zoneOf([list], r, 1))).toEqual(["fixed", "head", "list", "old", "old", "foot", "fixed"])
  })

  it("takes its cells along to another row", () => {
    const design = drop(empty, view, tables, { row: 6, col: 2 }, fieldPart("b")).design
    const moved = sheetIn(setListRows(design, "List", 6, 7, 5), "List")
    expect(Object.keys(moved.cells)).toEqual(["B7"])
    expect(moved.lists).toMatchObject([{ row: 7, lastRow: 7 }])
  })
})

describe("several lists on a sheet", () => {
  // Under the first table there is another one with its own headings, and single cells between them.
  const two: Layout[] = [layout, { header: [13, 13], row: 14, lastRow: 15, headRow: null }]
  const setUp = () => {
    let design = drop(empty, view, two, { row: 5, col: 2 }, fieldPart("name")).design
    design = drop(design, view, two, { row: 13, col: 2 }, fieldPart("name")).design
    return drop(design, view, two, { row: 11, col: 2 }, autoPart("count")).design
  }
  const sheet = (design: Design) => sheetIn(design, "List")

  it("starts one for each table something lands on", () => {
    const { lists, cells } = sheet(setUp())
    expect(lists).toMatchObject([
      { row: 6, lastRow: 9 },
      { row: 14, lastRow: 15 },
    ])
    expect(Object.keys(cells)).toEqual(["B6", "B14", "B11"])
    // Its headings and old entries belong to the list that is there now.
    expect(landing(sheet(setUp()), view, two, 13, 1).cell).toBe("A14")
    expect(landing(sheet(setUp()), view, two, 15, 1).cell).toBe("A14")
    expect(landing(sheet(setUp()), view, two, 8, 1).cell).toBe("A6")
  })

  it("finds the list and the table around a cell", () => {
    const at = (row: number | null) => {
      const { list, table } = around(sheet(setUp()), two, row)
      return [list?.row, table?.header[0]]
    }
    expect([null, 1, 8, 10, 13, 40].map(at)).toEqual([
      [6, 4],
      [6, 4],
      [6, 4],
      [6, 4],
      [14, 13],
      [14, 13],
    ])
    // Two lists under the same headings: the second one has none of its own.
    const under = sheet(addList(addList(empty, "List", listAt(6)), "List", listAt(8)))
    expect(around(under, tables, 8)).toMatchObject({ list: { row: 8 }, table: null })
  })

  it("tells where another one can start", () => {
    const first = sheet(drop(empty, view, two, { row: 5, col: 2 }, fieldPart("name")).design)
    expect(openTables(first, two).map((t) => t.row)).toEqual([14])
    expect(openTables(sheet(setUp()), two)).toEqual([])
    expect([5, 6, 9, 10, 13, 14, 20].filter((row) => canStart(first, two, row))).toEqual([10, 20])
    // A single answer in the old entries means that no list is wanted there.
    expect(openTables(sheet(setCell(empty, "List", "B7", { parts: [textPart("x")] })), two).map((t) => t.row)).toEqual([14])
  })

  it("calls them what the file does", () => {
    const row = (n: number, ...texts: string[]) => ({ row: n, height: 20, cells: texts.map((text, i) => cell(i + 1, text)) })
    const titled = (...rows: SheetView["rows"]): SheetView => ({ ...view, rows })
    // A blank row between them, a line that asks for something, and the last row of the table before.
    const file = titled(row(1, "Suitable  farmers:"), row(2, "Date: ......"), row(4, "No", "Name"), row(11, "Total", "5"), row(12, "Not suitable"), row(13, "No", "Name"))
    expect(two.map((t) => tableTitle(file, t))).toEqual(["Suitable farmers", "Not suitable"])
    expect(two.map((t) => tableTitle(titled(row(3, "1"), row(12, "Total", "5")), t))).toEqual(["", ""])
    const { lists } = sheet(setUp())
    expect(lists.map((l) => listTitle(file, lists, two, l))).toEqual(["Suitable farmers", "Not suitable"])
    // One further down is not that table, and one to the right has its title above its own rows.
    expect(listTitle(file, [listAt(20)], two, listAt(20))).toBe("")
    expect(listTitle(file, [listAcross(13, 15, 2)], two, listAcross(13, 15, 2))).toBe("Not suitable")
    // Without titles beside it, only what stands right above it is about it.
    const signed = titled(row(20, "Signed by"), row(23, "Visits"), row(27, "Name"))
    expect([21, 22, 24].map((r) => listTitle(signed, [listAcross(r, r, 2)], two, listAcross(r, r, 2)))).toEqual(["Signed by", "", "Visits"])
    expect(listTitle(signed, [listAcross(25, 27, 2)], two, listAcross(25, 27, 2))).toBe("Visits")
  })

  it("keeps them apart", () => {
    const { lists } = sheet(setList(setUp(), "List", 14, { group: { by: "x", headRow: 12, footRow: null } }))
    expect(lists.map((l) => roomFor(lists, l))).toEqual([
      [1, 11],
      [10, 1_000_000],
    ])
  })

  it("changes one and leaves the other", () => {
    let design = setCell(setUp(), "List", "B11", { parts: [autoPart("count")], ofList: 14 })
    design = setList(design, "List", 14, { filters: [is("status", "no")] })
    design = setListRows(design, "List", 14, 16, 17)
    expect(sheet(design).lists).toMatchObject([
      { row: 6, lastRow: 9, filters: [] },
      { row: 16, lastRow: 17, filters: [is("status", "no")] },
    ])
    // What it is about follows the list, and stays when its content changes.
    design = setParts(design, "List", "B11", [textPart("Total "), autoPart("count")])
    expect(sheet(design).cells).toMatchObject({ B16: { parts: [{ key: "name" }] }, B11: { ofList: 16 } })
    expect(sheet(removeList(design, "List", 16))).toMatchObject({ lists: [{ row: 6 }], cells: { B6: { parts: [{ key: "name" }] }, B11: { parts: [textPart("Total "), autoPart("count")] } } })
    expect(sheet(removeList(design, "List", 16)).cells).not.toHaveProperty("B16")
    expect(sheet(removeList(design, "List", 16)).cells.B11).not.toHaveProperty("ofList")
  })
})

describe("a list that grows to the right", () => {
  // Titles in A and B, entries from C on over an old one in D, and the total in E.
  const file: SheetView = {
    ...view,
    rows: [
      { row: 1, height: 20, cells: [cell(1, "Visits", [5, 1])] },
      { row: 3, height: 20, cells: [cell(1, "Person", [1, 2]), cell(2, "Name"), cell(5, "Total")] },
      { row: 4, height: 20, cells: [cell(2, "Phone")] },
      { row: 5, height: 20, cells: [cell(1, "Where", [4, 1])] },
      { row: 6, height: 20, cells: [cell(1, "Village", [2, 1])] },
    ],
  }
  const right = listAcross(3, 6, 3, 4)
  const setUp = () => {
    let design = addList(empty, "List", right, { C3: { parts: [fieldPart("name")] } })
    design = addList(design, "List", listAt(10, 12), { B10: { parts: [fieldPart("name")] } })
    return drop(design, file, [], { row: 6, col: 1 }, fieldPart("village")).design
  }
  const sheet = (design: Design) => sheetIn(design, "List")

  it("knows what each cell turns into", () => {
    const { lists } = sheet(setUp())
    expect(["B3", "C3", "D4", "E3", "C2", "C7", "C10", "D11"].map((c) => zoneOf(lists, parseCell(c).row, parseCell(c).col))).toEqual(["fixed", "list", "old", "fixed", "fixed", "fixed", "list", "old"])
    expect([2, 3, 6, 7, 10, 11].map((r) => rowZone(lists, r))).toEqual(["fixed", "head", "head", "fixed", "list", "old"])
    expect([2, 3, 4, 5].map((c) => columnZone(right, c))).toEqual(["fixed", "list", "old", "fixed"])
    expect([listWith(lists, 4, 3)?.row, listWith(lists, 10, 3)?.row, listWith(lists, 4, 4)?.row]).toEqual([3, 10, undefined])
    expect(lists.map(placeOf)).toEqual(["column C, rows 3 to 6", "row 10"])
    expect([titleBeside(file, 4, 3), titleBeside(file, 6, 3)]).toEqual(["Phone", "Village"])
  })

  it("takes what lands on a title or an old entry, and leaves the total alone", () => {
    const at = (row: number, col: number) => landing(sheet(setUp()), file, [], row, col).cell
    expect([at(6, 1), at(4, 2), at(4, 4), at(4, 3), at(4, 5), at(5, 1), at(1, 2)]).toEqual(["C6", "C4", "C4", "C4", "E4", "A5", "A1"])
    expect(Object.keys(sheet(setUp()).cells)).toContain("C6")
  })

  it("moves its entries to another column, and has more or fewer rows", () => {
    let design = setListColumns(setUp(), "List", 3, { col: 5 })
    expect(sheet(design).lists[0]?.across).toEqual({ col: 5, lastCol: 5, headCol: null, footCol: null })
    expect(Object.keys(sheet(design).cells).toSorted()).toEqual(["B10", "E3", "E6"])
    design = setListRows(design, "List", 3, 4, 7)
    expect(sheet(design).lists[0]).toMatchObject({ row: 4, lastRow: 7 })
    expect(Object.keys(sheet(design).cells).toSorted()).toEqual(["B10", "E3", "E6"])
    // The other list is in the way after row 9.
    const { lists } = sheet(design)
    expect(lists.map((l) => roomFor(lists, l))).toEqual([
      [1, 9],
      [8, 1_000_000],
    ])
  })

  it("takes the place of one that grows down, with its conditions", () => {
    const before = setList(setUp(), "List", 10, { filters: [is("status", "no")], group: { by: "ward", headRow: 9, footRow: null } })
    const found = { lists: [listAcross(5, 14, 2)], cells: { B5: { parts: [fieldPart("x")] }, B11: { parts: [fieldPart("name")] } } }
    const [, list] = sheet(before).lists
    const after = sheet(startList(before, "List", found, 10, list))
    // The first list keeps its rows, so nothing goes into row 5.
    expect(after.lists).toMatchObject([{ row: 3 }, { row: 7, lastRow: 14, across: { col: 2 }, filters: [is("status", "no")], group: { by: "ward", headRow: null } }])
    expect(Object.keys(after.cells).toSorted()).toEqual(["B11", "C3", "C6"])
    // Without one to replace, not over another list.
    expect(startList(before, "List", found, 10)).toBe(before)
  })

  it("moves with an added column", () => {
    const added = addColumn(setUp(), file, [], { row: 10, col: 2 }, "after", "").design
    expect(sheet(added).lists[0]?.across).toMatchObject({ col: 4, lastCol: 5 })
    expect(Object.keys(sheet(added).cells).toSorted()).toEqual(["B10", "D3", "D6"])
    expect(sheet(removeColumn(added, file, 3))).toMatchObject({ lists: sheet(setUp()).lists, cells: sheet(setUp()).cells })
  })
})

describe("added columns", () => {
  const setUp = () => {
    let design = drop(empty, view, tables, { row: 1, col: 1 }, fieldPart("title")).design
    for (const [col, key] of ["no", "name", "kattha", "bigha"].entries()) design = drop(design, view, tables, { row: 6, col: col + 1 }, fieldPart(key)).design
    return design
  }
  const where = (design: Design) => Object.fromEntries([...whereUsed(sheetIn(design, "List"))].map(([key, cells]) => [key, cells.join()]))

  it("moves what comes after it, and has its heading beside the others", () => {
    const { design, cell } = addColumn(setUp(), view, tables, { row: 6, col: 2 }, "after", " Phone ")
    expect(cell).toBe("C6")
    expect(where(design)).toEqual({ title: "A1", no: "A6", name: "B6", kattha: "D6", bigha: "E6" })
    expect(sheetIn(design, "List")).toMatchObject({ added: [{ col: 3, likeNext: false }], cells: { C5: { parts: [textPart("Phone")] } } })
    expect(columnsKey(design)).not.toBe(columnsKey(setUp()))
  })

  it("leaves a title that begins there where it is", () => {
    const { design, cell } = addColumn(setUp(), view, tables, { row: 6, col: 1 }, "before", "Code")
    expect(cell).toBe("A6")
    expect(where(design)).toEqual({ title: "A1", no: "B6", name: "C6", kattha: "D6", bigha: "E6" })
  })

  it("keeps the numbers of several right, and takes one out again", () => {
    let design = addColumn(setUp(), view, tables, { row: 6, col: 4 }, "after", "Last").design
    design = addColumn(design, view, tables, { row: 6, col: 2 }, "after", "Phone").design
    expect(sheetIn(design, "List").added.map((a) => a.col)).toEqual([3, 6])
    const wider = { ...view, columns: [...view.columns, 100, 100], rows: view.rows.map((r) => (r.row === 1 ? { ...r, cells: [cell(1, "Farmers", [6, 1])] } : r)) }
    const without = removeColumn(design, wider, 3)
    expect(sheetIn(without, "List").added).toEqual([{ col: 5, likeNext: false }])
    expect(where(without)).toEqual(where(setUp()))
    expect(Object.keys(sheetIn(without, "List").cells)).not.toContain("C5")
  })

  it("stands beside all of a column that is merged over several", () => {
    const merged = { ...view, rows: [...view.rows, { row: 6, height: 20, cells: [cell(2, "", [2, 1])] }] }
    expect(columnAt(merged, listAt(6), 3)).toEqual([2, 3])
    expect(addColumn(setUp(), merged, tables, { row: 6, col: 2 }, "after", "").cell).toBe("D6")
    // "Land" goes over two columns, so it has no place for another heading.
    expect(headingRow({ ...view, rows: view.rows.filter((r) => r.row !== 5) }, { ...layout, header: [4, 4] }, [3, 3])).toBeNull()
  })
})

describe("groups", () => {
  const grouped = (heading: string) => {
    const file = { ...view, rows: [...view.rows, { row: 6, height: 20, cells: [cell(1, heading, [4, 1])] }] }
    const design = addList(empty, "List", listAt(7, 9))
    return sheetIn(setGroup(design, file, [{ ...layout, row: 7, headRow: 6 }], 7, "programme"), "List")
  }

  it("fills in the heading the file has", () => {
    const { lists, cells } = grouped("(क) सिँचाइ कार्यक्रम")
    expect(lists[0]?.group).toEqual({ by: "programme", headRow: 6, footRow: null })
    expect(cells.A6?.parts).toEqual([textPart("("), autoPart("groupLetter"), textPart(") "), fieldPart("programme")])
  })

  it("knows letters of both scripts", () => {
    expect(grouped("A. Irrigation").cells.A6?.parts).toEqual([autoPart("groupLatin"), textPart(". "), fieldPart("programme")])
    expect(grouped("(B) Seeds").cells.A6?.parts).toEqual([textPart("("), autoPart("groupLatin"), textPart(") "), fieldPart("programme")])
  })

  it("does not take the first letter of a word for a group letter", () => {
    expect(grouped("A farmer").cells.A6?.parts).toEqual([fieldPart("programme")])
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
  const design: Design = { ...empty, fileName: [textPart("Card")], sheets: [{ name: "List", lists: [], cells, added: [] }] }
  const names = new Set(["name", "place"])
  const named = splitAs(design, "perSubmission", names)
  expect(named).toMatchObject({ split: { kind: "perSubmission" }, fileName: [textPart("Card"), textPart(" "), fieldPart("name")] })
  expect(splitAs(named, "perSubmission", names).fileName).toEqual(named.fileName)
  expect(splitAs(named, "oneFile", names)).toMatchObject({ split: { kind: "oneFile" }, fileName: design.fileName })
})

it("removes what a linked form gave", () => {
  const link = { id: "l1", formUid: "f", formName: "F", thisKey: "a", otherKey: "a" }
  let design: Design = { ...empty, links: [link], split: { kind: "perValue", key: "l1:x" }, fileName: [fieldPart("l1:x"), textPart("!")] }
  design = drop(design, view, tables, { row: 6, col: 2 }, fieldPart("l1:x")).design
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

describe("Word files", () => {
  const blank = (id: string, name: string, part: string | null = null, picture = false) => ({ id, name, part, picture })
  const letter: WordView = {
    header: [],
    body: [],
    footer: [],
    pictures: [],
    width: 600,
    writing: { digits: "nepali", date: "bsFull", month: "bsMonth", year: "bsYear", money: "money", words: "words", and: " तथा " },
    blanks: [
      blank("मिति", "मिति"),
      blank("कुल लागत", "कुल लागत"),
      blank("कार्यक्रम|कार्यक्रम", "कार्यक्रम", "कार्यक्रम"),
      blank("कार्यक्रम|नाम|नाम", "नाम", "कार्यक्रम|नाम"),
      blank("कार्यक्रम|नाम|रकम", "रकम", "कार्यक्रम|नाम"),
      blank("picture|picture", "picture", "picture", true),
    ],
    parts: [
      { id: "कार्यक्रम", part: null, rows: false, copies: 5, nested: true },
      { id: "कार्यक्रम|नाम", part: "कार्यक्रम", rows: true, copies: 3, nested: false },
      { id: "picture", part: null, rows: false, copies: 4, nested: false },
    ],
  }
  const at = (id: string) => letter.blanks.find((b) => b.id === id) ?? blank("", "")
  const question = (key: string, kind: Question["field"]["kind"], repeat: string | null = null) => ({ key, label: key, field: { key, name: key, kind, repeat, choices: [] }, sample: "", formUid: "a" }) as unknown as Question
  const dropped = (id: string, q: Question, design = empty) => dropInBlank(design, letter, at(id), fieldPart(q.key), q)

  it("repeats a part once a question lands in it", () => {
    expect(partDesign(letter, wordOf(empty), "कार्यक्रम|नाम").each.kind).toBe("written")
    expect(partDesign(letter, wordOf(empty), "कार्यक्रम").each.kind).toBe("asIs")
    const row = dropped("कार्यक्रम|नाम|नाम", question("name", "text"))
    expect(row.repeated).toEqual({ each: { kind: "submission" }, filters: [], mostFirst: false, atMost: null })
    // The second question leaves it as it is.
    expect(dropped("कार्यक्रम|नाम|रकम", question("cost", "number"), row.design).repeated).toBeNull()
    expect(dropped("कार्यक्रम|नाम|नाम", question("crops/name", "text", "crops")).repeated?.each).toEqual({ kind: "entry", repeat: "crops" })
    expect(dropped("कार्यक्रम|कार्यक्रम", question("programme", "selectOne")).repeated).toMatchObject({ each: { kind: "value", key: "programme" }, mostFirst: true })
    expect(dropped("picture|picture", question("photo", "photo")).repeated).toMatchObject({ each: { kind: "submission" }, atMost: 4 })
    expect(dropped("मिति", question("day", "date")).repeated).toBeNull()
  })

  it("writes an answer the way the blank is named", () => {
    const format = (id: string, kind: Question["field"]["kind"], one = false) => blankFormat(letter, at(id), question("x", kind), one)
    expect(format("मिति", "date")).toEqual({ digits: "nepali", date: "bsFull", pick: "largest" })
    expect(format("कुल लागत", "number")).toEqual({ digits: "nepali", writeAs: "money", pick: "sum" })
    expect(format("कार्यक्रम|नाम|नाम", "text", true)).toEqual({ digits: "nepali" })
    expect(format("picture|picture", "photo")).toEqual({ photo: true })
    const elsewhere: WordView = { ...letter, writing: { digits: "asIs", date: "dayFirst", month: "month", year: "year", money: "moneyThousands", words: "wordsEnglish", and: " and " } }
    const english = (name: string, kind: Question["field"]["kind"]) => blankFormat(elsewhere, blank(name, name), question("x", kind), false)
    expect(english("start date", "date")).toEqual({ digits: "asIs", date: "dayFirst", pick: "smallest" })
    expect(english("Month", "date")).toMatchObject({ date: "month" })
    expect(english("Cost in words", "number")).toMatchObject({ writeAs: "wordsEnglish" })
    expect(english("Items", "text")).toEqual({ digits: "asIs", pick: "all", lastSeparator: " and " })
  })

  it("calculates with the blanks around", () => {
    expect(sumNames(letter, at("कार्यक्रम|नाम|रकम"))).toEqual(["नाम", "कार्यक्रम", "मिति", "कुल लागत"])
    expect(sumNames(letter, at("कुल लागत"))).toEqual(["मिति"])
    expect(unknownNames("[कुल लागत] * 50% - [ अग्रिम ]", ["कुल लागत"])).toEqual(["अग्रिम"])
  })

  it("asks for short things in one table for all files", () => {
    const ask = (path: string, more = {}) => ({ path, name: path.split("|").pop(), long: false, rows: [], photos: [], choices: [], ...more }) as unknown as Ask
    const asks = [ask("मिति"), ask("@1|लागत"), ask("@1|रोहवर"), ask("@1|कारण", { long: true }), ask("@2|लागत"), ask("@2|photo", { photos: [{}] })]
    expect(fileColumns(asks).map((c) => c.name)).toEqual(["लागत", "रोहवर"])
    expect(asks.filter((a) => !inTable(a)).map((a) => fileOf(a.path))).toEqual(["", "@1|", "@2|"])
  })

  it("keeps the rows people write", () => {
    const names = ["नाम", "पद"]
    const written = writeRows({ सुझाव: "x", "नाम@2|नाम": "old" }, "नाम@", names, [["राम", ""], ["", ""], ["सीता", "अधिकृत"]])
    expect(written).toEqual({ सुझाव: "x", "नाम@1|नाम": "राम", "नाम@3|नाम": "सीता", "नाम@3|पद": "अधिकृत" })
    expect(writtenRows(written, "नाम@", names)).toEqual([["राम", ""], ["", ""], ["सीता", "अधिकृत"]])
    expect(pasteRows([["", ""]], "राम\tअधिकृत\textra\r\nसीता\r\n", 0, 0, 2)).toEqual([["राम", "अधिकृत"], ["सीता", ""]])
    expect(pasteRows([["क", "ख"]], "ग\nघ", 0, 1, 2)).toEqual([["क", "ग"], ["", "घ"]])
  })

  it("forgets a linked form", () => {
    const mine = fieldPart("name", { otherwise: "l1:name" })
    const design = setBlank(setBlank(empty, "मिति", [fieldPart("l1:day")]), "कुल लागत", [mine])
    const linked = setWord({ ...design, links: [{ id: "l1", formUid: "b", formName: "B", thisKey: "id", otherKey: "id" }] }, {
      parts: {
        कार्यक्रम: { each: { kind: "value", key: "l1:x" }, filters: [], mostFirst: true, atMost: null },
        picture: { each: { kind: "submission" }, filters: [is("l1:x", "1"), is("name", "a")], mostFirst: false, atMost: null },
      },
      filters: [is("l1:x", "1")],
    })
    const word = wordOf(removeLink(linked, "l1"))
    expect([word.blanks, word.parts, word.filters]).toEqual([{ "कुल लागत": { parts: [fieldPart("name")] } }, { picture: { each: { kind: "submission" }, filters: [is("name", "a")], mostFirst: false, atMost: null } }, []])
    expect([...whereInWord(word)]).toEqual([["name", 1]])
    expect(setBlank(removeLink(linked, "l1"), "कुल लागत", []).word?.blanks).toEqual({})
  })
})
