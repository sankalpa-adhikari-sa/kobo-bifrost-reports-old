// The filters of a list: which properties it can be narrowed by, and what is ticked.
import type { LucideIcon } from "lucide-react"

export type FilterOption = { value: string; label: string; /** How many rows have it. */ count?: number }

/** A property rows can be filtered by, its values, and how to read it from a row. */
export type FilterField<T> = {
  key: string
  label: string
  icon: LucideIcon
  options: readonly FilterOption[]
  /** The row's value, or values when it can have several. */
  value: (row: T) => string | readonly string[]
}

export type FilterValue = { not?: boolean; values: string[] }
/** What is ticked, by property. One with no values doesn't filter. */
export type Filters = Partial<Record<string, FilterValue>>

export const isFiltered = (filters: Filters) => Object.values(filters).some((f) => !!f?.values.length)

export function matchesFilters<T>(row: T, fields: readonly FilterField<T>[], filters: Filters): boolean {
  return fields.every((field) => {
    const filter = filters[field.key]
    if (!filter?.values.length) return true
    const value = field.value(row)
    const has = typeof value === "string" ? filter.values.includes(value) : value.some((v) => filter.values.includes(v))
    return has !== !!filter.not
  })
}

export function tick(filter: FilterValue | undefined, value: string, on: boolean): FilterValue {
  const values = filter?.values.filter((v) => v !== value) ?? []
  return { ...filter, values: on ? [...values, value] : values }
}

/** Every value the rows have, the most common first. */
export function optionsIn<T>(rows: readonly T[], value: FilterField<T>["value"]): FilterOption[] {
  const counts = new Map<string, number>()
  for (const row of rows) {
    const found = value(row)
    for (const v of typeof found === "string" ? [found] : new Set(found)) counts.set(v, (counts.get(v) ?? 0) + 1)
  }
  return [...counts].map(([v, count]) => ({ value: v, label: v, count })).sort((a, b) => b.count - a.count || a.label.localeCompare(b.label, undefined, { numeric: true }))
}
