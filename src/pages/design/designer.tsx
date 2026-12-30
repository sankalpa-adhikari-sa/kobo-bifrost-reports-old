import { autoScrollForElements } from "@atlaskit/pragmatic-drag-and-drop-auto-scroll/element"
import { dropTargetForElements } from "@atlaskit/pragmatic-drag-and-drop/element/adapter"
import { combine } from "@atlaskit/pragmatic-drag-and-drop/utils/combine"
import * as stylex from "@stylexjs/stylex"
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { WandSparkles } from "lucide-react"
import { useCallback, useEffect, useEffectEvent, useMemo, useRef, useState } from "react"

import { useNepal } from "@/components/country"
import { type GridHandle, type Inside, type Place, SheetGrid } from "@/components/sheet-grid"
import { Button } from "@/components/ui/button"
import { Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { Auto } from "@/lib/bindings/Auto"
import type { Design } from "@/lib/bindings/Design"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Layout } from "@/lib/bindings/Layout"
import type { Part } from "@/lib/bindings/Part"
import type { Preview } from "@/lib/bindings/Preview"
import type { Report } from "@/lib/bindings/Report"
import { addColumn, around, blanksIn, columnZone, drop, hasOnlyFields, landing, listAcross, listAt, listTitle, listWith, markedCell, moveCell, openMarks, placeOf, removeColumn, replacedFields, rowZone, setCell, setList, setParts, sheetIn, startList as startIn, whereUsed, withSuggested, zoneOf } from "@/lib/design"
import { capital, cellName, columnName, parseCell } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { AskClaude } from "./ask-claude"
import { CellPanel } from "./cell-panel"
import { CellChips, CellLine, CellMarks, ListMark, partName } from "./chips"
import { type Editor, EditorContext, SheetContext, type SheetEditor, useEditor, useSheet } from "./context"
import { isDragged } from "./drag"
import { FieldsPanel } from "./fields-panel"
import { FilePanel } from "./file-panel"
import { BottomBar, Frame, Result, Settings, useSetup, useZoom } from "./frame"
import { ListPanel } from "./list-panel"
import { QuestionList } from "./question-list"
import { where } from "./rules"
import { WordDesigner } from "./word-designer"

const route = getRouteApi("/reports/$id/design")

export function Designer() {
  const { id } = route.useParams()
  const report = useQuery(queries.report(id))
  const form = useQuery({ ...queries.form(report.data?.info.formUid ?? ""), enabled: !!report.data })
  const error = report.error ?? form.error
  if (error) {
    return (
      <Page title="This report cannot be opened">
        <ProblemNotice error={error} action={<Button onClick={() => void (report.error ? report.refetch() : form.refetch())}>Try again</Button>} />
      </Page>
    )
  }
  if (!report.data || !form.data) {
    return (
      <Page title="Opening the report">
        <ProgressBar label="Reading the form and the file…" value={null} />
      </Page>
    )
  }
  // A new file means a new page: what was selected may not exist in it.
  const { word } = report.data
  const key = `${id}-${report.data.info.templateName}-${report.data.sheets.length}-${word?.blanks.map((b) => b.id).join()}`
  return word ? <WordDesigner key={key} report={report.data} form={form.data} view={word} /> : <SheetDesigner key={key} report={report.data} form={form.data} />
}

type Tab = "cell" | "list" | "fields" | "file"

const tabs: { value: Tab; label: string }[] = [
  { value: "cell", label: "Cell" },
  { value: "list", label: "List" },
  { value: "fields", label: "Fields" },
  { value: "file", label: "File" },
]

const always: Auto[] = ["rowNumber", "count", "today"]
const inGroups: Auto[] = ["rowNumber", "numberInGroup", "groupNumber", "groupLatin", "groupLetter", "count", "today"]

const noTables: readonly Layout[] = []

