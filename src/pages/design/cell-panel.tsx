import * as stylex from "@stylexjs/stylex"
import { useMutation } from "@tanstack/react-query"
import { MousePointerClick, PencilLine } from "lucide-react"

import { useNepal } from "@/components/country"
import { Button } from "@/components/ui/button"
import { Field, Select } from "@/components/ui/controls"
import { Notice } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api } from "@/lib/api"
import type { Auto } from "@/lib/bindings/Auto"
import { cellAt, hasMarks, makeField, placeOf, renameField, setCell, setParts, sheetIn, titleBeside, zoneOf } from "@/lib/design"
import { cellName, columnName, parseCell } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

import { ColumnTools, isInColumn } from "./column-tools"
import { type SheetEditor, useEditor, useSheet } from "./context"
import { PartsEditor } from "./parts-editor"

export function CellPanel() {
  const { change, design } = useEditor()
  const editor = useSheet()
  const nepal = useNepal()
  const { cell, sheet, view, list, table } = editor
  if (!cell) {
    return (
      <div {...stylex.props(styles.none)}>
        <MousePointerClick size={22} aria-hidden />
        <p>Click a cell to see or change what goes into it.</p>
      </div>
    )
  }
  const { row, col } = parseCell(cell)
  const zone = zoneOf(sheet.lists, row, col)
  const across = list?.across
  const parts = sheet.cells[cell]?.parts ?? []
  const inFile = cellAt(view, row, col)
  // The words above the column, or before the cell, tell people more than "C9".
  const inColumn = isInColumn(editor, row, col)
  const heading = table && inColumn ? headingOf(editor, table.header, col) : ""
  const title = zone !== "list" && zone !== "old" ? "" : across ? titleBeside(view, row, across.col) : heading
  const grouped = !!list?.group
  const letters: Auto[] = nepal ? ["groupLatin", "groupLetter"] : ["groupLatin"]
  const autos: Auto[] =
    zone === "list"
      ? ["rowNumber", ...(grouped ? (["numberInGroup", "groupNumber", ...letters] as const) : []), "today"]
      : zone === "head" || zone === "foot"
        ? [...letters, "groupNumber", "count", "today"]
        : ["today", "count"]
  // Today is today for everybody.
  const isAbout = zone === "fixed" && sheet.lists.length > 1 && parts.some((p) => p.kind === "field" || (p.kind === "auto" && p.what !== "today"))
  const about = sheet.lists.some((l) => l.row === sheet.cells[cell]?.ofList) ? String(sheet.cells[cell]?.ofList) : ""
  return (
    <div {...stylex.props(styles.panel)}>
      <div>
        <h3 {...stylex.props(styles.title)}>
          Cell {cell}
          {title && <span {...stylex.props(styles.heading)}> {title}</span>}
        </h3>
        <p {...stylex.props(styles.text)}>
          {zone === "list" && `Written again in every ${across ? "column" : "row"} of the list.`}
          {zone === "head" && `Part of the heading ${across ? "before" : "above"} every group.`}
          {zone === "foot" && `Part of the ${across ? "columns after" : "rows under"} every group.`}
          {zone === "fixed" && "Written once in the file."}
          {zone === "old" && "An old entry. The list replaces it."}
        </p>
      </div>
      {zone === "old" ? (
        <Notice>{across ? `Set up the list in column ${columnName(across.col)}. The columns after it are filled the same way.` : `Set up the list in row ${list?.row}. The rows under it are filled the same way.`}</Notice>
      ) : (
        <>
          <PartsEditor
            key={cell}
            parts={parts}
            many={zone !== "list"}
            autos={autos}
            onChange={(next, tag) => change((d) => setParts(d, sheet.name, cell, next), tag && `${cell}-${tag}`)}
            fields={{
              onAdd: () => change((d) => makeField(d, view, cell)),
              onRename: (from, to) => change((d) => renameField(d, from, to, { sheet: sheet.name, cell })),
            }}
          />
          {isAbout && (
            <Field label="From the submissions in">
              <Select
                value={about}
                onChange={(row) => change((d) => setCell(d, sheet.name, cell, { parts, ...(row && { ofList: Number(row) }) }))}
                options={[{ value: "", label: "All lists of this sheet" }, ...sheet.lists.map((l) => ({ value: String(l.row), label: `The list in ${placeOf(l)}` }))]}
              />
            </Field>
          )}
          {parts.length === 0 && inFile?.formula && <Notice>There is a formula here. It keeps working, also when the list gets longer.</Notice>}
          {parts.length === 0 && !inFile?.formula && inFile?.text && zone !== "list" && (
            <>
              <p {...stylex.props(styles.text)}>Now in the file: “{inFile.text}”. It stays unless you add something.</p>
              {hasMarks(inFile.text, design.blanks.marks) ? (
                <FindHere cell={cell} />
              ) : (
                <p {...stylex.props(styles.text)}>To write it anew for each file, add a “Field”.</p>
              )}
            </>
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

/** For a cell whose text has marks that nothing was made of, such as a heading. */
function FindHere({ cell }: { cell: string }) {
  const { report, design, change } = useEditor()
  const { sheet } = useSheet()
  const find = useMutation({
    mutationFn: () => api.findFields(report.info.id, design, design.blanks.marks, [sheet.name, cell]),
    onSuccess: (found) => change((d) => setCell(d, sheet.name, cell, sheetIn(found, sheet.name).cells[cell] ?? null)),
    onError: (e) => toast.problem(e),
  })
  const [open, close] = design.blanks.marks
  return (
    <Button size="sm" icon={PencilLine} pending={find.isPending} onClick={() => find.mutate()} style={styles.clear}>
      Let me write what is in {open} {close}
    </Button>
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
