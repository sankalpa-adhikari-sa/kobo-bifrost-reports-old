// Fields that people write into in an Excel file.
import { describe, expect, it } from "vitest"

import type { Design } from "./bindings/Design"
import type { Layout } from "./bindings/Layout"
import type { Part } from "./bindings/Part"
import type { SheetView } from "./bindings/SheetView"
import {
  addMarked,
  blankPart,
  blanksIn,
  changeBack,
  drop,
  fieldPart,
  freeName,
  hasMarks,
  isUnwritten,
  leaveField,
  listAt,
  makeField,
  markedCell,
  markedIn,
  marksLeft,
  noField,
  openMarks,
  openTables,
  placesText,
  renameField,
  replacedFields,
  setCell,
  setGroup,
  setParts,
  sheetFields,
  sheetIn,
  splitField,
  startList,
  textPart,
  titleOf,
  withSuggested,
  writeField,
} from "./design"

const cell = (col: number, text: string, span?: [number, number]) => ({ col, text, style: 0, span })
const view: SheetView = {
  name: "List",
  hidden: false,
  columns: [40, 100, 100, 100],
  styles: [],
  totalRows: 14,
  pictures: [],
  rows: [
    { row: 1, height: 20, cells: [cell(1, "Year [year]", [4, 1])] },
    { row: 2, height: 20, cells: [cell(1, "Place: [place], on [day]", [4, 1])] },
    { row: 3, height: 20, cells: [cell(1, "Office: Hill Town"), cell(3, "Date: ........"), cell(4, "Made in May")] },
    { row: 5, height: 20, cells: [cell(1, "No"), cell(2, "Name"), cell(3, "Land")] },
    { row: 6, height: 20, cells: [cell(1, "A. [program]")] },
    { row: 7, height: 20, cells: [cell(1, "[no]"), cell(2, "[name]"), cell(3, "5")] },
    { row: 12, height: 20, cells: [cell(1, "Made by", [2, 1]), cell(3, "Approved by:", [2, 1])] },
    { row: 13, height: 20, cells: [cell(1, "[name, post]", [2, 1]), cell(3, "[name, post]", [2, 1])] },
    { row: 14, height: 20, cells: [cell(1, "Phone"), cell(2, "[phone]")] },
  ],
}
const tables: Layout[] = [{ header: [5, 5], row: 7, lastRow: 7, headRow: 6 }]
const parts = (...all: (string | Part)[]) => ({ parts: all.map((p) => (typeof p === "string" ? textPart(p) : p)) })
const [year, place, day, name, phone, program] = ["year", "place", "day", "name, post", "phone", "program"].map((n) => blankPart(n)) as [Part, Part, Part, Part, Part, Part]
const design: Design = {
  sheets: [
    { name: "Costs", lists: [], added: [], cells: { B2: parts("At ", place) } },
    {
      name: "List",
      lists: [],
      added: [],
      cells: { A13: parts(name), C13: parts(name), B14: parts(phone), A1: parts("Year ", year), A2: parts("Place: ", place, ", on ", day), A6: parts("A. ", program) },
    },
  ],
  language: 0,
  split: { kind: "oneFile" },
  fileName: [textPart("List "), day],
  links: [],
  word: null,
  blanks: { marks: ["[", "]"], written: { place: "Hill Town", "name, post": "Asha" }, without: ["year"] },
}
const order = ["List", "Costs"]
const names = (d: Design) => sheetFields(d, order).map((f) => f.name)
const inList = (d: Design, at: string) => sheetIn(d, "List").cells[at]?.parts