function SheetDesigner({ report, form }: { report: Report; form: FormDetail }) {
  const { id } = report.info
  const nepal = useNepal()
  const setup = useSetup(report, form)
  const { history, catalog, mode, setMode } = setup
  const { design, change, amend } = history
  const client = useQueryClient()
  const drawn = useQuery({ ...queries.sheets(id, design), placeholderData: keepPreviousData }).data ?? report
  const sheets = useMemo(() => drawn.sheets.filter((s) => !s.hidden), [drawn])
  const layouts = useMemo(() => drawn.layouts.filter((_, i) => !drawn.sheets[i]?.hidden), [drawn])
  const replaced = useMemo(() => replacedFields(design, sheets), [design, sheets])
  const [tab, setTab] = useState<Tab>("cell")
  const [sheetName, setSheetName] = useState(() => design.sheets.find((s) => sheets.some((v) => v.name === s.name))?.name ?? sheets[0]?.name ?? "")
  const [selected, setSelected] = useState<Place | null>(null)
  const [zoom, changeZoom] = useZoom("zoom", 0.8)

  const view = sheets.find((s) => s.name === sheetName) ?? sheets[0]
  const tables = layouts[sheets.findIndex((s) => s.name === view?.name)] ?? noTables
  const sheet = useMemo(() => sheetIn(design, view?.name ?? ""), [design, view?.name])
  const cell = selected ? cellName(selected.row, selected.col) : null
  const { list, table } = around(sheet, tables, selected?.row ?? null)

  const used = useMemo(() => {
    const cells = whereUsed(sheet)
    return new Map([...cells].map(([key, [first, ...more]]) => [key, more.length > 0 ? `${first} +${more.length}` : (first ?? "")]))
  }, [sheet])

  /** Selects a cell and shows what goes into it. */
  const show = (place: Place) => {
    setSelected(place)
    if (tab !== "file") setTab("cell")
  }

  /**
   * For clicks. With the lists open an empty cell stands for its list, or for the place of a new one;
   * with the fields open one that has some shows them there.
   */
  const select = (place: Place) => {
    const name = cellName(place.row, place.col)
    const parts = sheet.cells[name]?.parts ?? (view && markedCell(view, name, design.blanks.marks)?.parts) ?? []
    const stays = tab === "list" ? !sheet.cells[name] : tab === "fields" && blanksIn(parts).length > 0
    if (stays) setSelected(place)
    else show(place)
  }

  /** Puts something into a cell, then writes it the way the old entries there are written. */
  const place = (part: Part, at: Place) => {
    if (!view) return
    const done = drop(design, view, tables, at, part, partName(part, catalog))
    let next = done.design
    const target = parseCell(done.cell)
    const { lists } = sheetIn(next, view.name)
    const own = listWith(lists, target.row, target.col)
    if (own && sheet.lists.length > 0 && lists.length > sheet.lists.length) {
      toast.done(`Another list starts in row ${own.row}`, { description: "Under “List” you can choose which submissions go into it." })
    }
    const question = part.kind === "field" ? catalog.byKey.get(part.key) : undefined
    const repeat = question?.field.repeat
    if (own && repeat && !own.repeat && !question.key.includes(":")) {
      next = setList(next, view.name, own.row, { repeat })
      const title = catalog.groups.find((g) => g.questions.includes(question))?.title
      toast.done(`The list now has one ${own.across ? "column" : "row"} for every entry of “${title}”`)
    }
    change(() => next)
    show(target)
    if (!question) return
    const rows: [number, number] = own && !own.across ? [own.row, own.lastRow] : [target.row, target.row]
    const cols: [number, number] = own?.across ? [own.across.col, own.across.lastCol] : [target.col, target.col]
    api
      .suggestFormat(id, view.name, rows, cols, question.formUid, question.field.key)
      .then((format) =>
        amend((d) => {
          const content = sheetIn(d, view.name).cells[done.cell]
          // Not when it was changed in the meantime.
          if (!content?.parts.includes(part)) return d
          return setParts(
            d,
            view.name,
            done.cell,
            content.parts.map((p) => (p === part && p.kind === "field" ? { ...p, format } : p)),
          )
        }),
      )
      .catch(() => {})
  }

  const put = (part: Part) => {
    if (mode === "result") setMode("setup")
    if (selected) place(structuredClone(part), selected)
    else toast.done("Click a cell first", { description: "Then click the question again, or drag it onto the cell." })
  }

  const move = (from: string, at: Place) => {
    if (!view) return
    const moved = moveCell(design, view, tables, from, at)
    change(() => moved.design)
    show(parseCell(moved.cell))
  }

  /** The sheet is drawn with its new columns first, so no answer shows in a wrong one meanwhile. */
  const changeColumns = async (next: (design: Design) => Design, to: Place) => {
    await client.ensureQueryData(queries.sheets(id, next(design)))
    change(next)
    show(to)
  }

  /** Selects a cell in the row of a list, or in its column, and stays with the settings of the list. */
  const goTo = (row: number) => {
    const across = sheet.lists.find((l) => l.row === row)?.across
    if (across) return setSelected({ row, col: across.col })
    const filled = Object.keys(sheet.cells)
      .map(parseCell)
      .filter((c) => c.row === row)
    setSelected({ row, col: filled.length > 0 ? Math.min(...filled.map((c) => c.col)) : (selected?.col ?? 1) })
  }

  const startList: SheetEditor["startList"] = async (row, lastRow, instead) => {
    if (!view) return
    try {
      const found = tables.some((t) => t.row === row) ? await api.suggestSheet(id, view.name, row) : null
      const start = found?.lists.length ? found : { lists: [listAt(row, lastRow)], cells: {} }
      change((d) => startIn(d, view.name, start, row, instead))
      setSelected({ row, col: selected?.col ?? 1 })
    } catch (e) {
      toast.problem(e)
    }
  }

  const startAcross: SheetEditor["startAcross"] = async (row, col, instead) => {
    if (!view) return
    try {
      const found = await api.suggestAcross(id, view.name, row, col)
      const start = found.lists.length > 0 ? found : { lists: [listAcross(row, row, col ?? 2)], cells: {} }
      const next = startIn(design, view.name, start, row, instead)
      const own = sheetIn(next, view.name).lists.find((l) => l.across && l.row <= row && row <= l.lastRow)
      change((d) => startIn(d, view.name, start, row, instead))
      if (own?.across) setSelected({ row: own.row, col: own.across.col })
    } catch (e) {
      toast.problem(e)
    }
  }

  const clear = () => {
    if (cell && view && sheet.cells[cell]) change((d) => setCell(d, view.name, cell, null))
  }

  if (!view) {
    return (
      <Page title={report.info.name}>
        <Notice tone="warn">This Excel file has no visible sheet.</Notice>
      </Page>
    )
  }
  const editor: Editor = { report, design, change, catalog, languages: form.schema.languages, used, autos: (list?.group ? inGroups : always).filter((a) => nepal || a !== "groupLetter"), put }
  const inSheet: SheetEditor = {
    sheets,
    layouts,
    replaced,
    showCell: (place) => {
      setSheetName(place.sheet)
      setSelected(parseCell(place.cell))
    },
    view,
    tables,
    sheet,
    list,
    table,
    goTo,
    startList,
    startAcross,
    cell,
    addColumn: async (side, heading) => {
      if (!selected) return
      const add = (d: Design) => addColumn(d, view, tables, selected, side, heading)
      await changeColumns((d) => add(d).design, parseCell(add(design).cell))
    },
    removeColumn: async () => {
      if (selected) await changeColumns((d) => removeColumn(d, view, selected.col), selected)
    },
  }
  const names = sheets.map((s) => s.name)
  return (
    <EditorContext value={editor}>
      <SheetContext value={inSheet}>
        <Frame setup={setup} ready={design.sheets.some((s) => Object.keys(s.cells).length > 0)}>
          {mode === "result" ? (
            <Result report={report} design={design}>
              {(preview) => <ResultSheets preview={preview} zoom={zoom} sheetName={view.name} onSheet={setSheetName} onZoom={changeZoom} />}
            </Result>
          ) : (
            <div {...stylex.props(styles.body)}>
              <QuestionList />
              <div {...stylex.props(styles.center)}>
                <SheetNote />
                <Board zoom={zoom} selected={selected} onSelect={select} onPlace={place} onMove={move} onClear={clear} />
                <SheetTabs
                  names={names}
                  filled={new Set(design.sheets.filter((s) => Object.keys(s.cells).length > 0).map((s) => s.name))}
                  value={view.name}
                  onChange={(name) => {
                    setSheetName(name)
                    setSelected(null)
                  }}
                  onZoom={changeZoom}
                  zoom={zoom}
                />
              </div>
              <Settings tabs={tabs} tab={tab} onTab={setTab}>
                {tab === "cell" && <CellPanel onFields={() => setTab("fields")} />}
                {tab === "list" && <ListPanel key={view.name} />}
                {tab === "fields" && <FieldsPanel />}
                {tab === "file" && <FilePanel />}
              </Settings>
            </div>
          )}
        </Frame>
      </SheetContext>
    </EditorContext>
  )
}

