import { autoScrollForElements } from "@atlaskit/pragmatic-drag-and-drop-auto-scroll/element"
import { dropTargetForElements } from "@atlaskit/pragmatic-drag-and-drop/element/adapter"
import { combine } from "@atlaskit/pragmatic-drag-and-drop/utils/combine"
import * as stylex from "@stylexjs/stylex"
import { useHotkey } from "@tanstack/react-hotkeys"
import { keepPreviousData, useQueries, useQuery } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { Eye, FileSpreadsheet, Redo2, SlidersHorizontal, Undo2, WandSparkles, ZoomIn, ZoomOut } from "lucide-react"
import { useCallback, useEffect, useEffectEvent, useMemo, useRef, useState } from "react"

import { HeaderTools } from "@/components/app-header"
import { useRun } from "@/components/run"
import { type GridHandle, type Place, SheetGrid } from "@/components/sheet-grid"
import { Button } from "@/components/ui/button"
import { Segmented } from "@/components/ui/controls"
import { Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { Page } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { Design } from "@/lib/bindings/Design"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Part } from "@/lib/bindings/Part"
import type { Report } from "@/lib/bindings/Report"
import { changeSheet, drop, landing, moveCell, setCell, setList, sheetIn, zoneOf } from "@/lib/design"
import { cellName, parseCell } from "@/lib/format"
import { catalogOf, groupsOf } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { CellPanel } from "./cell-panel"
import { CellChips } from "./chips"
import { type Editor, EditorContext, useEditor } from "./context"
import { isDragged } from "./drag"
import { FilePanel } from "./file-panel"
import { useDesignHistory } from "./history"
import { ListPanel } from "./list-panel"
import { QuestionList } from "./question-list"
import { SidePanel, StripButton } from "./side-panel"

const route = getRouteApi("/reports/$id/design")

export function Designer() {
  const { id } = route.useParams()
  const report = useQuery(queries.report(id))
  const form = useQuery({ ...queries.form(report.data?.info.formUid ?? ""), enabled: !!report.data })
  const error = report.error ?? form.error
  if (error) {
    return (
      <Page narrow title="This report cannot be opened">
        <ProblemNotice error={error} action={<Button onClick={() => void (report.error ? report.refetch() : form.refetch())}>Try again</Button>} />
      </Page>
    )
  }
  if (!report.data || !form.data) {
    return (
      <Page narrow title="Opening the report">
        <ProgressBar label="Reading the form and the Excel file…" value={null} />
      </Page>
    )
  }
  // A new file means a new page: what was selected may not exist in it.
  return <Loaded key={`${id}-${report.data.info.templateName}-${report.data.sheets.length}`} report={report.data} form={form.data} />
}

type Tab = "cell" | "list" | "file"

const tabs: { value: Tab; label: string }[] = [
  { value: "cell", label: "Cell" },
  { value: "list", label: "List" },
  { value: "file", label: "File" },
]

const ZOOMS = [0.5, 0.65, 0.8, 1, 1.25, 1.5]

