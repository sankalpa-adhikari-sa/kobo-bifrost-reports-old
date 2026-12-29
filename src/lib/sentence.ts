import type { Ask } from "./bindings/Ask"

const NEARBY = 48

/** The words around a blank, so people know which one it is. */
export function sentence({ name, before, after }: Pick<Ask, "name" | "before" | "after">): string {
  // Other blanks of the sentence would only confuse.
  const plain = (text: string) => text.replace(/\[[^\]]*\]/g, "…").replace(/\s+/g, " ")
  const [b, a] = [plain(before).trimStart(), plain(after).trimEnd()]
  // The letter of a list, or the label once more, says nothing new.
  const words = `${b}${a}`.replace(/[^\p{L}\p{M}]/gu, "")
  if (words.length < 3 || name.replace(/[^\p{L}\p{M}]/gu, "").includes(words)) return ""
  return nearby(b, a).join("＿＿＿")
}

/** What stands close to something, in whole words: a piece of one cannot be read. */
export const nearby = (before: string, after: string): [string, string] => [
  before.length > NEARBY ? `… ${before.slice(-NEARBY).replace(/^\S*\s+/, "")}` : before,
  after.length > NEARBY ? `${after.slice(0, NEARBY).replace(/\s+\S*$/, "")} …` : after,
]
