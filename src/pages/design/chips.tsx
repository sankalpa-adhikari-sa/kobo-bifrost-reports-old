// How a cell that will be filled shows on the sheet.
import * as stylex from "@stylexjs/stylex"

import type { CellContent } from "@/lib/bindings/CellContent"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import type { Part } from "@/lib/bindings/Part"
import { autoNames, isInWords } from "@/lib/design"
import { cellName } from "@/lib/format"
import { type Catalog, readableName } from "@/lib/questions"
import { font, radius } from "@/styles/tokens.stylex"

import { useDrag } from "./drag"

export function partName(part: Part, catalog: Catalog): string {
  if (part.kind === "text") return part.text
  if (part.kind === "blank") return part.name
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
          <span key={`${i}-${names[i]}`} {...stylex.props(p.kind === "text" ? styles.text : styles.chip, p.kind === "blank" && styles.field, missing && styles.missing)}>
            {names[i]}
          </span>
        )
      })}
    </div>
  )
}

/** Where a list starts, in the green of its row on the sheet: "6", or "B4" when it grows to the right. */
export function ListMark({ list: { row, across }, on }: { list: ListDesign; on: boolean }) {
  return <span {...stylex.props(styles.mark, !on && styles.markOff)}>{across ? cellName(row, across.col) : row}</span>
}

const styles = stylex.create({
  mark: { flexShrink: 0, minWidth: 30, paddingInline: 7, paddingBlock: 1, borderRadius: radius.full, fontSize: font.xs, fontWeight: 700, lineHeight: 1.6, textAlign: "center", color: "white", backgroundColor: "#1f7a45" },
  markOff: { color: "#1f7a45", backgroundColor: "#dff2e6" },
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
  /** Someone writes it, as the blanks of a Word file that are asked for. */
  field: { backgroundColor: "#fdf0cf", color: "#7a4a00", boxShadow: "inset 0 0 0 1px #e3b95c" },
  missing: { backgroundColor: "#b3261e", textDecoration: "line-through" },
  text: { flexShrink: 0, maxWidth: "60%", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "pre", color: "#333" },
})
