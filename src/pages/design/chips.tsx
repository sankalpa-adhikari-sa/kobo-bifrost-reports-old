// How a cell that will be filled shows on the sheet.
import * as stylex from "@stylexjs/stylex"

import { CellText, type Inside } from "@/components/sheet-grid"
import type { CellContent } from "@/lib/bindings/CellContent"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import type { Part } from "@/lib/bindings/Part"
import type { Design } from "@/lib/bindings/Design"
import { autoNames, isInWords, markedIn, type Replaced } from "@/lib/design"
import { cellName } from "@/lib/format"
import { type Catalog, readableName } from "@/lib/questions"
import { font, radius } from "@/styles/tokens.stylex"

import { useEditor, useSheet } from "./context"
import { useDrag } from "./drag"

export function partName(part: Part, catalog: Catalog): string {
  if (part.kind === "text") return part.text
  if (part.kind === "blank") return part.name
  if (part.kind === "auto") return autoNames[part.what].label
  if (part.kind === "sum") return part.formula ? `${part.formula}${isInWords(part.format.writeAs) ? " in words" : ""}` : "Calculation"
  return catalog.byKey.get(part.key)?.label ?? readableName(part.key.split("/").at(-1) ?? part.key)
}

type ChipsProps = { cell: string; content: CellContent; catalog: Catalog; inside: Inside }

/** What is in a cell, also when it does not fit, and which field stood there before. */
const titleFor = (names: readonly string[], changed: readonly Replaced[]) => [names.join(""), ...changed.map((c) => `“${c.name}” was changed from “${c.was}”`)].join("\n")

/** The fields in a cell that were another one before. */
function useChanged(cell: string): Replaced[] {
  const { sheet, replaced } = useSheet()
  return replaced.filter((r) => r.place?.sheet === sheet.name && r.place.cell === cell)
}

/** A field shows whether there is anything to do: yellow until it is written or left empty on purpose. */
const lookOf = ({ blanks }: Design, name: string) => (blanks.without.includes(name) ? styles.left : blanks.written[name]?.trim() ? styles.written : styles.field)

/** Marks a field that has the text of another one, on the sheet and beside the words about it. */
export function ChangedDot() {
  return <span aria-hidden {...stylex.props(styles.dot)} />
}

/** A cell in the row of a list: its answers side by side, with their names cut off where they do not fit. */
export function CellChips({ cell, content, catalog, inside: { zoom } }: ChipsProps) {
  const { design } = useEditor()
  const changed = useChanged(cell)
  const names = content.parts.map((p) => partName(p, catalog))
  const { ref, dragging } = useDrag<HTMLDivElement>(names.join(""), { type: "cell", cell })
  return (
    <div ref={ref} title={titleFor(names, changed)} {...stylex.props(styles.chips, dragging && styles.dragging)} style={{ fontSize: Math.max(9, 12 * zoom) }}>
      {content.parts.map((p, i) => {
        const missing = p.kind === "field" && !catalog.byKey.has(p.key)
        return (
          <span key={`${i}-${names[i]}`} {...stylex.props(p.kind === "text" ? styles.text : styles.chip, p.kind === "blank" && lookOf(design, p.name), missing && styles.missing)}>
            {changed.some((c) => c.index === i) && <ChangedDot />}
            {names[i]}
          </span>
        )
      })}
    </div>
  )
}

/** Any other cell keeps the look it has in the file, with the answers and fields inside its text. */
export function CellLine({ cell, content, catalog, inside }: ChipsProps) {
  const { design } = useEditor()
  const changed = useChanged(cell)
  const names = content.parts.map((p) => partName(p, catalog))
  const { ref, dragging } = useDrag<HTMLDivElement>(names.join(""), { type: "cell", cell })
  return (
    <div ref={ref} title={titleFor(names, changed)} {...stylex.props(styles.line, dragging && styles.dragging)}>
      <CellText {...inside}>
        {content.parts.map((p, i) => {
          const missing = p.kind === "field" && !catalog.byKey.has(p.key)
          return p.kind === "text" ? (
            p.text
          ) : (
            <span key={`${i}-${names[i]}`} {...stylex.props(styles.inline, p.kind === "blank" && lookOf(design, p.name), missing && styles.missing)}>
              {changed.some((c) => c.index === i) && <ChangedDot />}
              {names[i]}
            </span>
          )
        })}
      </CellText>
    </div>
  )
}

/** A text of the file with something in marks that nothing was made of yet. */
export function CellMarks({ marks, inside }: { marks: readonly [string, string]; inside: Inside }) {
  return (
    <div title="Not filled in yet. Click it to write it yourself, or drag a question onto it." {...stylex.props(styles.line, styles.open)}>
      <CellText {...inside}>
        {markedIn(inside.text, marks).map((p, i) =>
          p.marked ? (
            <mark key={i} {...stylex.props(styles.unfilled)}>
              {p.text}
            </mark>
          ) : (
            p.text
          ),
        )}
      </CellText>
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
  line: { height: "100%", cursor: "grab" },
  open: { cursor: "cell" },
  // Only its colours are its own: size, weight and slant are those of the cell. A long one goes on in the next line.
  inline: { paddingInline: "0.45em", borderRadius: "0.7em", backgroundColor: "#1f7a45", color: "white", boxDecorationBreak: "clone", WebkitBoxDecorationBreak: "clone" },
  unfilled: { borderRadius: 3, color: "#5c3a00", backgroundColor: "#fdf6e3", outlineWidth: 1, outlineStyle: "dashed", outlineColor: "#d9a441", outlineOffset: -1 },
  dragging: { opacity: 0.4 },
  chip: { minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", paddingInline: 6, borderRadius: radius.full, backgroundColor: "#1f7a45", color: "white", fontWeight: 500 },
  /** Someone writes it, as the blanks of a Word file that are asked for. */
  field: { backgroundColor: "#fdf0cf", color: "#7a4a00", boxShadow: "inset 0 0 0 1px #e3b95c" },
  written: { backgroundColor: "#d3ecdc", color: "#14532d", boxShadow: "inset 0 0 0 1px #74b98f" },
  left: { backgroundColor: "#ededea", color: "#5f5f5a", boxShadow: "inset 0 0 0 1px #c9c9c3" },
  dot: { display: "inline-block", flexShrink: 0, width: "0.45em", height: "0.45em", minWidth: 5, minHeight: 5, marginInlineEnd: "0.35em", borderRadius: "50%", verticalAlign: "0.12em", backgroundColor: "#2f6fde" },
  missing: { backgroundColor: "#b3261e", textDecoration: "line-through" },
  text: { flexShrink: 0, maxWidth: "60%", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "pre", color: "#333" },
})
