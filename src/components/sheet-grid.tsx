// Draws a sheet of an Excel file the way Excel shows it. The paper stays white in dark mode:
// the colours in the file were chosen for it.
import * as stylex from "@stylexjs/stylex"
import { defaultRangeExtractor, useVirtualizer } from "@tanstack/react-virtual"
import type { KeyboardEvent, MouseEvent, ReactNode, Ref } from "react"
import { memo, useCallback, useImperativeHandle, useLayoutEffect, useMemo, useRef } from "react"

import type { CellStyle } from "@/lib/bindings/CellStyle"
import type { RowView } from "@/lib/bindings/RowView"
import type { SheetView } from "@/lib/bindings/SheetView"
import { anchorOf, type Zone } from "@/lib/design"
import { cellName, columnName } from "@/lib/format"

export type Place = { row: number; col: number }

/** A cell as the file has it, for what is drawn in it. `room`: how far its text may run on over the next cells. */
export type Inside = { text: string; look: CellStyle | undefined; zoom: number; width: number; room: number; height: number }

export type GridHandle = {
  /** The cell under a point of the window. */
  at: (x: number, y: number) => Place | null
  scroller: () => HTMLDivElement | null
  focus: () => void
}

type Props = {
  sheet: SheetView
  zoom: number
  ref?: Ref<GridHandle>
  selected?: Place | null
  /** The cell something is dragged over. */
  target?: Place | null
  onSelect?: (place: Place) => void
  onKeyDown?: (event: KeyboardEvent) => void
  /** What to draw in a filled cell instead of its text, in the look of that cell. Another function draws them all again. */
  content?: (cell: string, inside: Inside) => ReactNode
  filled?: ReadonlySet<string>
  /** What whole rows and columns turn into, to mark their numbers and letters. */
  rowZone?: (row: number) => Zone
  columnZone?: (col: number) => Zone
  /** Whether a cell has an old entry, which will be replaced. */
  isOld?: (row: number, col: number) => boolean
}

const HEAD = 24
const GUTTER = 44
/** Empty columns and rows after the last used one, so there is somewhere to go. */
const EXTRA_COLUMNS = 3
const EXTRA_ROWS = 6
const EXTRA_WIDTH = 72
const EXTRA_HEIGHT = 20

