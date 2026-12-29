import { expect, test } from "vitest"

import type { PersonAsk } from "./bindings/PersonAsk"
import type { PersonTexts } from "./bindings/PersonTexts"
import { changeDocument, changeShared, documentTexts, sharedTexts } from "./person"

const ask = { path: "@2|cost", id: "cost", name: "cost", heading: "", about: "", file: "", before: "", after: "", long: false, choices: [], line: true, outside: true, rows: [], photos: [] }
const cost: PersonAsk = { ask, office: false, documents: [1, 3] }
const none: PersonTexts = { written: {}, documents: [] }

test("a text for all documents is written once", () => {
  const texts = changeShared(none, cost, (t) => ({ written: { ...t.written, "@2|cost": "100" } }))
  expect(texts).toEqual({ written: { "@2|cost": "100" }, documents: [] })
  expect(sharedTexts(texts, cost).written["@2|cost"]).toBe("100")
})

test("a line is left out of every document that has it", () => {
  const texts = changeShared(none, cost, () => ({ without: ["@2|cost"] }))
  expect(texts.documents.map((d) => [d.report, d.without])).toEqual([
    [1, ["@2|cost"]],
    [3, ["@2|cost"]],
  ])
  expect(sharedTexts(texts, cost).without).toEqual(["@2|cost"])
  expect(changeShared(texts, cost, () => ({ without: [] })).documents.every((d) => d.without.length === 0)).toBe(true)
})

test("what only one document asks stays with it", () => {
  const texts = changeDocument(none, 3, (t) => ({ written: { ...t.written, "@2|number": "7" } }))
  expect(documentTexts(texts, 3).written).toEqual({ "@2|number": "7" })
  expect(documentTexts(texts, 1).written).toEqual({})
  expect(texts.written).toEqual({})
})
