import * as stylex from "@stylexjs/stylex"
import { MousePointerClick } from "lucide-react"

import { useNepal } from "@/components/country"
import { Button } from "@/components/ui/button"
import { Notice } from "@/components/ui/feedback"
import type { Auto } from "@/lib/bindings/Auto"
import { cellAt, setCell, zoneOf } from "@/lib/design"
import { cellName, parseCell } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

import { ColumnTools, isInColumn } from "./column-tools"
import { type SheetEditor, useEditor, useSheet } from "./context"
import { PartsEditor } from "./parts-editor"

export function CellPanel() {
  const { change } = useEditor()
  const editor = useSheet()
  const { cell, sheet, view, layout } = editor
  if (!cell) {
    return (
      <div {...stylex.props(styles.none)}>
        <MousePointerClick size={22} aria-hidden />
        <p>Click a cell to see or change what goes into it.</p>
      </div>
    )
  }
  const nepal = useNepal()
  const { row, col } = parseCell(cell)
  const list = sheet.list
  const zone = zoneOf(list, row)
  const parts = sheet.cells[cell]?.parts ?? []
  const inFile = cellAt(view, row, col)
  // The words above the column, or before the cell, tell people more than "C9".
  const inColumn = isInColumn(editor, row, col)
  const heading = layout && inColumn ? headingOf(editor, layout.header, col) : ""
  const title = zone === "list" || zone === "old" ? heading : ""
  const grouped = !!list?.group
  const letters: Auto[] = nepal ? ["groupLatin", "groupLetter"] : ["groupLatin"]
  const autos: Auto[] =
    zone === "list"
      ? ["rowNumber", ...(grouped ? (["numberInGroup", "groupNumber", ...letters] as const) : []), "today"]
      : zone === "head" || zone === "foot"
        ? [...letters, "groupNumber", "count", "today"]
        : ["today", "count"]
  return (
    <div {...stylex.props(styles.panel)}>
      <div>
        <h3 {...stylex.props(styles.title)}>
          Cell {cell}
          {title && <span {...stylex.props(styles.heading)}> {title}</span>}
        </h3>
        <p {...stylex.props(styles.text)}>
          {zone === "list" && "Written again in every row of the list."}
          {zone === "head" && "Part of the heading above every group."}
          {zone === "foot" && "Part of the rows under every group."}
          {zone === "fixed" && "Written once in the file."}
          {zone === "old" && "An old entry. The list replaces it."}
        </p>
      </div>
      {zone === "old" ? (
        <Notice>Set up the list in row {list?.row}. The rows under it are filled the same way.</Notice>
      ) : (
        <>
          <PartsEditor
            key={cell}
            parts={parts}
            many={zone !== "list"}
            autos={autos}
            onChange={(next, tag) => change((d) => setCell(d, sheet.name, cell, { parts: next }), tag && `${cell}-${tag}`)}
          />
          {parts.length === 0 && inFile?.formula && <Notice>There is a formula here. It keeps working, also when the list gets longer.</Notice>}
          {parts.length === 0 && !inFile?.formula && inFile?.text && zone !== "list" && (
            <p {...stylex.props(styles.text)}>Now in the file: “{inFile.text}”. It stays unless you add something.</p>
          )}
          {parts.length > 0 && inFile?.formula && <Notice tone="warn">This replaces the formula that is in this cell.</Notice>}
          {parts.length > 1 && (
            <Button size="sm" variant="ghost" onClick={() => change((d) => setCell(d, sheet.name, cell, null))} style={styles.clear}>
              Empty this cell
            </Button>
          )}
        </>
      )}
      {inColumn && <ColumnTools key={`${sheet.name}-${col}`} title={heading} />}
    </div>
  )
}

/** The lowest heading over a column, also when it is merged over several. */
function headingOf({ view, sheet }: SheetEditor, [from, to]: [number, number], col: number): string {
  for (let r = to; r >= from; r--) {
    // One written here, as an added column has, counts before what is in the file.
    const written = sheet.cells[cellName(r, col)]?.parts.map((p) => (p.kind === "text" ? p.text : "")).join("").trim()
    if (written) return written
    const found = view.rows.find((x) => x.row === r)?.cells.find((c) => c.text.trim() && col >= c.col && col < c.col + (c.span?.[0] ?? 1))
    if (found) return found.text.trim().replace(/\s+/g, " ")
  }
  return ""
}

const styles = stylex.create({
  none: { display: "flex", flexDirection: "column", alignItems: "center", gap: space[3], paddingBlock: space[8], paddingInline: space[4], textAlign: "center", fontSize: font.ui, color: colors.mutedForeground },
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  title: { fontSize: font.sm, fontWeight: 600 },
  heading: { fontWeight: 400, color: colors.mutedForeground },
  text: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  clear: { alignSelf: "flex-start" },
})