describe("fields", () => {
  it("are in the order of the file, each name once", () => {
    expect(names(design)).toEqual(["year", "place", "day", "program", "name, post", "phone"])
    const [, second, third] = sheetFields(design, order)
    expect(second).toEqual({ name: "place", places: [{ sheet: "List", cell: "A2" }, { sheet: "Costs", cell: "B2" }], before: "Place: ", after: ", on …" })
    expect(third).toMatchObject({ places: [{ cell: "A2" }], before: "Place: …, on ", after: "" })
    expect(sheetFields({ ...design, sheets: [] })).toEqual([{ name: "day", places: [], before: "List ", after: "" }])
  })

  it("are open until someone writes them or leaves them empty", () => {
    expect(names(design).filter((n) => isUnwritten(design, n))).toEqual(["day", "program", "phone"])
    const next = leaveField(leaveField(writeField(design, "day", " "), "phone", true), "year", false)
    expect(names(next).filter((n) => isUnwritten(next, n))).toEqual(["year", "day", "program"])
    expect(leaveField(design, "place", true).blanks.written.place).toBe("Hill Town")
  })

  it("say where they are", () => {
    const at = (...cells: string[]) => cells.map((cell) => ({ sheet: "List", cell }))
    expect(placesText(at("A1"))).toBe("A1")
    expect(placesText([...at("A1", "B2"), { sheet: "Costs", cell: "C3" }])).toBe("A1, B2 and “Costs” C3")
    expect(placesText(at("A1", "A2", "A3", "A4", "A5", "A6"))).toBe("A1, A2, A3, A4 and 2 more cells")
  })

  it("have the same text once they have the same name", () => {
    const same = renameField(design, "day", "place")
    expect(names(same)).toEqual(["year", "place", "program", "name, post", "phone"])
    expect(same.fileName).toEqual([textPart("List "), { ...place, was: "day" }])
    expect(same.blanks.written).toEqual(design.blanks.written)
    // The other way round the text goes along, and nothing of the old name stays.
    expect(renameField(design, "place", "day").blanks.written).toEqual({ day: "Hill Town", "name, post": "Asha" })
    expect(renameField(design, "year", "fiscal year").blanks.without).toEqual(["fiscal year"])
    expect(renameField(design, "place", "place")).toBe(design)
    expect(renameField(design, "none", "place")).toBe(design)
  })

  it("take another name in one cell only", () => {
    const next = renameField(design, "place", "town", { sheet: "Costs", cell: "B2" })
    expect(inList(next, "A2")).toContainEqual(place)
    expect(next.blanks.written).toMatchObject({ place: "Hill Town", town: "Hill Town" })
    expect(renameField(design, "day", "today", "fileName").fileName).toEqual([textPart("List "), blankPart("today")])
  })

  it("remember what they were before they got the text of another one", () => {
    const at = { sheet: "List", cell: "A2" }
    const same = renameField(renameField(design, "day", "phone", at), "phone", "mobile")
    expect(inList(same, "A2")?.at(-1)).toEqual({ kind: "blank", name: "mobile", was: "day" })
    // The one that gave its text was only called something else.
    expect(inList(same, "B14")).toEqual([blankPart("mobile")])
    const change = { name: "mobile", was: "day", place: at, index: 3 }
    expect(replacedFields(same, [])).toEqual([change])
    // Its own cell is still called "phone" in the file.
    expect(replacedFields(same, [view])).toEqual([{ name: "mobile", was: "phone", place: { sheet: "List", cell: "B14" }, index: 0 }, change])
    const back = changeBack(writeField(same, "mobile", "98"), change)
    expect([inList(back, "A2"), back.blanks.written.day, back.blanks.written.mobile]).toEqual([inList(design, "A2"), undefined, "98"])
    // Changed once more it is still the first one, and under its old name nothing is left to tell.
    expect(inList(renameField(same, "mobile", "place", at), "A2")).toEqual([textPart("Place: "), place, textPart(", on "), { ...place, was: "day" }])
    expect(replacedFields(renameField(same, "mobile", "day", at), [view])).toEqual([])
    // Names from the app say nothing.
    const own = renameField(setParts(design, "List", "D3", [blankPart("Cell D3")]), "Cell D3", "day", { sheet: "List", cell: "D3" })
    expect(inList(own, "D3")).toEqual([day])
  })

  it("take their text along when nothing else has their name", () => {
    const at = { sheet: "List", cell: "B14" }
    const same = setParts(renameField(design, "phone", "day", at), "List", "A2", [textPart("-")])
    const last = writeField({ ...same, fileName: [] }, "day", "98")
    const back = changeBack(last, { name: "day", was: "phone", place: at, index: 0 })
    expect([inList(back, "B14"), back.blanks.written.phone, "day" in back.blanks.written]).toEqual([[phone], "98", false])
    expect(changeBack(last, { name: "day", was: "phone", place: at, index: 4 })).toBe(last)
  })

  it("are told from the file where that was not kept, unless it could be several", () => {
    const old = (...all: (string | Part)[]) => replacedFields(setCell(design, "List", "A2", parts(...all)), [view]).map((r) => [r.index, r.was])
    expect(old("Place: ", place, ", on ", day)).toEqual([])
    expect(old("Place: ", place, ", on ", phone)).toEqual([[3, "day"]])
    expect(old("On ", day, " at ", phone)).toEqual([[3, "place"]])
    expect(old("Place: ", place, ", on ", place)).toEqual([[3, "day"]])
    // Only another name, one that was taken out, and an answer in its place.
    expect(old("Place: ", place, ", on ", blankPart("date"))).toEqual([])
    expect(old("On ", phone)).toEqual([])
    expect(old("Place: ", fieldPart("a"), ", on ", phone)).toEqual([])
  })

  it("can be written cell by cell", () => {
    const next = splitField(design, [view], "name, post")
    expect(names(next)).toEqual(["year", "place", "day", "program", "name, post – Made by", "name, post – Approved by", "phone"])
    expect(next.blanks.written).toEqual({ place: "Hill Town", "name, post – Made by": "Asha", "name, post – Approved by": "Asha" })
    expect(names(splitField(design, [view], "place"))).toEqual(["year", "place 1", "day", "program", "name, post", "phone", "place 2"])
    expect(splitField(design, [view], "phone")).toBe(design)
  })

  it("can turn out to be none", () => {
    const next = noField(design, "place")
    expect(inList(next, "A2")).toEqual([textPart("Place: "), textPart("[place]"), textPart(", on "), day])
    expect([Object.keys(sheetIn(next, "Costs").cells), next.blanks.written]).toEqual([[], { "name, post": "Asha" }])
    expect(noField(design, "day").fileName).toEqual([textPart("List ")])
    expect(inList(noField(next, "day"), "A2")).toBeUndefined()
  })

  it("are recognised by their marks", () => {
    expect([hasMarks("At [place]", ["[", "]"]), hasMarks("[ ] yes", ["[", "]"]), hasMarks("] [a", ["[", "]"]), hasMarks("At %place%", ["%", "%"])]).toEqual([true, false, false, true])
    expect(freeName(design, "place")).toBe("place 2")
    expect(freeName(design, "town")).toBe("town")
  })
})