/** What happens with the old entries of a list. */
function replaced(what: "row" | "column", first: number, last: number): string {
  if (last <= first) return ""
  const name = (n: number) => (what === "column" ? columnName(n) : n)
  return last === first + 1 ? ` The old entry in ${what} ${name(last)} is replaced.` : ` The old entries in ${what}s ${name(first + 1)} to ${name(last)} are replaced.`
}

/** One line above the sheet: what happens with it. */
function SheetNote() {
  const { report, design, change, catalog } = useEditor()
  const { sheet, view, tables, list, goTo } = useSheet()
  const [asking, setAsking] = useState(false)
  if (list) {
    const { row, lastRow, across, repeat, filters } = list
    const entries = repeat && catalog.groups.find((g) => g.kind === "repeat" && g.questions[0]?.field.repeat === repeat)?.title
    const several = sheet.lists.length > 1
    return (
      <div {...stylex.props(styles.note, styles.noteLine)}>
        {several && (
          <div {...stylex.props(styles.noteLists)}>
            {sheet.lists.map((l) => (
              <button key={l.row} type="button" title={listTitle(view, sheet.lists, tables, l)} aria-label={`List in ${placeOf(l)}`} aria-pressed={l === list} onClick={() => goTo(l.row)} {...stylex.props(styles.noteButton)}>
                <ListMark list={l} on={l === list} />
              </button>
            ))}
          </div>
        )}
        <p {...stylex.props(styles.noteText)}>
          {several ? (
            `${capital(placeOf(list))}${across ? "," : ""} is written for `
          ) : (
            <>
              <span {...stylex.props(styles.noteRow)}>{across ? columnName(across.col) : row}</span> This {across ? "column" : "row"} is written for{" "}
            </>
          )}
          {entries ? `every entry of “${entries}”` : "every submission"}
          {where(filters, catalog, design.language)}.{replaced(across ? "column" : "row", across?.col ?? row, across?.lastCol ?? lastRow)}
        </p>
        <AskClaude sheet={view.name} rows={!!across} />
      </div>
    )
  }
  if (Object.values(sheet.cells).some((c) => !hasOnlyFields(c))) return null
  const onlyFields = Object.keys(sheet.cells).length > 0
  const guess = async () => {
    setAsking(true)
    try {
      const found = await api.suggestSheet(report.info.id, view.name)
      if (Object.keys(found.cells).length === 0) toast.done("No column was recognised", { description: "Drag the questions onto the cells where their answers go." })
      else change((d) => withSuggested(d, found))
    } catch (e) {
      toast.problem(e)
    } finally {
      setAsking(false)
    }
  }
  return (
    <div {...stylex.props(styles.note)}>
      {onlyFields ? "Only the fields you write yourself are filled in on this sheet. For answers, drag questions onto its cells, or" : "This sheet stays as it is in your file. To fill it, drag questions onto its cells, or"}
      <Button size="sm" icon={WandSparkles} pending={asking} onClick={() => void guess()}>
        Fill in what the app recognises
      </Button>
    </div>
  )
}