export function SheetGrid({ sheet, zoom, ref, selected, target, onSelect, onKeyDown, content, filled, rowZone, columnZone, isOld }: Props) {
  const scroller = useRef<HTMLDivElement>(null)
  const paper = useRef<HTMLDivElement>(null)

  const { lefts, rows, tall } = useMemo(() => {
    const lefts = [0]
    for (const width of [...sheet.columns, ...Array<number>(EXTRA_COLUMNS).fill(EXTRA_WIDTH)]) lefts.push((lefts.at(-1) ?? 0) + width)
    const known = new Map(sheet.rows.map((r) => [r.row, r]))
    const last = Math.max(sheet.rows.at(-1)?.row ?? 0, 12) + EXTRA_ROWS
    // The rows given are the ones that are not hidden; between them are only empty ones.
    const rows: RowView[] = []
    for (let row = 1; row <= last; row++) rows.push(known.get(row) ?? { row, height: EXTRA_HEIGHT, cells: [] })
    const tall = rows.flatMap((r, i) => {
      const most = Math.max(1, ...r.cells.map((c) => c.span?.[1] ?? 1))
      return most > 1 ? [{ from: i, to: i + most - 1 }] : []
    })
    return { lefts, rows, tall }
  }, [sheet])

  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (i) => (rows[i]?.height ?? EXTRA_HEIGHT) * zoom,
    overscan: 8,
    scrollMargin: 0,
    // A cell merged over many rows is drawn by its first row, also when that one is out of sight.
    rangeExtractor: useCallback(
      (range: Parameters<typeof defaultRangeExtractor>[0]) => {
        const shown = defaultRangeExtractor(range)
        const first = shown[0] ?? 0
        const above = tall.filter((t) => t.from < first && t.to >= first).map((t) => t.from)
        return [...above, ...shown]
      },
      [tall],
    ),
  })
  // Sizes come from `estimateSize`, which Virtual otherwise reads only once.
  useLayoutEffect(() => virtual.measure(), [virtual, zoom, rows])

  const at = useCallback(
    (x: number, y: number): Place | null => {
      const box = paper.current?.getBoundingClientRect()
      if (!box) return null
      const left = (x - box.left) / zoom
      const top = y - box.top
      if (left < 0 || top < 0) return null
      const col = lefts.findIndex((l) => l > left)
      const index = virtual.getVirtualItemForOffset(top)?.index
      if (col < 1 || index === undefined) return null
      return anchorOf(sheet, rows[index]?.row ?? 1, col)
    },
    [lefts, rows, sheet, virtual, zoom],
  )
  useImperativeHandle(ref, () => ({ at, scroller: () => scroller.current, focus: () => scroller.current?.focus({ preventScroll: true }) }), [at])

  const width = (lefts.at(-1) ?? 0) * zoom

  // Keeps the selected cell in sight when it moves by keyboard.
  const moved = useRef(selected)
  useLayoutEffect(() => {
    const box = scroller.current
    if (!selected || !box || (moved.current?.row === selected.row && moved.current.col === selected.col)) return
    moved.current = selected
    virtual.scrollToIndex(selected.row - 1, { align: "auto" })
    const left = (lefts[selected.col - 1] ?? 0) * zoom
    const right = (lefts[selected.col] ?? 0) * zoom
    if (left < box.scrollLeft) box.scrollLeft = left
    else if (right > box.scrollLeft + box.clientWidth - GUTTER) box.scrollLeft = right - box.clientWidth + GUTTER
  }, [selected, lefts, virtual, zoom])

  const press = (event: MouseEvent) => {
    if (event.button !== 0 || !onSelect) return
    const place = at(event.clientX, event.clientY)
    if (place) onSelect(place)
  }
  const keys = (event: KeyboardEvent) => {
    const step = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[event.key]
    if (step && selected && onSelect && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault()
      const span = rows[selected.row - 1]?.cells.find((c) => c.col === selected.col)?.span ?? [1, 1]
      const [down = 0, right = 0] = step
      onSelect(
        anchorOf(
          sheet,
          Math.min(rows.length, Math.max(1, selected.row + (down > 0 ? span[1] : down))),
          Math.min(lefts.length - 1, Math.max(1, selected.col + (right > 0 ? span[0] : right))),
        ),
      )
      return
    }
    onKeyDown?.(event)
  }

  const items = virtual.getVirtualItems()
  const area = (place: Place) => {
    const row = rows[place.row - 1]
    const span = row?.cells.find((c) => c.col === place.col)?.span ?? [1, 1]
    const top = virtual.measurementsCache[place.row - 1]?.start ?? 0
    const bottom = virtual.measurementsCache[Math.min(rows.length, place.row + span[1] - 1) - 1]?.end ?? top
    const left = (lefts[place.col - 1] ?? 0) * zoom
    return { top, height: bottom - top, left, width: (lefts[place.col - 1 + span[0]] ?? left) * zoom - left }
  }

  return (
    <div
      ref={scroller}
      role="grid"
      aria-label={`Sheet ${sheet.name}`}
      aria-activedescendant={selected ? `cell-${cellName(selected.row, selected.col)}` : undefined}
      tabIndex={0}
      onKeyDown={keys}
      {...stylex.props(styles.scroller)}
    >
      <div {...stylex.props(styles.head)} style={{ width: width + GUTTER }}>
        <div {...stylex.props(styles.corner)} />
        {lefts.slice(0, -1).map((left, i) => (
          <div
            key={columnName(i + 1)}
            {...stylex.props(styles.column, zones[columnZone?.(i + 1) ?? "fixed"], selected?.col === i + 1 && styles.headOn)}
            style={{ left: GUTTER + left * zoom, width: ((lefts[i + 1] ?? 0) - left) * zoom }}
          >
            {(lefts[i + 1] ?? 0) - left > 14 && columnName(i + 1)}
          </div>
        ))}
      </div>
      <div {...stylex.props(styles.body)} style={{ width: width + GUTTER, height: virtual.getTotalSize() }}>
        <div {...stylex.props(styles.gutter)}>
          {items.map((v) => {
            const row = rows[v.index]?.row ?? 0
            const kind = rowZone?.(row) ?? "fixed"
            return (
              <div key={v.key} {...stylex.props(styles.number, zones[kind], selected?.row === row && styles.headOn)} style={{ top: v.start, height: v.size }}>
                {row}
              </div>
            )
          })}
        </div>
        <div ref={paper} onMouseDown={press} {...stylex.props(styles.paper)} style={{ width }}>
          {lefts.slice(1).map((left) => (
            <div key={left} {...stylex.props(styles.line)} style={{ left: left * zoom - 1 }} />
          ))}
          {items.map((v) => {
            const row = rows[v.index]
            if (!row) return null
            return (
              <Row
                key={v.key}
                row={row}
                top={v.start}
                height={v.size}
                lefts={lefts}
                rows={rows}
                looks={sheet.styles}
                zoom={zoom}
                isOld={isOld}
                content={content}
                filled={filled}
              />
            )
          })}
          {sheet.pictures.map((p, i) => {
            const row = virtual.measurementsCache[p.row - 1]
            const first = items[0]?.index ?? 0
            // A few rows more, for one that hangs over from above.
            if (!row || row.index < first - 12 || row.index > (items.at(-1)?.index ?? 0)) return null
            const size = { width: p.width * zoom, height: p.height * zoom }
            return <img key={i} alt="" src={p.source} {...stylex.props(styles.picture)} style={{ ...size, top: row.start + p.top * zoom, left: ((lefts[p.col - 1] ?? 0) + p.left) * zoom }} />
          })}
          {selected && <div {...stylex.props(styles.selection)} style={area(selected)} />}
          {target && <div {...stylex.props(styles.target)} style={area(target)} />}
        </div>
      </div>
    </div>
  )
}

