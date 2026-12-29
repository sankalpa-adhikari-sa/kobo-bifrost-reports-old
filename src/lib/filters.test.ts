import { FileText } from "lucide-react"
import { describe, expect, it } from "vitest"

import { answerFilters, NONE, picked } from "./answers"
import type { Field } from "./bindings/Field"
import { type FilterField, matchesFilters, optionsIn, tick } from "./filters"
import { periodOf } from "./format"

type Row = { ward: string; crops: string[] }
const rows: Row[] = [
  { ward: "10", crops: ["Rice", "Maize"] },
  { ward: "2", crops: ["Rice"] },
  { ward: "2", crops: [] },
]
const fields: FilterField<Row>[] = [
  { key: "ward", label: "Ward", icon: FileText, options: [], value: (r) => r.ward },
  { key: "crops", label: "Crops", icon: FileText, options: [], value: (r) => r.crops },
]
const left = (filters: Parameters<typeof matchesFilters>[2]) => rows.filter((r) => matchesFilters(r, fields, filters)).length

describe("filters", () => {
  it("keeps rows with any of the values, or without all of them", () => {
    expect(left({})).toBe(3)
    expect(left({ ward: { values: [] } })).toBe(3)
    expect(left({ ward: { values: ["2"] } })).toBe(2)
    expect(left({ ward: { values: ["2", "10"] } })).toBe(3)
    expect(left({ crops: { values: ["Rice"], not: true } })).toBe(1)
    expect(left({ ward: { values: ["2"] }, crops: { values: ["Rice"] } })).toBe(1)
  })

  it("ticks and unticks", () => {
    expect(tick(undefined, "a", true)).toEqual({ values: ["a"] })
    expect(tick({ values: ["a", "b"], not: true }, "a", false)).toEqual({ values: ["b"], not: true })
    expect(tick({ values: ["a"] }, "a", true)).toEqual({ values: ["a"] })
  })

  it("counts the values, the most common first and numbers in their order", () => {
    expect(optionsIn(rows, (r) => r.ward).map((o) => [o.value, o.count])).toEqual([
      ["2", 2],
      ["10", 1],
    ])
    expect(optionsIn([{ v: "10" }, { v: "9" }], (r) => r.v).map((o) => o.value)).toEqual(["9", "10"])
    expect(optionsIn(rows, (r) => r.crops).map((o) => [o.value, o.count])).toEqual([
      ["Rice", 2],
      ["Maize", 1],
    ])
  })
})

describe("the answers of a form", () => {
  const field = (key: string, kind: Field["kind"], choices: string[] = []): Field => ({ key, name: key, labels: [key], kind, groups: [], repeat: null, choices: choices.map((c) => ({ name: c, labels: [c] })), required: false, conditional: false })

  it("takes several choices apart, also with a comma in one", () => {
    expect(picked("Seed, Rice, wheat", ["Seed", "Rice, wheat", "Wheat"])).toEqual(["Seed", "Rice, wheat"])
    expect(picked("gone", ["Seed"])).toEqual(["gone"])
  })

  it("offers what has a few different answers", () => {
    const many = Array.from({ length: 50 }, (_, i) => [`Name ${i}`, i % 2 ? "Seed, Tool" : "", "same"])
    const found = answerFilters([field("name", "text"), field("needs", "selectMany", ["Seed", "Tool"]), field("ward", "text")], { columns: ["name", "needs", "ward"], rows: many, ids: [], corrected: [], leftOut: [] }, 0)
    expect(found.map((f) => f.key)).toEqual(["needs"])
    expect(found[0]?.options.map((o) => [o.value, o.count])).toEqual([
      [NONE, 25],
      ["Seed", 25],
      ["Tool", 25],
    ])
  })
})

describe("periods", () => {
  it("goes by the days of the calendar", () => {
    const now = new Date(2026, 11, 29, 8)
    const at = (day: number, hour = 12) => periodOf(new Date(2026, 11, day, hour).toISOString(), now)
    expect([at(29, 1), at(28, 23), at(23), at(22), at(1)]).toEqual(["Today", "Yesterday", "Last 7 days", "Last 30 days", "Last 30 days"])
    expect(periodOf(new Date(2026, 10, 20).toISOString(), now)).toBe("Older")
  })
})