/** The sheet, as the place to drop things on. */
function Board({
  zoom,
  selected,
  onSelect,
  onPlace,
  onMove,
  onClear,
}: {
  zoom: number
  selected: Place | null
  onSelect: (at: Place) => void
  onPlace: (part: Part, at: Place) => void
  onMove: (from: string, at: Place) => void
  onClear: () => void
}) {
  const { catalog, design } = useEditor()
  const { view, sheet, tables, list } = useSheet()
  const { marks } = design.blanks
  const grid = useRef<GridHandle>(null)
  const [target, setTarget] = useState<Place | null>(null)

  const landingAt = useEffectEvent((x: number, y: number): Place | null => {
    const at = grid.current?.at(x, y)
    return at ? parseCell(landing(sheet, view, tables, at.row, at.col).cell) : null
  })
  const dropped = useEffectEvent((data: Record<string | symbol, unknown>, x: number, y: number) => {
    const at = grid.current?.at(x, y)
    if (!at || !isDragged(data)) return
    if (data.type === "part") onPlace(structuredClone(data.part), at)
    else onMove(data.cell, at)
    grid.current?.focus()
  })
  useEffect(() => {
    const element = grid.current?.scroller()
    if (!element) return
    const canDrop = ({ source }: { source: { data: Record<string | symbol, unknown> } }) => isDragged(source.data)
    return combine(
      dropTargetForElements({
        element,
        canDrop,
        onDrag: ({ location }) => {
          const { clientX, clientY } = location.current.input
          const next = landingAt(clientX, clientY)
          setTarget((old) => (old?.row === next?.row && old?.col === next?.col ? old : next))
        },
        onDragLeave: () => setTarget(null),
        onDrop: ({ source, location }) => {
          setTarget(null)
          dropped(source.data, location.current.input.clientX, location.current.input.clientY)
        },
      }),
      autoScrollForElements({ element, canScroll: canDrop }),
    )
  }, [])

  const open = useMemo(() => openMarks(sheet, view, tables, marks), [sheet, view, tables, marks])
  const filled = useMemo(() => new Set([...Object.keys(sheet.cells), ...open]), [sheet.cells, open])
  const content = useCallback(
    (name: string, inside: Inside) => {
      const parts = sheet.cells[name]
      if (!parts) return <CellMarks marks={marks} inside={inside} />
      const { row, col } = parseCell(name)
      const Drawn = zoneOf(sheet.lists, row, col) === "list" ? CellChips : CellLine
      return <Drawn cell={name} content={parts} catalog={catalog} inside={inside} />
    },
    [sheet.cells, sheet.lists, catalog, marks],
  )
  const rows = useCallback((row: number) => rowZone(sheet.lists, row), [sheet.lists])
  const columns = useCallback((col: number) => columnZone(list, col), [list])
  const isOld = useCallback((row: number, col: number) => zoneOf(sheet.lists, row, col) === "old", [sheet.lists])
  return (
    <div {...stylex.props(styles.board)}>
      <SheetGrid
        ref={grid}
        sheet={view}
        zoom={zoom}
        selected={selected}
        target={target}
        onSelect={onSelect}
        onKeyDown={(e) => {
          if (e.key === "Delete" || e.key === "Backspace") {
            e.preventDefault()
            onClear()
          }
        }}
        filled={filled}
        content={content}
        rowZone={rows}
        columnZone={columns}
        isOld={isOld}
      />
    </div>
  )
}

