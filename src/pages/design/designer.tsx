import { autoScrollForElements } from "@atlaskit/pragmatic-drag-and-drop-auto-scroll/element"
import { dropTargetForElements } from "@atlaskit/pragmatic-drag-and-drop/element/adapter"
import { combine } from "@atlaskit/pragmatic-drag-and-drop/utils/combine"
import * as stylex from "@stylexjs/stylex"
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { WandSparkles } from "lucide-react"
import { useCallback, useEffect, useEffectEvent, useMemo, useRef, useState } from "react"

import { useNepal } from "@/components/country"
import { type GridHandle, type Place, SheetGrid } from "@/components/sheet-grid"
import { Button } from "@/components/ui/button"
import { Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { Auto } from "@/lib/bindings/Auto"
import type { Design } from "@/lib/bindings/Design"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Part } from "@/lib/bindings/Part"
import type { Preview } from "@/lib/bindings/Preview"
import type { Report } from "@/lib/bindings/Report"
import { addColumn, changeSheet, drop, landing, moveCell, removeColumn, setCell, setList, sheetIn, whereUsed, zoneOf } from "@/lib/design"
import { cellName, parseCell } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { AskClaude } from "./ask-claude"
import { CellPanel } from "./cell-panel"
import { CellChips } from "./chips"
import { type Editor, EditorContext, SheetContext, type SheetEditor, useEditor, useSheet } from "./context"
import { isDragged } from "./drag"
import { FilePanel } from "./file-panel"
import { BottomBar, Frame, Result, Settings, useSetup, useZoom } from "./frame"
import { ListPanel } from "./list-panel"
import { QuestionList } from "./question-list"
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

type Tab = "cell" | "list" | "file"

const tabs: { value: Tab; label: string }[] = [
  { value: "cell", label: "Cell" },
  { value: "list", label: "List" },
  { value: "file", label: "File" },
]

const always: Auto[] = ["rowNumber", "count", "today"]
const inGroups: Auto[] = ["rowNumber", "numberInGroup", "groupNumber", "groupLatin", "groupLetter", "count", "today"]