type RowProps = {
  row: RowView
  top: number
  height: number
  lefts: number[]
  rows: RowView[]
  looks: CellStyle[]
  zoom: number
  isOld?: (row: number, col: number) => boolean
  content?: Props["content"]
  filled?: ReadonlySet<string>
}

const Row = memo(function Row({ row, top, height, lefts, rows, looks, zoom, isOld, content, filled }: RowProps) {
  const drawn = new Set(row.cells.map((c) => c.col))
  const cells = [...row.cells]
  // Mapped cells that are empty in the template.
  for (const name of filled ?? []) {
    const match = /^([A-Z]+)(\d+)$/.exec(name)
    if (!match?.[1] || Number(match[2]) !== row.row) continue
    const col = [...match[1]].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0)
    if (!drawn.has(col)) cells.push({ col, text: "", style: -1 })
  }
  return (
    <div role="row" aria-rowindex={row.row} {...stylex.props(styles.row)} style={{ top, height }}>
      {cells.map((c) => {
        const name = cellName(row.row, c.col)
        const look = looks[c.style]
        const [across, down] = c.span ?? [1, 1]
        const left = (lefts[c.col - 1] ?? 0) * zoom
        const width = (lefts[c.col - 1 + across] ?? lefts.at(-1) ?? 0) * zoom - left
        let tall = height
        for (let i = 1; i < down; i++) tall += (rows[row.row - 1 + i]?.height ?? 0) * zoom
        const own: Inside = { text: c.text, look, zoom, width, room: c.span || look?.wrap ? 0 : roomAfter(row, c.col, lefts, zoom), height: tall }
        const inside = filled?.has(name) ? content?.(name, own) : undefined
        const [topLine, rightLine, bottomLine, leftLine] = look?.borders ?? [false, false, false, false]
        return (
          <div
            key={c.col}
            id={`cell-${name}`}
            role="gridcell"
            aria-colindex={c.col}
            {...stylex.props(styles.cell, !!c.span && styles.merged, down > 1 && styles.tall, isOld?.(row.row, c.col) && styles.old)}
            style={{
              left,
              width,
              height: tall,
              backgroundColor: look?.fill ?? undefined,
              // On the last pixel of the cell before, where that one draws its own line too.
              boxShadow:
                [topLine && "0 -1px #333", rightLine && "inset -1px 0 #333", bottomLine && "inset 0 -1px #333", leftLine && "-1px 0 #333"]
                  .filter(Boolean)
                  .join(", ") || undefined,
            }}
          >
            {inside ?? (c.text && <CellText {...own} />)}
          </div>
        )
      })}
    </div>
  )
})

/** Text that does not fit runs on over the empty cells after it, as in Excel. */
function roomAfter(row: RowView, col: number, lefts: number[], zoom: number): number {
  const next = row.cells.find((c) => c.col > col && c.text !== "")?.col ?? lefts.length
  return ((lefts[next - 1] ?? 0) - (lefts[col] ?? 0)) * zoom
}

const horizontal: Record<string, string> = { center: "center", centerContinuous: "center", right: "flex-end", fill: "flex-start", left: "flex-start" }
const vertical: Record<string, string> = { center: "center", top: "flex-start", justify: "center", distributed: "center" }

