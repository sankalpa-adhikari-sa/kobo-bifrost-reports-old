import { describe, expect, it } from "vitest"

import type { Ask } from "./bindings/Ask"
import type { Design } from "./bindings/Design"
import type { Layout } from "./bindings/Layout"
import type { SheetView } from "./bindings/SheetView"
import type { WordView } from "./bindings/WordView"
import {
  addColumn,
  autoPart,
  blankFormat,
  columnAt,
  columnsKey,
  drop,
  dropInBlank,
  fieldPart,
  fileColumns,
  fileOf,
  headingRow,
  inTable,
  keptText,
  landing,
  listAt,
  moveCell,
  partDesign,
  pasteRows,
  removeColumn,
  removeLink,
  setBlank,
  setGroup,
  setListRows,
  setWord,
  sheetIn,
  splitAs,
  splitBy,
  sumNames,
  textPart,
  unknownNames,
  whereInWord,
  whereUsed,
  wordOf,
  writeRows,
  writtenRows,
  zoneOf,
} from "./design"
import { cellName, clock, columnName, moment, parseCell } from "./format"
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
const empty: Design = { sheets: [], language: 0, split: { kind: "oneFile" }, fileName: [], links: [], word: null }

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

describe("added columns", () => {
  const setUp = () => {
    let design = drop(empty, view, layout, { row: 1, col: 1 }, fieldPart("title")).design
    for (const [col, key] of ["no", "name", "kattha", "bigha"].entries()) design = drop(design, view, layout, { row: 6, col: col + 1 }, fieldPart(key)).design
    return design
  }
  const where = (design: Design) => Object.fromEntries([...whereUsed(sheetIn(design, "List"))].map(([key, cells]) => [key, cells.join()]))

  it("moves what comes after it, and has its heading beside the others", () => {
    const { design, cell } = addColumn(setUp(), view, layout, 2, "after", " Phone ")
    expect(cell).toBe("C6")
    expect(where(design)).toEqual({ title: "A1", no: "A6", name: "B6", kattha: "D6", bigha: "E6" })
    expect(sheetIn(design, "List")).toMatchObject({ added: [{ col: 3, likeNext: false }], cells: { C5: { parts: [textPart("Phone")] } } })
    expect(columnsKey(design)).not.toBe(columnsKey(setUp()))
  })

  it("leaves a title that begins there where it is", () => {
    const { design, cell } = addColumn(setUp(), view, layout, 1, "before", "Code")
    expect(cell).toBe("A6")
    expect(where(design)).toEqual({ title: "A1", no: "B6", name: "C6", kattha: "D6", bigha: "E6" })
  })

  it("keeps the numbers of several right, and takes one out again", () => {
    let design = addColumn(setUp(), view, layout, 4, "after", "Last").design
    design = addColumn(design, view, layout, 2, "after", "Phone").design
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
    expect(addColumn(setUp(), merged, layout, 2, "after", "").cell).toBe("D6")
    // "Land" goes over two columns, so it has no place for another heading.
    expect(headingRow({ ...view, rows: view.rows.filter((r) => r.row !== 5) }, { ...layout, header: [4, 4] }, [3, 3])).toBeNull()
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
  const design: Design = { ...empty, fileName: [textPart("Card")], sheets: [{ name: "List", list: null, cells, added: [] }] }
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
    expect(row.repeated).toEqual({ each: { kind: "submission" }, mostFirst: false, atMost: null })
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
      parts: { कार्यक्रम: { each: { kind: "value", key: "l1:x" }, mostFirst: true, atMost: null } },
      filters: [{ key: "l1:x", op: "is", value: "1" }],
    })
    const word = wordOf(removeLink(linked, "l1"))
    expect([word.blanks, word.parts, word.filters]).toEqual([{ "कुल लागत": { parts: [fieldPart("name")] } }, {}, []])
    expect([...whereInWord(word)]).toEqual([["name", 1]])
    expect(setBlank(removeLink(linked, "l1"), "कुल लागत", []).word?.blanks).toEqual({})
  })
})