function SheetDesigner({ report, form }: { report: Report; form: FormDetail }) {
  const { id } = report.info
  const nepal = useNepal()
  const setup = useSetup(report, form)
  const { history, catalog, mode, setMode } = setup
  const { design, change, amend } = history
  const client = useQueryClient()
  const drawn = useQuery({ ...queries.sheets(id, design), placeholderData: keepPreviousData }).data ?? report
  const sheets = drawn.sheets.filter((s) => !s.hidden)
  const [tab, setTab] = useState<Tab>("cell")
  const [sheetName, setSheetName] = useState(() => design.sheets.find((s) => sheets.some((v) => v.name === s.name))?.name ?? sheets[0]?.name ?? "")
  const [selected, setSelected] = useState<Place | null>(null)
  const [zoom, changeZoom] = useZoom("zoom", 0.8)

  const view = sheets.find((s) => s.name === sheetName) ?? sheets[0]
  const layout = drawn.layouts[drawn.sheets.findIndex((s) => s.name === view?.name)] ?? null
  const sheet = useMemo(() => sheetIn(design, view?.name ?? ""), [design, view?.name])
  const cell = selected ? cellName(selected.row, selected.col) : null

  const used = useMemo(() => {
    const cells = whereUsed(sheet)
    return new Map([...cells].map(([key, [first, ...more]]) => [key, more.length > 0 ? `${first} +${more.length}` : (first ?? "")]))
  }, [sheet])

  const select = (place: Place) => {
    setSelected(place)
    if (tab !== "file") setTab("cell")
  }

  /** Puts something into a cell, then writes it the way the old entries there are written. */
  const place = (part: Part, at: Place) => {
    if (!view) return
    const done = drop(design, view, layout, at, part)
    let next = done.design
    const target = parseCell(done.cell)
    const list = sheetIn(next, view.name).list
    const inList = zoneOf(list, target.row) === "list"
    const question = part.kind === "field" ? catalog.byKey.get(part.key) : undefined
    const repeat = question?.field.repeat
    if (inList && repeat && !list?.repeat && !question.key.includes(":")) {
      next = setList(next, view.name, { repeat })
      const title = catalog.groups.find((g) => g.questions.includes(question))?.title
      toast.done(`The list now has one row for every entry of “${title}”`)
    }
    change(() => next)
    select(target)
    if (!question) return
    const rows: [number, number] = inList && list ? [list.row, list.lastRow] : [target.row, target.row]
    api
      .suggestFormat(id, view.name, rows, target.col, question.formUid, question.field.key)
      .then((format) =>
        amend((d) => {
          const content = sheetIn(d, view.name).cells[done.cell]
          // Not when it was changed in the meantime.
          if (!content?.parts.includes(part)) return d
          return setCell(d, view.name, done.cell, { parts: content.parts.map((p) => (p === part && p.kind === "field" ? { ...p, format } : p)) })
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
    const moved = moveCell(design, view, layout, from, at)
    change(() => moved.design)
    select(parseCell(moved.cell))
  }

  /** The sheet is drawn with its new columns first, so no answer shows in a wrong one meanwhile. */
  const changeColumns = async (next: (design: Design) => Design, to: Place) => {
    await client.ensureQueryData(queries.sheets(id, next(design)))
    change(next)
    select(to)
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
  const editor: Editor = { report, design, change, catalog, languages: form.schema.languages, used, autos: (sheet.list?.group ? inGroups : always).filter((a) => nepal || a !== "groupLetter"), put }
  const inSheet: SheetEditor = {
    view,
    layout,
    sheet,
    cell,
    addColumn: async (side, heading) => {
      if (!selected) return
      const add = (d: Design) => addColumn(d, view, layout, selected.col, side, heading)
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
                {tab === "cell" && <CellPanel />}
                {tab === "list" && <ListPanel key={view.name} />}
                {tab === "file" && <FilePanel />}
              </Settings>
            </div>
          )}
        </Frame>
      </SheetContext>
    </EditorContext>
  )
}

/** One line above the sheet: what happens with it. */
function SheetNote() {
  const { report, change, catalog } = useEditor()
  const { sheet, view } = useSheet()
  const [asking, setAsking] = useState(false)
  if (sheet.list || Object.keys(sheet.cells).length > 0) {
    if (!sheet.list) return null
    const { row, lastRow, repeat } = sheet.list
    const entries = repeat && catalog.groups.find((g) => g.kind === "repeat" && g.questions[0]?.field.repeat === repeat)?.title
    return (
      <div {...stylex.props(styles.note, styles.noteLine)}>
        <p {...stylex.props(styles.noteText)}>
          <span {...stylex.props(styles.noteRow)}>{row}</span> This row is written for {entries ? `every entry of “${entries}”` : "every submission"}.{lastRow === row + 1 && ` The old entry in row ${lastRow} is replaced.`}
          {lastRow > row + 1 && ` The old entries in rows ${row + 1} to ${lastRow} are replaced.`}
        </p>
        <AskClaude sheet={view.name} />
      </div>
    )
  }
  const guess = async () => {
    setAsking(true)
    try {
      const found = await api.suggestSheet(report.info.id, view.name)
      if (Object.keys(found.cells).length === 0) toast.done("No column was recognised", { description: "Drag the questions onto the cells where their answers go." })
      else change((d) => changeSheet(d, view.name, (s) => ({ ...found, added: s.added })))
    } catch (e) {
      toast.problem(e)
    } finally {
      setAsking(false)
    }
  }
  return (
    <div {...stylex.props(styles.note)}>
      This sheet stays as it is in your file. To fill it, drag questions onto its cells, or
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
  const { catalog } = useEditor()
  const { view, sheet, layout } = useSheet()
  const grid = useRef<GridHandle>(null)
  const [target, setTarget] = useState<Place | null>(null)

  const landingAt = useEffectEvent((x: number, y: number): Place | null => {
    const at = grid.current?.at(x, y)
    return at ? parseCell(landing(sheet, view, layout, at.row, at.col).cell) : null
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

  const filled = useMemo(() => new Set(Object.keys(sheet.cells)), [sheet.cells])
  const content = useCallback(
    (name: string) => {
      const inside = sheet.cells[name]
      return inside && <CellChips cell={name} content={inside} catalog={catalog} zoom={zoom} />
    },
    [sheet.cells, catalog, zoom],
  )
  const zone = useCallback((row: number) => zoneOf(sheet.list, row), [sheet.list])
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
        zone={zone}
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
