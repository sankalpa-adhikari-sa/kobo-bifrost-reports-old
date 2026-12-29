// A form's questions as people see them: with a label, in the parts of the form.
import type { Field } from "./bindings/Field"
import type { FieldKind } from "./bindings/FieldKind"
import type { FormDetail } from "./bindings/FormDetail"
import type { Link } from "./bindings/Link"

export type Question = {
  /** As a design names it; answers of a linked form start with the link: `l1:farmer`. */
  key: string
  label: string
  field: Field
  sample: string
  formUid: string
}

export type QuestionGroup = {
  id: string
  title: string
  kind: "part" | "repeat" | "about" | "linked"
  questions: Question[]
}

type Labels = readonly (string | null)[]

/** `applicant_name` → "Applicant name" */
export function readableName(name: string): string {
  const text = name.replace(/^_+/, "").replaceAll("_", " ").trim()
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function labelIn(labels: Labels, language: number, name: string): string {
  return labels[language] ?? labels.find((l) => l) ?? readableName(name)
}

export function groupsOf(detail: FormDetail, language: number, link?: Link): QuestionGroup[] {
  const prefix = link ? `${link.id}:` : ""
  const groups: QuestionGroup[] = []
  const about: Question[] = []
  for (const field of detail.schema.fields) {
    const question: Question = {
      key: prefix + field.key,
      label: labelIn(field.labels, language, field.name),
      field,
      sample: detail.samples[field.key] ?? "",
      formUid: detail.info.uid,
    }
    if (field.name.startsWith("_") && field.key === field.name) {
      about.push(question)
      continue
    }
    // Only the outermost groups that have a label make a heading.
    const names = field.groups.map((g) => g[language] ?? g.find((l) => l)).filter((l): l is string => !!l)
    const repeat = field.repeat ? detail.schema.repeats.find((r) => r.key === field.repeat) : undefined
    const title = repeat
      ? labelIn(repeat.labels, language, repeat.key.split("/").at(-1) ?? repeat.key)
      : (names.join(" › ") || "Questions")
    const kind = repeat ? "repeat" : link ? "linked" : "part"
    const last = groups.at(-1)
    if (last && last.title === title && last.kind === kind) last.questions.push(question)
    else groups.push({ id: `${prefix}${groups.length}`, title, kind, questions: [question] })
  }
  if (about.length > 0) groups.push({ id: `${prefix}about`, title: "About the submission", kind: "about", questions: about })
  if (!link) return groups
  return groups.map((g) => ({ ...g, title: `${link.formName} › ${g.title}` }))
}

/** Groups with only the questions that match what was typed, in a label, name or sample. */
export function searchGroups(groups: readonly QuestionGroup[], typed: string): QuestionGroup[] {
  const words = typed.toLocaleLowerCase().split(/\s+/).filter(Boolean)
  if (words.length === 0) return [...groups]
  return groups
    .map((g) => ({
      ...g,
      questions: g.questions.filter((q) => {
        const text = `${q.label} ${q.field.name} ${q.sample} ${g.title}`.toLocaleLowerCase()
        return words.every((w) => text.includes(w))
      }),
    }))
    .filter((g) => g.questions.length > 0)
}

export type Catalog = { groups: QuestionGroup[]; byKey: Map<string, Question> }

export function catalogOf(groups: QuestionGroup[]): Catalog {
  return { groups, byKey: new Map(groups.flatMap((g) => g.questions.map((q) => [q.key, q] as const))) }
}

export const kindNames: Record<FieldKind, string> = {
  text: "Text",
  number: "Number",
  calculated: "Worked out by the form",
  selectOne: "One choice",
  selectMany: "Several choices",
  date: "Date",
  dateTime: "Date and time",
  time: "Time",
  location: "Place on the map",
  photo: "Photo",
  media: "File",
}
