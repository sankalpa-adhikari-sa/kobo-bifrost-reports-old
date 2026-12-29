// How a cell that will be filled shows on the sheet.
import * as stylex from "@stylexjs/stylex"

import type { CellContent } from "@/lib/bindings/CellContent"
import type { Part } from "@/lib/bindings/Part"
import { autoNames, isInWords } from "@/lib/design"
import { type Catalog, readableName } from "@/lib/questions"
import { radius } from "@/styles/tokens.stylex"

import { useDrag } from "./drag"

export function partName(part: Part, catalog: Catalog): string {
  if (part.kind === "text") return part.text
  if (part.kind === "auto") return autoNames[part.what].label
  if (part.kind === "sum") return part.formula ? `${part.formula}${isInWords(part.format.writeAs) ? " in words" : ""}` : "Calculation"
  return catalog.byKey.get(part.key)?.label ?? readableName(part.key.split("/").at(-1) ?? part.key)
}

export function CellChips({ cell, content, catalog, zoom }: { cell: string; content: CellContent; catalog: Catalog; zoom: number }) {
  const names = content.parts.map((p) => partName(p, catalog))
  const { ref, dragging } = useDrag<HTMLDivElement>(names.join(""), { type: "cell", cell })
  return (
    <div ref={ref} title={names.join("")} {...stylex.props(styles.chips, dragging && styles.dragging)} style={{ fontSize: Math.max(9, 12 * zoom) }}>
      {content.parts.map((p, i) => {
        const missing = p.kind === "field" && !catalog.byKey.has(p.key)
        return (
          <span key={`${i}-${names[i]}`} {...stylex.props(p.kind === "text" ? styles.text : styles.chip, missing && styles.missing)}>
            {names[i]}
          </span>
        )
      })}
    </div>
  )
}

const styles = stylex.create({
  chips: {
    display: "flex",
    alignItems: "center",
    gap: 2,
    // The last pixels are the cell's lines.
    height: "calc(100% - 1px)",
    marginInlineEnd: 1,
    paddingInline: 3,
    overflow: "hidden",
    lineHeight: 1.35,
    cursor: "grab",
    backgroundColor: "#e6f4ea",
  },
  dragging: { opacity: 0.4 },
  chip: { minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", paddingInline: 6, borderRadius: radius.full, backgroundColor: "#1f7a45", color: "white", fontWeight: 500 },
  missing: { backgroundColor: "#b3261e", textDecoration: "line-through" },
  text: { flexShrink: 0, maxWidth: "60%", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "pre", color: "#333" },
})