function SheetTabs({ names, filled, value, onChange, zoom, onZoom }: { names: string[]; filled?: ReadonlySet<string>; value: string; onChange: (name: string) => void; zoom: number; onZoom: (step: number) => void }) {
  return (
    <BottomBar zoom={zoom} onZoom={onZoom}>
      <div role="tablist" aria-label="Sheets" {...stylex.props(styles.sheetList)}>
        {names.map((name) => (
          <button key={name} type="button" role="tab" aria-selected={name === value} onClick={() => onChange(name)} {...stylex.props(styles.sheet, name === value && styles.sheetOn)}>
            {filled?.has(name) && <span role="img" aria-label="Filled in" {...stylex.props(styles.dot)} />}
            {name}
          </button>
        ))}
      </div>
    </BottomBar>
  )
}

function ResultSheets({ preview, sheetName, onSheet, zoom, onZoom }: { preview: Preview; sheetName: string; onSheet: (name: string) => void; zoom: number; onZoom: (step: number) => void }) {
  const sheets = preview.sheets.filter((s) => !s.hidden)
  const shown = sheets.find((s) => s.name === sheetName) ?? sheets[0]
  const [selected, setSelected] = useState<Place | null>(null)
  if (!shown) return null
  return (
    <>
      <div {...stylex.props(styles.board)}>
        <SheetGrid key={shown.name} sheet={shown} zoom={zoom} selected={selected} onSelect={setSelected} />
      </div>
      <SheetTabs names={sheets.map((s) => s.name)} value={shown.name} onChange={onSheet} zoom={zoom} onZoom={onZoom} />
    </>
  )
}

const styles = stylex.create({
  body: { display: "flex", flexGrow: 1, minHeight: 0 },
  center: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, minHeight: 0 },
  board: { flexGrow: 1, minHeight: 0 },
  note: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[2], minHeight: 38, flexShrink: 0, paddingInline: space[3], paddingBlock: space[1], fontSize: font.ui, color: colors.mutedForeground, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  noteLine: { flexWrap: "nowrap" },
  noteText: { flexGrow: 1, minWidth: 0, paddingBlock: 4, lineHeight: 1.6 },
  noteRow: { paddingInline: 7, paddingBlock: 1, borderRadius: radius.full, fontSize: font.xs, fontWeight: 700, color: "white", backgroundColor: "#1f7a45" },
  noteLists: { display: "flex", flexShrink: 0, gap: space[1] },
  noteButton: { display: "flex", borderRadius: radius.full, cursor: "pointer", outline: "none", boxShadow: { default: null, ":hover": "0 0 0 1px #1f7a45", ":focus-visible": `0 0 0 2px ${colors.ring}` } },
  sheetList: { display: "flex", flexGrow: 1, minWidth: 0, gap: 2, overflowX: "auto", scrollbarWidth: "none" },
  sheet: {
    display: "inline-flex",
    alignItems: "center",
    flexShrink: 0,
    gap: space[1.5],
    height: 28,
    paddingInline: space[3],
    borderRadius: radius.full,
    fontSize: font.ui,
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  sheetOn: { fontWeight: 600, color: colors.foreground, backgroundColor: colors.muted },
  dot: { width: 7, height: 7, borderRadius: radius.full, backgroundColor: colors.primary },
})
