import * as stylex from "@stylexjs/stylex"
import { MousePointerClick, PencilLine } from "lucide-react"

import { useNepal } from "@/components/country"
import { Button } from "@/components/ui/button"
import { Field, Select } from "@/components/ui/controls"
import { Notice } from "@/components/ui/feedback"
import type { Auto } from "@/lib/bindings/Auto"
import type { Design } from "@/lib/bindings/Design"
import { addMarked, blanksIn, cellAt, changeBack, makeField, markedCell, openMarks, placeOf, renameField, setCell, setParts, sheetFields, titleBeside, zoneOf } from "@/lib/design"
import { cellName, columnName, parseCell } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

import { ColumnTools, isInColumn } from "./column-tools"
import { type SheetEditor, useEditor, useSheet } from "./context"
import { ChangedFrom, has, NotAsked, Places, useMarksLeft } from "./fields-panel"
import { PartsEditor } from "./parts-editor"

/** `onFields`: shows all fields of the file. */
export function CellPanel({ onFields }: { onFields: () => void }) {
  const { change, design } = useEditor()
  const editor = useSheet()
  const nepal = useNepal()
  const { cell, sheet, view, list, table, tables, replaced } = editor
  const { unused } = useMarksLeft()
  if (!cell) {
    const some = sheetFields(design).length > 0 || openMarks(sheet, view, tables, design.blanks.marks).size > 0
    return (
      <div {...stylex.props(styles.none)}>
        <MousePointerClick size={22} aria-hidden />
        <p>Click a cell to see or change what goes into it.</p>
        {some && (
          <Button size="sm" icon={PencilLine} onClick={onFields}>
            Fields you write yourself
          </Button>
        )}
      </div>
    )
  }
  const { row, col } = parseCell(cell)
  const zone = zoneOf(sheet.lists, row, col)
  const across = list?.across
  const own = sheet.cells[cell]?.parts ?? []
  const inFile = cellAt(view, row, col)
  const marked = markedCell(view, cell, design.blanks.marks)
  // Without anything of its own, a cell shows the fields that are in the file.
  const inMarks = own.length === 0 && zone !== "list" && zone !== "old" ? marked : null
  const parts = inMarks?.parts ?? own
  /** Makes fields of these marks, and of the same `name` in other cells. */
  const use = (d: Design, name?: string) => addMarked(d, [...(inMarks ? [inMarks] : []), ...(name ? unused.filter((m) => has(m, name)) : [])])
  const elsewhere = (name: string) => sheetFields(use(design, name)).find((f) => f.name === name)?.places.filter((p) => p.sheet !== sheet.name || p.cell !== cell) ?? []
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
  const isAsInFile = !!marked && zone !== "list" && JSON.stringify(own) === JSON.stringify(marked.parts)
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
          {inMarks && <NotAsked onAsk={() => change((d) => blanksIn(inMarks.parts).reduce(use, d))}>You are not asked for this when you create a file.</NotAsked>}
          <PartsEditor
            key={cell}
            parts={parts}
            many={zone !== "list"}
            autos={autos}
            onChange={(next, tag) => change((d) => setParts(d, sheet.name, cell, next), tag && `${cell}-${tag}`)}
            fields={{
              use,
              unused: !!inMarks,
              onAdd: () => change((d) => makeField(use(d), view, cell)),
              onRename: (from, to) => change((d) => renameField(use(d), from, to, { sheet: sheet.name, cell })),
              about: (name, index) => {
                const others = elsewhere(name)
                const before = replaced.find((r) => r.place?.sheet === sheet.name && r.place.cell === cell && r.index === index)
                if (!before && others.length === 0) return null
                return (
                  <>
                    {before && <ChangedFrom was={before.was} onBack={() => change((d) => changeBack(d, before))} />}
                    {others.length > 0 && <Places before="Also in" places={others} />}
                  </>
                )
              },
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
          {parts.length === 0 && !inFile?.formula && inFile?.text && zone !== "list" && !marked && (
            <>
              <p {...stylex.props(styles.text)}>Now in the file: “{inFile.text}”. It stays unless you add something.</p>
              <p {...stylex.props(styles.text)}>To write it anew for each file, add a “Field”.</p>
            </>
          )}
          {zone === "list" && parts.length === 0 && marked && inFile && (
            <p {...stylex.props(styles.text)}>
              In the file: “{inFile.text}”. This {across ? "row" : "column"} stays empty until you put an answer here.
            </p>
          )}
          {parts.length > 0 && inFile?.formula && <Notice tone="warn">This replaces the formula that is in this cell.</Notice>}
          {own.length > 1 && !isAsInFile && (
            <Button size="sm" variant="ghost" onClick={() => change((d) => setCell(d, sheet.name, cell, null))} style={styles.clear}>
              {zone !== "list" && inFile?.text ? "Put back what is in the file" : "Empty this cell"}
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
