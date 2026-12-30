import { expect, test } from "vitest"

import type { Ask } from "./bindings/Ask"
import type { Design } from "./bindings/Design"
import type { Person } from "./bindings/Person"
import type { PersonTexts } from "./bindings/PersonTexts"
import type { Proposal } from "./bindings/Proposal"
import { applyProposals, byName, dropProposals, findingsOf, paperFields, wanted } from "./claude"
import { setBlank, textPart, wordOf } from "./design"
import { sentence } from "./sentence"

const empty: Design = { sheets: [], language: 0, split: { kind: "oneFile" }, fileName: [], links: [], word: null, blanks: { marks: ["[", "]"], written: {}, without: [] } }
const parts = (text: string) => [textPart(text)]
const said = (id: string, text: string): Proposal => ({ id, name: id, content: { parts: parts(text) } })

test("a proposal fills only what is open, and undo keeps later changes", () => {
  const mine = setBlank(empty, "1", parts("mine"))
  const found = [said("1", "a"), said("2", "b"), said("3", "c")]
  const filled = applyProposals(mine, null, found)
  expect(wordOf(filled).blanks).toMatchObject({ 1: { parts: parts("mine") }, 2: { parts: parts("b") }, 3: { parts: parts("c") } })

  const left = wordOf(dropProposals(setBlank(filled, "3", parts("better")), null, found)).blanks
  expect(left["1"]?.parts).toEqual(parts("mine"))
  expect(left["2"]?.parts ?? []).toEqual([])
  expect(left["3"]?.parts).toEqual(parts("better"))
})

test("two dates are two names, and a table is one", () => {
  const place = (name: string, text: string) => ({ paragraph: 0, line: "", text, name })
  const count = (...all: ReturnType<typeof place>[]) => byName(all).map((n) => [n.name, n.places.length])
  expect(count(place("Date", "1"), place("Name", "a"), place("Date", "2"), place("Name", "a"))).toEqual([
    ["Date", 1],
    ["Name", 2],
    ["Date", 1],
  ])
  expect(count(...["a", "b", "c", "d"].map((t) => place("Item", t)))).toEqual([["Item", 4]])
})

const ask = (path: string, more: Partial<Ask> = {}): Ask => ({ path, id: path, name: path, heading: "", about: "", file: "", before: "", after: "", long: false, choices: [], line: false, outside: false, rows: [], photos: [], ...more })
const document = { name: "Letter", kind: "word", ready: true } as const
const person = {
  asks: [{ ask: ask("cost"), office: false, documents: [1, 2] }],
  documents: [
    { ...document, report: 1, asks: [ask("number"), ask("story", { long: true })] },
    { ...document, report: 2, asks: [ask("number")] },
  ],
} as unknown as Person
const none: PersonTexts = { written: {}, documents: [] }

test("papers are read for short fields, each document's own", () => {
  const fields = paperFields(person, none)
  expect(wanted(fields).map((f) => f.path)).toEqual(["cost", "1 number", "2 number"])
  const texts = fields.reduce((t, f) => f.set(t, f.id), none)
  expect(texts.written).toEqual({ cost: "cost" })
  expect(texts.documents.map((d) => d.written)).toEqual([{ number: "1 number" }, { number: "2 number" }])
})

test("only what is sure and new is ticked", () => {
  const fields = paperFields(person, { written: { cost: "100" }, documents: [] })
  const found = (path: string, text: string, sure = true) => ({ path, text, quote: "", sure })
  const on = (...all: ReturnType<typeof found>[]) => findingsOf(fields, all).map((f) => [f.field.id, f.on])
  expect(on(found("cost", "100"), found("1 number", "7"), found("2 number", "8", false))).toEqual([
    ["1 number", true],
    ["2 number", false],
  ])
  expect(on(found("cost", "120"), found("else", "1"))).toEqual([["cost", false]])
})

test("a sentence shows where the blank is", () => {
  expect(sentence({ name: "Date", before: "Visited [Place] on ", after: " in the morning" })).toBe("Visited … on ＿＿＿ in the morning")
  expect(sentence({ name: "Date", before: "Date: ", after: "" })).toBe("")
})