function Loaded({ report, form }: { report: Report; form: FormDetail }) {
  const { id } = report.info
  const history = useDesignHistory(id, report.design)
  const { design, change, amend } = history
  const run = useRun()
  const sheets = report.sheets.filter((s) => !s.hidden)
  const [mode, setMode] = useState<"setup" | "result">("setup")
  const [tab, setTab] = useState<Tab>("cell")
  const [sheetName, setSheetName] = useState(() => design.sheets.find((s) => sheets.some((v) => v.name === s.name))?.name ?? sheets[0]?.name ?? "")
  const [selected, setSelected] = useState<Place | null>(null)
  const [zoom, setZoom] = useState(() => Number(localStorage.getItem("zoom")) || 0.8)

  const linked = useQueries({ queries: design.links.map((l) => queries.form(l.formUid)) })
  const catalog = useMemo(
    () => catalogOf([...groupsOf(form, design.language), ...design.links.flatMap((l, i) => (linked[i]?.data ? groupsOf(linked[i].data, design.language, l) : []))]),
    [form, design.language, design.links, linked],
  )

  const view = sheets.find((s) => s.name === sheetName) ?? sheets[0]
  const layout = report.layouts[report.sheets.findIndex((s) => s.name === view?.name)] ?? null
  const sheet = useMemo(() => sheetIn(design, view?.name ?? ""), [design, view?.name])
  const cell = selected ? cellName(selected.row, selected.col) : null

  const changeZoom = (step: number) => {
    const next = ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, ZOOMS.findIndex((z) => z >= zoom) + step))] ?? 1
    setZoom(next)
    localStorage.setItem("zoom", String(next))
  }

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

  const clear = () => {
    if (cell && view && sheet.cells[cell]) change((d) => setCell(d, view.name, cell, null))
  }

  const start = async () => {
    await history.flush()
    run({ id, name: report.info.name })
  }

  useHotkey("Mod+Z", () => history.undo?.(), { ignoreInputs: true })
  useHotkey("Mod+Shift+Z", () => history.redo?.(), { ignoreInputs: true })
  useHotkey("Mod+Y", () => history.redo?.(), { ignoreInputs: true })
  useHotkey("Mod+S", () => void history.flush().then(() => toast.done("Everything is saved")))

  if (!view) {
    return (
      <Page narrow title={report.info.name}>
        <Notice tone="warn">This Excel file has no visible sheet.</Notice>
      </Page>
    )
  }
  const editor: Editor = { report, design, change, catalog, view, layout, sheet, cell, put, languages: form.schema.languages }
  const cells = design.sheets.reduce((n, s) => n + Object.keys(s.cells).length, 0)
  return (
    <EditorContext value={editor}>
      <div {...stylex.props(styles.page)}>
        <HeaderTools>
          <span aria-live="polite" {...stylex.props(styles.saved)}>
            {history.saving ? "Saving…" : "Saved"}
          </span>
          <IconButton variant="ghost" icon={Undo2} label="Undo" shortcut="Mod+Z" disabled={!history.undo} onClick={() => history.undo?.()} />
          <IconButton variant="ghost" icon={Redo2} label="Redo" shortcut="Mod+Shift+Z" disabled={!history.redo} onClick={() => history.redo?.()} />
          <Segmented
            label="View"
            value={mode}
            onChange={setMode}
            options={[
              { value: "setup", label: "Set up", icon: SlidersHorizontal },
              { value: "result", label: "See the result", icon: Eye },
            ]}
          />
          <Button variant="primary" size="sm" icon={FileSpreadsheet} disabled={cells === 0} onClick={() => void start()}>
            Create Excel file
          </Button>
        </HeaderTools>
        {mode === "result" ? (
          <Result design={design} zoom={zoom} sheetName={view.name} onSheet={setSheetName} onZoom={changeZoom} />
        ) : (
          <div {...stylex.props(styles.body)}>
            <QuestionList />
            <div {...stylex.props(styles.center)}>
              <SheetNote />
              <Board zoom={zoom} selected={selected} onSelect={select} onPlace={place} onMove={move} onClear={clear} />
              <SheetTabs
                names={sheets.map((s) => s.name)}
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
            <SidePanel
              side="right"
              label="Settings"
              shortcut="]"
              width={312}
              strip={tabs.map((t) => (
                <StripButton key={t.value} side="right" onClick={() => setTab(t.value)}>
                  {t.label}
                </StripButton>
              ))}
            >
              <div {...stylex.props(styles.tabs)}>
                <Segmented
                  full
                  label="Settings of"
                  value={tab}
                  onChange={setTab}
                  options={tabs}
                />
              </div>
              <div {...stylex.props(styles.panelBody)}>
                {tab === "cell" && <CellPanel />}
                {tab === "list" && <ListPanel key={view.name} />}
                {tab === "file" && <FilePanel />}
              </div>
            </SidePanel>
          </div>
        )}
      </div>
    </EditorContext>
  )
}

