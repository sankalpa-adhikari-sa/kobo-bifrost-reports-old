// What the answers of a form can be filtered by.
import type { Answers } from "./bindings/Answers"
import type { Field } from "./bindings/Field"
import { type FilterOption, optionsIn } from "./filters"
import { labelIn } from "./questions"

export const NONE = "No answer"

/** More different answers than this and a list to tick helps nobody; there is the search for that. */
const MOST = 40

export type AnswerFilter = { key: string; field: Field | undefined; label: string; value: (row: string[]) => string | string[]; options: FilterOption[] }

/** The chosen labels in an answer to a question with several choices, written as "Pump, Yes". */
export function picked(answer: string, labels: readonly string[]): string[] {
  const inside = `, ${answer}, `
  const found = labels.filter((l) => inside.includes(`, ${l}, `))
  return found.length > 0 ? found : [answer]
}

export function answerFilters(fields: readonly Field[], answers: Answers, language: number): AnswerFilter[] {
  const byKey = new Map(fields.map((f) => [f.key, f]))
  return answers.columns.flatMap((key, i) => {
    const field = byKey.get(key)
    if (field?.kind === "media" || field?.kind === "photo" || field?.kind === "location") return []
    const labels = field?.kind === "selectMany" ? field.choices.map((c) => labelIn(c.labels, language, c.name)) : null
    const value = (row: string[]) => {
      const answer = row[i]
      return !answer ? NONE : labels ? picked(answer, labels) : answer
    }
    const options = optionsIn(answers.rows, value)
    const choice = field?.kind === "selectOne" || field?.kind === "selectMany"
    if (options.length < 2 || (!choice && options.length > MOST)) return []
    return [{ key, field, label: field ? labelIn(field.labels, language, field.name) : key, value, options }]
  })
}
