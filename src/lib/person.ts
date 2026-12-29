// What is written for one person: some of it for all of their documents, some for only one.
import type { DocumentTexts } from "./bindings/DocumentTexts"
import type { PersonAsk } from "./bindings/PersonAsk"
import type { PersonTexts } from "./bindings/PersonTexts"
import type { WordDesign } from "./bindings/WordDesign"

type Texts = Pick<WordDesign, "written" | "without" | "chosen">
type Change = (texts: Texts) => Partial<Texts>

export const documentTexts = (texts: PersonTexts, report: number): DocumentTexts => texts.documents.find((d) => d.report === report) ?? { report, written: {}, without: [], chosen: {} }

export function changeDocument(texts: PersonTexts, report: number, change: Change): PersonTexts {
  const next = { ...documentTexts(texts, report) }
  Object.assign(next, change(next))
  return { ...texts, documents: [...texts.documents.filter((d) => d.report !== report), next] }
}

/** A line is left out when it is in every document that has it. */
export const sharedTexts = (texts: PersonTexts, { ask, documents }: PersonAsk): Texts => ({
  written: texts.written,
  without: documents.every((d) => documentTexts(texts, d).without.includes(ask.path)) ? [ask.path] : [],
  chosen: {},
})

export function changeShared(texts: PersonTexts, ask: PersonAsk, change: Change): PersonTexts {
  const { written, without } = change(sharedTexts(texts, ask))
  let next = written ? { ...texts, written } : texts
  if (!without) return next
  const { path } = ask.ask
  for (const d of ask.documents) {
    next = changeDocument(next, d, (t) => {
      const others = t.without.filter((p) => p !== path)
      return { without: without.includes(path) ? [...others, path] : others }
    })
  }
  return next
}