describe("marks in the file", () => {
  // The same texts as in report/blanks.rs, which has to agree.
  const shown = (text: string, open = "[", close = "]") => markedIn(text, [open, close]).map((p) => (p.marked ? `|${p.text.slice(open.length, -close.length)}|` : p.text)).join("")

  it("are found where the app finds its fields", () => {
    expect(shown("आ.ब.[आर्थिक वर्ष]")).toBe("आ.ब.|आर्थिक वर्ष|")
    expect(shown("(क) [code] [name]  (of [day])")).toBe("(क) |code| |name|  (of |day|)")
    expect(shown("[see [two words]]")).toBe("[see |two words|]")
    for (const text of ["", "no field", "[ ] yes", "[1]", "[open", "shut]", "[]"]) expect(shown(text)).toBe(text)
    expect(shown("[ ] yes [place]")).toBe("[ ] yes |place|")
    expect(shown("At {{place}} on {day}", "{{", "}}")).toBe("At |place| on {day}")
    expect(shown("At %place% on %day%", "%", "%")).toBe("At |place| on |day|")
    expect(shown("5 % of %place%", "%", "%")).toBe("5 % of |place|")
    expect(shown("<place>: <18 and >60", "<", ">")).toBe("|place|: <18 and >60")
    expect(shown("At place", "", "")).toBe("At place")
  })

  it("stand out until something is made of them, but not in headings or old entries", () => {
    const marked: SheetView = {
      ...view,
      rows: [
        { row: 1, height: 20, cells: [cell(1, "Year [year]")] },
        { row: 2, height: 20, cells: [cell(1, "Place: [place]"), { ...cell(2, "[x]"), formula: true }] },
        { row: 5, height: 20, cells: [cell(1, "No"), cell(3, "Land [ha]")] },
        { row: 7, height: 20, cells: [cell(1, "[no]"), cell(2, "[name]")] },
        { row: 8, height: 20, cells: [cell(2, "[name]")] },
      ],
    }
    const sheet = { name: "List", lists: [listAt(7, 8)], added: [], cells: { A2: parts(place), A7: parts("1") } }
    expect([...openMarks(sheet, marked, tables, ["[", "]"])]).toEqual(["A1", "B7"])
    expect([...openMarks(sheet, marked, tables, ["{", "}"])]).toEqual([])
    const before = { ...design, sheets: [sheet] }
    const left = marksLeft(before, [marked], [tables])
    expect([left.once.map((m) => m.cell), left.answers.map((m) => m.cell)]).toEqual([["A1"], ["B7"]])
    const after = addMarked(before, left.once)
    expect(inList(after, "A1")).toEqual([textPart("Year "), year])
    expect([names(before), names(after)]).toEqual([["place", "day"], ["year", "place", "day"]])
    expect(marksLeft(after, [marked], [tables]).once).toEqual([])
  })

  it("name a field as the app does, and what is set up stays", () => {
    const own: SheetView = { ...view, rows: [{ row: 1, height: 20, cells: [cell(1, "At [ the\n place ] on [day], [day]")] }] }
    const marked = markedCell(own, "A1", ["[", "]"])
    expect(blanksIn(marked?.parts ?? [])).toEqual(["the place", "day"])
    expect(markedCell(view, "A5", ["[", "]"])).toBeNull()
    expect(addMarked(design, [{ sheet: "List", cell: "A1", parts: [place] }])).toEqual(design)
  })
})

