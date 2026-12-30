// The lists of a sheet in one box, as they stand in the file, with the tables that have none yet.
import * as stylex from "@stylexjs/stylex"
import { ArrowDown, ArrowRight, Plus, Trash2 } from "lucide-react"
import { type ReactNode, useLayoutEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { IconButton } from "@/components/ui/icon-button"
import type { Layout } from "@/lib/bindings/Layout"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import { canStart, isFree, listTitle, openTables, placeOf, removeList, tableTitle } from "@/lib/design"
import { capital, parseCell } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { ListMark } from "./chips"
import { useEditor, useSheet } from "./context"
import { conditionText } from "./rules"

export function Lists() {
  const { sheet, tables, list } = useSheet()
  const [starting, setStarting] = useState<string | null>(null)
  const box = useRef<HTMLUListElement>(null)
  const start = (id: string, make: () => Promise<void>) => {
    setStarting(id)
    void make().finally(() => setStarting(null))
  }
  const rows = [...sheet.lists.map((l) => ({ row: l.row, item: <OneList key={l.row} list={l} on={l === list} /> })), ...openTables(sheet, tables).map((t) => ({ row: t.row, item: <OpenTable key={`table-${t.row}`} table={t} starting={starting} start={start} /> }))]

  // Many lists scroll in their box, which keeps the settings under it in sight.
  useLayoutEffect(() => {
    const item = box.current?.querySelector<HTMLElement>("[data-on]")
    if (!box.current || !item) return
    const { offsetTop: top, offsetHeight: height } = item
    box.current.scrollTop = Math.min(top, Math.max(box.current.scrollTop, top + height - box.current.clientHeight))
  }, [list?.row])

  return (
    <section {...stylex.props(styles.lists)}>
      <h3 {...stylex.props(styles.title)}>{list ? "Lists on this sheet" : "No list on this sheet yet"}</h3>
      {!list && <p {...stylex.props(styles.text)}>A list writes every submission into a row or a column of its own. Choose where it starts.</p>}
      <div {...stylex.props(styles.box)}>
        {rows.length > 0 && (
          <ul ref={box} {...stylex.props(styles.items)}>
            {rows.toSorted((a, b) => a.row - b.row).map((r) => r.item)}
          </ul>
        )}
        <AtCell starting={starting} start={start} alone={rows.length === 0} />
      </div>
    </section>
  )
}

function OneList({ list, on }: { list: ListDesign; on: boolean }) {
  const { design, change, catalog } = useEditor()
  const { sheet, view, tables, goTo } = useSheet()
  const place = capital(placeOf(list))
  const title = listTitle(view, sheet.lists, tables, list)
  const Way = list.across ? ArrowRight : ArrowDown
  return (
    <li data-on={on || undefined} {...stylex.props(styles.item, on && styles.itemOn)}>
      <button type="button" aria-label={`${title || "List"}, ${placeOf(list)}`} aria-pressed={on} onClick={() => goTo(list.row)} {...stylex.props(styles.line)}>
        <ListMark list={list} on={on} />
        <Words name={title || place} about={conditionText(list.filters, catalog, design.language) || "All submissions"} />
        <Way size={14} aria-hidden {...stylex.props(styles.faint)} />
      </button>
      {on && <IconButton variant="ghost" icon={Trash2} label="Remove this list" onClick={() => change((d) => removeList(d, sheet.name, list.row))} style={styles.remove} />}
    </li>
  )
}

type Starting = { starting: string | null; start: (id: string, make: () => Promise<void>) => void }

function OpenTable({ table, starting, start }: Starting & { table: Layout }) {
  const { view, startList } = useSheet()
  const place = `Row ${table.row}`
  const title = tableTitle(view, table)
  return (
    <li {...stylex.props(styles.item)}>
      <button type="button" disabled={!!starting} onClick={() => start(place, () => startList(table.row, table.lastRow))} {...stylex.props(styles.line)}>
        <span {...stylex.props(styles.plus)}>
          <Plus size={13} aria-hidden />
        </span>
        <Words name={title || place} about={<span {...stylex.props(styles.offer)}>Start a list{title && ` in row ${table.row}`}</span>} />
      </button>
    </li>
  )
}

function Words({ name, about }: { name: string; about: ReactNode }) {
  return (
    <span {...stylex.props(styles.words)}>
      <span {...stylex.props(styles.name)}>{name}</span>
      <span title={typeof about === "string" ? about : undefined} {...stylex.props(styles.about)}>
        {about}
      </span>
    </span>
  )
}

/** Starts one at the selected cell, or says how. */
function AtCell({ starting, start, alone }: Starting & { alone: boolean }) {
  const { sheet, tables, cell, startList, startAcross } = useSheet()
  const at = cell ? parseCell(cell) : null
  if (!at || !isFree(sheet.lists, at.row, at.row)) {
    return <p {...stylex.props(styles.at, styles.about, alone && styles.alone)}>{sheet.lists.length > 0 ? "To start another list, click a free cell." : `${alone ? "Click" : "Or click"} the cell where the list should start.`}</p>
  }
  return (
    <div {...stylex.props(styles.at, alone && styles.alone)}>
      <p {...stylex.props(styles.about)}>
        Start {sheet.lists.length > 0 ? "another" : "a"} list at <b {...stylex.props(styles.cell)}>{cell}</b>, which grows
      </p>
      <div {...stylex.props(styles.ways)}>
        {canStart(sheet, tables, at.row) && (
          <Button size="sm" icon={ArrowDown} pending={starting === "down"} disabled={!!starting} onClick={() => start("down", () => startList(at.row, at.row))}>
            Down
          </Button>
        )}
        <Button size="sm" icon={ArrowRight} pending={starting === "right"} disabled={!!starting} onClick={() => start("right", () => startAcross(at.row, at.col))}>
          To the right
        </Button>
      </div>
    </div>
  )
}

const styles = stylex.create({
  lists: { display: "flex", flexDirection: "column", gap: space[2] },
  title: { fontSize: font.sm, fontWeight: 600 },
  text: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  box: { overflow: "hidden", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.card },
  items: { position: "relative", maxHeight: 268, overflowY: "auto" },
  item: { display: "flex", alignItems: "center", borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border, backgroundColor: { default: "transparent", ":hover": colors.muted } },
  itemOn: { backgroundColor: `color-mix(in oklch, ${colors.primary} 9%, transparent)` },
  line: {
    display: "flex",
    flexGrow: 1,
    alignItems: "center",
    gap: space[2],
    minWidth: 0,
    paddingInline: 10,
    paddingBlock: 7,
    borderRadius: radius.lg,
    textAlign: "start",
    cursor: "pointer",
    outline: "none",
    opacity: { default: 1, ":disabled": 0.5 },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  words: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0 },
  name: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: font.ui, fontWeight: 600 },
  about: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  offer: { fontWeight: 500, color: colors.primary },
  plus: { display: "grid", placeItems: "center", flexShrink: 0, width: 30, height: 20, borderWidth: 1, borderStyle: "dashed", borderColor: colors.primary, borderRadius: radius.full, color: colors.primary },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  remove: { marginInlineEnd: 6 },
  at: { display: "flex", flexDirection: "column", gap: space[1.5], paddingInline: 10, paddingBlock: space[2], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
  alone: { borderTopWidth: 0 },
  cell: { fontWeight: 600, color: colors.foreground },
  ways: { display: "flex", flexWrap: "wrap", gap: space[1.5] },
})
