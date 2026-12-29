// How far the documents of a submission are.
import * as stylex from "@stylexjs/stylex"

import type { DocumentName } from "@/lib/bindings/DocumentName"
import type { PersonRow } from "@/lib/bindings/PersonRow"
import type { Stage } from "@/lib/bindings/Stage"
import { moment } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

export const stages: Record<Stage, string> = { made: "Made", toMake: "To make", notFor: "Not for this submission" }

export const count = (p: PersonRow, stage: Stage) => p.documents.filter((s) => s === stage).length

export const progressOf = (p: PersonRow) => {
  const [made, toMake] = [count(p, "made"), count(p, "toMake")]
  return made + toMake === 0 ? "None needed" : toMake === 0 ? "All made" : made === 0 ? "Nothing made yet" : "Some to make"
}

/** A dot for each document, and how many there are. */
export function Documents({ of, documents }: { of: PersonRow; documents: readonly DocumentName[] }) {
  const all = of.documents.length - count(of, "notFor")
  if (all === 0) return <span {...stylex.props(styles.quiet)}>None needed</span>
  const about = documents.map((d, i) => `${d.name}: ${stages[of.documents[i] ?? "toMake"].toLowerCase()}`)
  if (of.lastFileAt) about.push(`Last made ${moment(of.lastFileAt)}`)
  return (
    <span title={about.join("\n")} {...stylex.props(styles.documents)}>
      {all <= 8 && (
        <span aria-hidden {...stylex.props(styles.dots)}>
          {of.documents.map((s, i) => s !== "notFor" && <span key={documents[i]?.report ?? i} {...stylex.props(styles.dot, s === "made" && styles.dotMade)} />)}
        </span>
      )}
      <span>
        {count(of, "made")} of {all} made
      </span>
    </span>
  )
}

const styles = stylex.create({
  quiet: { color: colors.mutedForeground },
  documents: { display: "inline-flex", verticalAlign: "top", alignItems: "center", gap: space[2], fontSize: font.ui, fontVariantNumeric: "tabular-nums" },
  dots: { display: "inline-flex", gap: 3 },
  dot: { boxSizing: "border-box", width: 8, height: 8, borderWidth: 1.5, borderStyle: "solid", borderColor: colors.mutedForeground, borderRadius: radius.full, opacity: 0.6 },
  dotMade: { borderColor: colors.primary, backgroundColor: colors.primary, opacity: 1 },
})