/** The text of a cell the way the file shows it. `children`: that text in pieces of their own. */
export function CellText({ text, look, zoom, width, room, height, children }: Inside & { children?: ReactNode }) {
  const number = !children && /^[-+]?[\d,]*\.?\d+%?$/.test(text)
  const wrap = !!look?.wrap && !number
  const size = (look?.size ?? 11) * 1.333 * zoom
  // A number with its end cut off reads as another number, so it gets smaller instead.
  const fitting = number ? Math.min(size, (width - 7) / (text.length * 0.575)) : size
  const align = look?.align ?? (number ? "right" : "left")
  return (
    <div
      {...stylex.props(styles.text)}
      style={{
        justifyContent: horizontal[align] ?? "flex-start",
        alignItems: vertical[look?.valign ?? ""] ?? "flex-end",
        right: align === "left" && !number ? -room : 0,
        height,
        fontSize: fitting,
        fontWeight: look?.bold ? 700 : undefined,
        fontStyle: look?.italic ? "italic" : undefined,
        textDecoration: look?.underline ? "underline" : undefined,
        color: look?.color ?? undefined,
        whiteSpace: wrap ? "pre-wrap" : "pre",
        textAlign: align.startsWith("center") ? "center" : align === "right" ? "right" : undefined,
        writingMode: look?.vertical ? "vertical-rl" : undefined,
        rotate: look?.vertical ? "180deg" : undefined,
      }}
    >
      <span {...stylex.props(wrap && styles.wrapped)}>{children ?? text}</span>
    </div>
  )
}

const LINE = "#d9d9d9"
const GREEN = "#1f7a45"

const styles = stylex.create({
  scroller: { position: "relative", width: "100%", height: "100%", overflow: "auto", outline: "none", colorScheme: "light", color: "#111", backgroundColor: "#f3f3f1", fontSize: 13 },
  head: { position: "sticky", top: 0, zIndex: 4, height: HEAD, minWidth: "100%", backgroundColor: "#f3f3f1", borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: "#c9c9c6" },
  corner: { position: "sticky", left: 0, zIndex: 5, width: GUTTER, height: "100%", backgroundColor: "#f3f3f1" },
  column: { position: "absolute", top: 0, height: "100%", display: "flex", alignItems: "center", justifyContent: "center", overflow: "hidden", fontSize: 11, color: "#5c5c58", borderRightWidth: 1, borderRightStyle: "solid", borderRightColor: LINE },
  headOn: { color: GREEN, fontWeight: 700, backgroundColor: "#dcebe1" },
  body: { position: "relative", display: "flex" },
  gutter: { position: "sticky", left: 0, zIndex: 3, flexShrink: 0, width: GUTTER, backgroundColor: "#f3f3f1", borderRightWidth: 1, borderRightStyle: "solid", borderRightColor: "#c9c9c6" },
  number: { position: "absolute", left: 0, width: "100%", display: "flex", alignItems: "center", justifyContent: "center", overflow: "hidden", fontSize: 11, color: "#5c5c58", borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: LINE },
  paper: { position: "relative", height: "100%", overflow: "hidden", backgroundColor: "white", cursor: "cell" },
  line: { position: "absolute", top: 0, width: 1, height: "100%", backgroundColor: LINE },
  row: { position: "absolute", left: 0, width: "100%", borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: LINE },
  old: { opacity: 0.35 },
  cell: { position: "absolute", top: 0 },
  merged: { backgroundColor: "white" },
  /** Over the lines of the rows it covers. */
  tall: { zIndex: 1 },
  text: { position: "absolute", top: 0, left: 0, display: "flex", paddingInline: 3, overflow: "hidden", lineHeight: 1.3, pointerEvents: "none" },
  wrapped: { overflowWrap: "anywhere", maxHeight: "100%" },
  picture: { position: "absolute", zIndex: 1, pointerEvents: "none" },
  selection: { position: "absolute", zIndex: 2, borderWidth: 2, borderStyle: "solid", borderColor: GREEN, pointerEvents: "none" },
  target: { position: "absolute", zIndex: 2, borderWidth: 2, borderStyle: "dashed", borderColor: GREEN, backgroundColor: "rgb(31 122 69 / 0.15)", pointerEvents: "none" },
})

/** The numbers and letters show what a row or a column turns into. */
const zones = stylex.create({
  fixed: {},
  list: { backgroundColor: GREEN, color: "white", fontWeight: 700 },
  old: { opacity: 0.45, textDecoration: "line-through" },
  head: { backgroundColor: "#cfe6d7", color: GREEN },
  foot: { backgroundColor: "#cfe6d7", color: GREEN },
})