/** One line above the sheet: what happens with it. */
function SheetNote() {
  const { sheet, view, report, change, catalog } = useEditor()
  const [asking, setAsking] = useState(false)
  if (sheet.list || Object.keys(sheet.cells).length > 0) {
    if (!sheet.list) return null
    const { row, lastRow, repeat } = sheet.list
    const entries = repeat && catalog.groups.find((g) => g.kind === "repeat" && g.questions[0]?.field.repeat === repeat)?.title
    return (
      <p {...stylex.props(styles.note, styles.noteLine)}>
        <span {...stylex.props(styles.noteRow)}>{row}</span> This row is written for {entries ? `every entry of “${entries}”` : "every submission"}.{lastRow === row + 1 && ` The old entry in row ${lastRow} is replaced.`}
        {lastRow > row + 1 && ` The old entries in rows ${row + 1} to ${lastRow} are replaced.`}
      </p>
    )
  }
  const guess = async () => {
    setAsking(true)
    try {
      const found = await api.suggestSheet(report.info.id, view.name)
      if (Object.keys(found.cells).length === 0) toast.done("No column was recognised", { description: "Drag the questions onto the cells where their answers go." })
      else change((d) => changeSheet(d, view.name, () => found))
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
  const { view, sheet, layout, catalog } = useEditor()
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
    <div {...stylex.props(styles.sheets)}>
      <div role="tablist" aria-label="Sheets" {...stylex.props(styles.sheetList)}>
        {names.map((name) => (
          <button key={name} type="button" role="tab" aria-selected={name === value} onClick={() => onChange(name)} {...stylex.props(styles.sheet, name === value && styles.sheetOn)}>
            {filled?.has(name) && <span role="img" aria-label="Filled in" {...stylex.props(styles.dot)} />}
            {name}
          </button>
        ))}
      </div>
      <IconButton variant="ghost" icon={ZoomOut} label="Smaller" side="top" onClick={() => onZoom(-1)} />
      <span {...stylex.props(styles.zoom)}>{Math.round(zoom * 100)}%</span>
      <IconButton variant="ghost" icon={ZoomIn} label="Larger" side="top" onClick={() => onZoom(1)} />
    </div>
  )
}

/** The first file as it would be made now, from the answers downloaded last. */
function Result({ design, sheetName, onSheet, zoom, onZoom }: { design: Design; sheetName: string; onSheet: (name: string) => void; zoom: number; onZoom: (step: number) => void }) {
  const { report } = useEditor()
  const preview = useQuery({ ...queries.preview(report.info.id, design), placeholderData: keepPreviousData })
  const { data } = preview
  const sheets = data?.sheets.filter((s) => !s.hidden) ?? []
  const shown = sheets.find((s) => s.name === sheetName) ?? sheets[0]
  const [selected, setSelected] = useState<Place | null>(null)
  return (
    <div {...stylex.props(styles.center)}>
      {preview.isPending && (
        <div {...stylex.props(styles.pad)}>
          <ProgressBar label="Making the file…" value={null} />
        </div>
      )}
      {preview.error && (
        <div {...stylex.props(styles.pad)}>
          <ProblemNotice error={preview.error} action={<Button onClick={() => void preview.refetch()}>Try again</Button>} />
        </div>
      )}
      {data && !preview.error && (
        <>
          <p {...stylex.props(styles.note)}>
            {shown ? (
              <>
                <b {...stylex.props(styles.fileName)}>{data.fileName}</b>
                {data.outcome.used} of {data.outcome.total} submissions{data.moreFiles && ", in several files. This is the first one"}. Made from the answers downloaded last time.
              </>
            ) : data.outcome.total === 0 ? (
              "This form has no submissions yet."
            ) : (
              "No submission matches the conditions of this report."
            )}
          </p>
          {data.outcome.warnings.length > 0 && (
            <div {...stylex.props(styles.pad)}>
              <Notice tone="warn">
                {data.outcome.warnings.map((w) => (
                  <p key={w}>{w}</p>
                ))}
              </Notice>
            </div>
          )}
          {shown && (
            <>
              <div {...stylex.props(styles.board)}>
                <SheetGrid key={shown.name} sheet={shown} zoom={zoom} selected={selected} onSelect={setSelected} />
              </div>
              <SheetTabs names={sheets.map((s) => s.name)} value={shown.name} onChange={onSheet} zoom={zoom} onZoom={onZoom} />
            </>
          )}
        </>
      )}
    </div>
  )
}

const styles = stylex.create({
  page: { display: "flex", flexDirection: "column", height: "100%" },
  saved: { marginInlineEnd: space[1], fontSize: font.xs, color: colors.mutedForeground },
  body: { display: "flex", flexGrow: 1, minHeight: 0 },
  center: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, minHeight: 0 },
  board: { flexGrow: 1, minHeight: 0 },
  note: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[2], minHeight: 38, flexShrink: 0, paddingInline: space[3], paddingBlock: space[1], fontSize: font.ui, color: colors.mutedForeground, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  noteLine: { display: "block", lineHeight: 1.6, paddingBlock: 8 },
  noteRow: { paddingInline: space[1.5], borderRadius: radius.sm, fontSize: font.xs, fontWeight: 700, color: "white", backgroundColor: "#1f7a45" },
  fileName: { fontWeight: 600, color: colors.foreground },
  pad: { padding: space[3] },
  sheets: { display: "flex", alignItems: "center", gap: space[1], flexShrink: 0, height: 38, paddingInline: space[2], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
  sheetList: { display: "flex", flexGrow: 1, minWidth: 0, gap: 2, overflowX: "auto", scrollbarWidth: "none" },
  sheet: {
    display: "inline-flex",
    alignItems: "center",
    flexShrink: 0,
    gap: space[1.5],
    height: 28,
    paddingInline: space[2.5],
    borderRadius: radius.sm,
    fontSize: font.ui,
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  sheetOn: { fontWeight: 600, color: colors.foreground, backgroundColor: colors.muted },
  dot: { width: 7, height: 7, borderRadius: radius.full, backgroundColor: colors.primary },
  zoom: { width: 40, textAlign: "center", fontSize: font.xs, color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
  tabs: { paddingTop: 8, paddingInlineStart: 38, paddingInlineEnd: space[3] },
  panelBody: { flexGrow: 1, minHeight: 0, overflowY: "auto", padding: space[3], paddingTop: space[4] },
})