describe("a cell without marks", () => {
  const bare: Design = { ...design, sheets: [], fileName: [], blanks: { ...design.blanks, written: {}, without: [] } }

  it("keeps its label and has its text to write anew", () => {
    const office = makeField(bare, view, "A3")
    expect(inList(office, "A3")).toEqual([textPart("Office: "), blankPart("Office")])
    expect(office.blanks.written).toEqual({ Office: "Hill Town" })
    const date = makeField(bare, view, "C3")
    expect(inList(date, "C3")).toEqual([textPart("Date: "), blankPart("Date")])
    expect(date.blanks.written).toEqual({})
    const whole = makeField(bare, view, "D3")
    expect([inList(whole, "D3"), whole.blanks.written]).toEqual([[blankPart("Date")], { Date: "Made in May" }])
  })

  it("is named after what stands before or above it", () => {
    expect(["B14", "C13", "C7", "A2"].map((at) => titleOf(design, view, at))).toEqual(["Phone", "Approved by", "Land", ""])
    expect(inList(makeField(bare, view, "D5"), "D5")).toEqual([blankPart("Land")])
    // What stands over the whole sheet is about all of it.
    expect(titleOf({ ...bare, blanks: { ...bare.blanks, marks: ["{", "}"] } }, view, "B3")).toBe("Office: Hill Town")
    expect(titleOf({ ...bare, blanks: { ...bare.blanks, marks: ["{", "}"] } }, view, "A3")).toBe("")
  })

  it("gets one more after what it has", () => {
    const next = makeField(setParts(bare, "List", "A9", [fieldPart("a")]), view, "A9")
    expect(inList(next, "A9")).toEqual([fieldPart("a"), textPart(" "), blankPart("Cell A9")])
  })
})

describe("answers and fields", () => {
  it("puts an answer in the place of the field it fits", () => {
    const on = (d: Design, key: string, label: string) => drop(d, view, tables, { row: 2, col: 1 }, fieldPart(key), label).design
    const one = on(design, "visit", "Day")
    expect(inList(one, "A2")).toEqual([textPart("Place: "), place, textPart(", on "), fieldPart("visit")])
    const both = on(one, "town", "Municipality")
    expect(inList(both, "A2")).toEqual([textPart("Place: "), fieldPart("town"), textPart(", on "), fieldPart("visit")])
    expect(inList(on(both, "x", "Day"), "A2")).toEqual([fieldPart("x")])
  })

  it("makes a list where only fields are", () => {
    const filled = setCell(setCell(design, "List", "A7", parts(blankPart("no"))), "List", "B7", parts(blankPart("name")))
    expect(openTables(sheetIn(filled, "List"), tables)).toEqual(tables)
    const { design: next, cell: at } = drop(filled, view, tables, { row: 5, col: 2 }, fieldPart("who"))
    expect([at, inList(next, "B7"), inList(next, "A7"), inList(next, "A1")]).toEqual(["B7", [fieldPart("who")], undefined, [textPart("Year "), year]])
    // Once there is a list, a field in its row is one that someone wants in every entry.
    const own = makeField(next, view, "C7")
    expect(inList(own, "C7")).toEqual([blankPart("Land")])
    expect(inList(drop(own, view, tables, { row: 5, col: 1 }, fieldPart("a")).design, "C7")).toEqual([blankPart("Land")])
  })

  it("gives way to what the app recognises", () => {
    const filled = setCell(design, "List", "A7", parts(blankPart("no")))
    const found = { name: "List", lists: [listAt(7)], cells: { B7: parts(fieldPart("who")) }, added: [] }
    for (const next of [withSuggested(filled, found), startList(filled, "List", found, 7)]) {
      expect([inList(next, "A7"), inList(next, "B7"), inList(next, "A2")?.length]).toEqual([undefined, [fieldPart("who")], 4])
    }
    const grouped = setGroup(withSuggested(filled, found), view, tables, 7, "program")
    expect(inList(grouped, "A6")).toMatchObject([{ kind: "auto", what: "groupLatin" }, textPart(". "), { kind: "field", key: "program" }])
  })
})
