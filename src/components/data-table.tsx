// AgCom's list table: a panel whose bar holds the views, the search, the filters and the display
// options, over rows that sort by their headings, fold away in groups and have a menu on ⋯ and on
// a right-click.
import * as stylex from "@stylexjs/stylex"
import { ArrowDown, ArrowUp, ChevronRight, ChevronsUpDown, Ellipsis, ListFilter, SearchX } from "lucide-react"
import { type KeyboardEvent, type MouseEvent, type ReactNode, useCallback, useLayoutEffect, useMemo, useRef, useState } from "react"

import { DisplayOptions, useDisplayPrefs } from "@/components/display-options"
import { FilterChips, FilterMenu } from "@/components/filter-menu"
import { Button } from "@/components/ui/button"
import { SearchInput } from "@/components/ui/controls"
import { Empty } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { ContextMenu, Menu, type MenuEntry } from "@/components/ui/menu"
import { Panel, panelStyles } from "@/components/ui/page"
import { PillTabs } from "@/components/ui/tabs"
import { type FilterField, type Filters, isFiltered, matchesFilters } from "@/lib/filters"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

export type Column<T> = {
  id: string
  /** Its heading, and its name in the display options. Without one it always shows. */
  label?: string
  cell: (row: T) => ReactNode
  /** What it is ordered by; without it the heading does nothing. */
  sort?: (row: T) => string | number | null
  /** The first look at it is from last to first: dates and counts. */
  downFirst?: boolean
  /** Its width; the one column without a width takes what is left. */
  width?: number | string
  /** Left out while the table is narrower than this. */
  from?: number
  end?: boolean
  /** Shows only when it is switched on in the display options. */
  hidden?: boolean
}

export type View<T> = { value: string; label: string; has?: (row: T) => boolean }

/** Groups come in the order of the rows, unless `rank` says otherwise. */
export type Grouping<T> = { value: string; label: string; of: (row: T) => string; rank?: (group: string) => number }

type ListState = { typed: string; view: string; filters: Filters }

// So that a list is as it was left after looking at one of its rows.
const kept = new Map<string, ListState>()

export function useListState(list: string): [ListState, (patch: Partial<ListState>) => void] {
  const [state, setState] = useState<ListState>(() => kept.get(list) ?? { typed: "", view: "", filters: {} })
  const change = useCallback(
    (patch: Partial<ListState>) =>
      setState((old) => {
        const next = { ...old, ...patch }
        kept.set(list, next)
        return next
      }),
    [list],
  )
  return [state, change]
}

function compare(a: string | number | null, b: string | number | null): number {
  return typeof a === "number" && typeof b === "number" ? a - b : String(a).localeCompare(String(b), undefined, { numeric: true })
}

type Props<T> = {
  /** Its search, filters and display options are remembered under this name. */
  name: string
  rows: readonly T[] | undefined
  columns: readonly Column<T>[]
  rowKey: (row: T) => string | number
  rowName: (row: T) => string
  /** What the search looks in. */
  text: (row: T) => string
  searchLabel: string
  title?: ReactNode
  views?: readonly View<T>[]
  filters?: readonly FilterField<T>[]
  groupings?: readonly Grouping<T>[]
  defaultGroup?: string
  onOpen?: (row: T) => void
  menu?: (row: T) => readonly MenuEntry[]
  /** More buttons at the end of the bar. */
  tools?: ReactNode
  /** Shown instead of everything else while there are no rows at all. */
  empty: ReactNode
}

const PAGE = 100
const MENU = 48

export function DataTable<T>({ name, rows, columns, rowKey, rowName, text, searchLabel, title, views, filters = [], groupings = [], defaultGroup = "", onOpen, menu, tools, empty }: Props<T>) {
  const [state, change] = useListState(name)
  const [prefs, setPrefs] = useDisplayPrefs(name, { group: defaultGroup, sort: "", hidden: columns.filter((c) => c.hidden).map((c) => c.id) })
  const [limit, setLimit] = useState(PAGE)
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set())
  const [menuOf, setMenuOf] = useState<string | number | null>(null)
  const [box, width] = useWidth()

  const by = prefs.sort.replace(/^-/, "")
  const down = prefs.sort.startsWith("-")
  const view = views?.find((v) => v.value === state.view) ?? views?.[0]
  const grouping = groupings.find((g) => g.value === prefs.group)
  const typed = state.typed.trim().toLocaleLowerCase()
  const shown = columns.filter((c) => (c.from ?? 0) <= width && !(c.label && prefs.hidden.includes(c.id)))

  const matching = useMemo(() => {
    const found = (rows ?? []).filter((r) => (!view?.has || view.has(r)) && matchesFilters(r, filters, state.filters) && (!typed || text(r).toLocaleLowerCase().includes(typed)))
    const value = columns.find((c) => c.id === by)?.sort
    if (!value) return found
    return found.sort((a, b) => {
      const [x, y] = [value(a), value(b)]
      // What has no value comes last either way.
      if (x === null || y === null) return Number(x === null) - Number(y === null)
      return down ? -compare(x, y) : compare(x, y)
    })
  }, [rows, columns, view, filters, state.filters, typed, text, by, down])

  const groups = useMemo(() => {
    if (!grouping) return null
    const { of, rank } = grouping
    const found = new Map<string, { label: string; rows: T[]; count: number }>()
    matching.forEach((row, i) => {
      const label = of(row)
      const group = found.get(label) ?? { label, rows: [], count: 0 }
      group.count++
      if (i < limit) group.rows.push(row)
      found.set(label, group)
    })
    const all = [...found.values()].filter((g) => g.rows.length > 0)
    return rank ? all.sort((a, b) => rank(a.label) - rank(b.label)) : all
  }, [grouping, matching, limit])

  if (rows?.length === 0) return <Panel>{empty}</Panel>

  const sortBy = (c: Column<T>) => {
    const [first, second] = c.downFirst ? [`-${c.id}`, c.id] : [c.id, `-${c.id}`]
    setPrefs({ sort: prefs.sort === first ? second : prefs.sort === second ? "" : first })
  }
  const span = shown.length + (menu ? 1 : 0)
  const draw = (row: T) => {
    const key = rowKey(row)
    return <Row key={key} row={row} columns={shown} name={rowName(row)} onOpen={onOpen} menu={menu?.(row)} menuOpen={menuOf === key} onMenu={(open) => setMenuOf(open ? key : null)} />
  }
  const left = matching.length - limit
  return (
    <Panel ref={box}>
      <div {...stylex.props(panelStyles.bar, styles.bar)}>
        {title && <h2 {...stylex.props(panelStyles.title)}>{title}</h2>}
        {views && view && (
          <PillTabs label="Show" value={view.value} onChange={(v) => change({ view: v })} options={views.map((v) => ({ value: v.value, label: v.label, count: rows && (v.has ? rows.filter(v.has).length : rows.length) }))} />
        )}
        <span {...stylex.props(styles.gap)} />
        <SearchInput compact label={searchLabel} value={state.typed} onChange={(typed) => change({ typed })} />
        {filters.length > 0 && <FilterMenu fields={filters} value={state.filters} onChange={(filters) => change({ filters })} />}
        <DisplayOptions
          prefs={prefs}
          onChange={setPrefs}
          groupings={groupings}
          orderings={columns.filter((c) => c.sort).map((c) => ({ value: c.id, label: c.label ?? c.id }))}
          columns={columns.filter((c, i) => i > 0 && c.label).map((c) => ({ value: c.id, label: c.label ?? c.id }))}
        />
        {tools}
      </div>
      {isFiltered(state.filters) && (
        <div {...stylex.props(styles.chips)}>
          <FilterChips fields={filters} value={state.filters} onChange={(filters) => change({ filters })} />
        </div>
      )}
      {rows && matching.length === 0 ? (
        <Nothing typed={state.typed} filtered={isFiltered(state.filters)} onClear={() => change({ typed: "", filters: {} })} />
      ) : (
        <table {...stylex.props(styles.table)}>
          <colgroup>
            {shown.map((c) => (
              <col key={c.id} style={{ width: c.width }} />
            ))}
            {menu && <col style={{ width: MENU }} />}
          </colgroup>
          <thead>
            <tr>
              {shown.map((c) => (
                <Heading key={c.id} end={c.end} sorted={c.id === by && (down ? "down" : "up")} onSort={c.sort && (() => sortBy(c))}>
                  {c.label}
                </Heading>
              ))}
              {menu && <Heading />}
            </tr>
          </thead>
          {!rows ? (
            <Waiting span={span} />
          ) : groups ? (
            groups.map((g) => {
              const open = !folded.has(g.label)
              return (
                <tbody key={g.label}>
                  <tr>
                    <th colSpan={span} scope="colgroup" {...stylex.props(styles.group)}>
                      <button
                        type="button"
                        aria-expanded={open}
                        onClick={() => setFolded((old) => (open ? new Set(old).add(g.label) : new Set([...old].filter((l) => l !== g.label))))}
                        {...stylex.props(styles.groupButton)}
                      >
                        <ChevronRight size={13} aria-hidden {...stylex.props(styles.chevron, open && styles.chevronOpen)} />
                        {g.label}
                        <span {...stylex.props(styles.count)}>{g.count.toLocaleString("en")}</span>
                      </button>
                    </th>
                  </tr>
                  {open && g.rows.map(draw)}
                </tbody>
              )
            })
          ) : (
            <tbody>{matching.slice(0, limit).map(draw)}</tbody>
          )}
        </table>
      )}
      {rows && matching.length > 0 && (matching.length < rows.length || left > 0) && (
        <div {...stylex.props(styles.foot)}>
          Showing {Math.min(limit, matching.length).toLocaleString("en")} of {rows.length.toLocaleString("en")}
          {left > 0 && (
            <Button size="sm" variant="ghost" onClick={() => setLimit(limit + PAGE)}>
              Show {Math.min(left, PAGE)} more
            </Button>
          )}
        </div>
      )}
    </Panel>
  )
}

/** How wide the table is, so that columns can give way to it. */
function useWidth(): [(element: HTMLElement | null) => void, number] {
  const [element, setElement] = useState<HTMLElement | null>(null)
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    if (!element) return
    const measure = () => setWidth(element.clientWidth)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [element])
  return [setElement, width]
}

function Nothing({ typed, filtered, onClear }: { typed: string; filtered: boolean; onClear: () => void }) {
  const search = typed.trim()
  if (!search && !filtered) return <Empty small icon={SearchX} title="Nothing here" />
  return (
    <Empty small icon={search ? SearchX : ListFilter} title={search ? `Nothing found for “${search}”` : "Nothing matches these filters"} action={<Button onClick={onClear}>{search && filtered ? "Clear the search and filters" : search ? "Clear the search" : "Clear filters"}</Button>} />
  )
}

function Waiting({ span }: { span: number }) {
  return (
    <tbody aria-label="Loading">
      {[60, 40, 50].map((width) => (
        <tr key={width} {...stylex.props(styles.row)}>
          <td colSpan={span} {...stylex.props(styles.cell)}>
            <div {...stylex.props(styles.waiting(width))} />
          </td>
        </tr>
      ))}
    </tbody>
  )
}

function Heading({ children, sorted, onSort, end }: { children?: ReactNode; sorted?: false | "up" | "down"; onSort?: () => void; end?: boolean }) {
  const Icon = sorted === "up" ? ArrowUp : sorted === "down" ? ArrowDown : ChevronsUpDown
  return (
    <th scope="col" aria-sort={sorted ? (sorted === "up" ? "ascending" : "descending") : undefined} {...stylex.props(styles.heading, end && styles.end, end && !!children && styles.number)}>
      {onSort ? (
        <button type="button" onClick={onSort} {...stylex.props(styles.sort, !!sorted && styles.sorted, end && styles.sortEnd, stylex.defaultMarker())}>
          {children}
          <Icon size={12} aria-hidden {...stylex.props(styles.arrow, !!sorted && styles.arrowOn)} />
        </button>
      ) : (
        children
      )}
    </th>
  )
}

const CONTROLS = "a, button, input, select, label, [role=button]"

type RowProps<T> = { row: T; columns: readonly Column<T>[]; name: string; onOpen?: (row: T) => void; menu?: readonly MenuEntry[]; menuOpen: boolean; onMenu: (open: boolean) => void }

function Row<T>({ row, columns, name, onOpen, menu, menuOpen, onMenu }: RowProps<T>) {
  const byKey = useRef(false)
  const cells = (
    <>
      {columns.map((c) => (
        <td key={c.id} {...stylex.props(styles.cell, c.end && styles.end, c.end && !!c.label && styles.number)}>
          {c.cell(row)}
        </td>
      ))}
      {menu && (
        <td {...stylex.props(styles.cell, styles.end)}>
          <span {...stylex.props(styles.more, menuOpen && styles.moreOn)}>
            <Menu open={menuOpen} onOpenChange={onMenu} items={menu} trigger={<IconButton variant="ghost" icon={Ellipsis} label={`More for ${name}`} active={menuOpen} />} />
          </span>
        </td>
      )}
    </>
  )
  const attributes = {
    "aria-label": name,
    tabIndex: 0,
    onClick: (e: MouseEvent<HTMLElement>) => {
      const target = e.target as Element
      // Clicks in a menu or window opened from the row arrive here too, and buttons do their own thing.
      if (!onOpen || !e.currentTarget.contains(target) || target.closest(CONTROLS)) return
      onOpen(row)
    },
    onKeyDown: (e: KeyboardEvent<HTMLElement>) => {
      if (e.target !== e.currentTarget) return
      if (menu && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
        e.preventDefault()
        byKey.current = true
        onMenu(true)
      } else if (onOpen && e.key === "Enter") onOpen(row)
    },
    onContextMenu: (e: MouseEvent<HTMLElement> & { preventBaseUIHandler?: () => void }) => {
      // The menu key says this too, and its menu is already opening.
      if (!byKey.current) return
      byKey.current = false
      e.preventDefault()
      e.preventBaseUIHandler?.()
    },
    ...stylex.props(styles.row, !!onOpen && styles.opens, stylex.defaultMarker()),
  }
  if (!menu) return <tr {...attributes}>{cells}</tr>
  return (
    <ContextMenu items={menu} trigger={<tr {...attributes} />}>
      {cells}
    </ContextMenu>
  )
}

/** The first cell of a row: a tile, the name and a quiet line under it. */
export function NameCell({ tile, name, about }: { tile: ReactNode; name: string; about?: ReactNode }) {
  return (
    <span {...stylex.props(styles.name)}>
      {tile}
      <span {...stylex.props(styles.nameText)}>
        <span title={name} {...stylex.props(styles.strong, styles.cut)}>
          {name}
        </span>
        {about && <span {...stylex.props(styles.about, styles.cut)}>{about}</span>}
      </span>
    </span>
  )
}

const line = `color-mix(in oklch, ${colors.foreground} 7%, transparent)`
const pulse = stylex.keyframes({ "50%": { opacity: 0.5 } })

const styles = stylex.create({
  bar: { flexWrap: "wrap", paddingInlineEnd: space[2] },
  gap: { flexGrow: 1 },
  chips: { paddingBlock: space[2], paddingInline: space[4], borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  table: { width: "100%", tableLayout: "fixed", fontSize: font.ui },
  heading: {
    height: 34,
    paddingInline: { default: space[2], ":first-child": space[4] },
    textAlign: "start",
    fontSize: font.xs,
    fontWeight: 450,
    whiteSpace: "nowrap",
    color: colors.mutedForeground,
    backgroundColor: `color-mix(in oklch, ${colors.muted} 20%, ${colors.card})`,
    boxShadow: `inset 0 -1px 0 ${line}`,
  },
  end: { textAlign: "end" },
  // Room between a number and the words after it.
  number: { paddingInlineEnd: 28 },
  sort: {
    display: "inline-flex",
    alignItems: "center",
    gap: space[1],
    height: 26,
    maxWidth: "calc(100% + 12px)",
    marginInline: -6,
    paddingInline: 6,
    borderRadius: radius.full,
    cursor: "pointer",
    outline: "none",
    color: { default: "inherit", ":hover": colors.foreground },
    backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.foreground} 5%, transparent)` },
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` },
  },
  sorted: { color: colors.foreground, fontWeight: 500 },
  sortEnd: { flexDirection: "row-reverse" },
  arrow: { flexShrink: 0, opacity: { default: 0, [stylex.when.ancestor(":hover")]: 0.6, [stylex.when.ancestor(":focus-visible")]: 0.6 } },
  arrowOn: { opacity: 1 },
  row: {
    height: 48,
    backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.foreground} 3%, transparent)`, ":focus-visible": `color-mix(in oklch, ${colors.foreground} 5%, transparent)` },
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: 2,
    outlineOffset: -2,
    outlineColor: colors.ring,
  },
  opens: { cursor: "pointer" },
  // The line is on the cells: WebKit draws none on a row.
  cell: { boxShadow: { default: `inset 0 -1px 0 ${line}`, [stylex.when.ancestor(":last-child")]: "none" }, paddingBlock: space[1.5], paddingInline: { default: space[2], ":first-child": space[4] }, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", verticalAlign: "middle" },
  // The ⋯ shows on the row the pointer or the keyboard is on.
  more: { display: "inline-flex", verticalAlign: "middle", opacity: { default: 0, [stylex.when.ancestor(":hover")]: 1, [stylex.when.ancestor(":focus-within")]: 1 }, transitionProperty: "opacity", transitionDuration: "100ms" },
  moreOn: { opacity: 1 },
  group: { height: 34, paddingInline: space[4], textAlign: "start", color: colors.mutedForeground, backgroundColor: `color-mix(in oklch, ${colors.muted} 45%, ${colors.card})`, boxShadow: `inset 0 -1px 0 ${line}` },
  groupButton: {
    display: "inline-flex",
    alignItems: "center",
    gap: space[1.5],
    height: 26,
    marginInline: -6,
    paddingInline: 6,
    borderRadius: radius.full,
    fontSize: font.xs,
    fontWeight: 500,
    cursor: "pointer",
    outline: "none",
    color: colors.foreground,
    backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.foreground} 5%, transparent)` },
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` },
  },
  chevron: { color: colors.mutedForeground, transitionProperty: "transform", transitionDuration: "120ms" },
  chevronOpen: { transform: "rotate(90deg)" },
  count: { fontWeight: 400, color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
  waiting: (width: number) => ({ width: `${width}%`, height: 14, borderRadius: radius.sm, backgroundColor: colors.muted, animationName: pulse, animationDuration: "1.6s", animationIterationCount: "infinite" }),
  foot: { display: "flex", alignItems: "center", justifyContent: "space-between", minHeight: 40, paddingInlineStart: space[4], paddingInlineEnd: space[2], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border, fontSize: font.xs, color: colors.mutedForeground },
  name: { display: "flex", alignItems: "center", gap: space[3], minWidth: 0, fontSize: font.ui },
  nameText: { display: "flex", flexDirection: "column", minWidth: 0, lineHeight: 1.45 },
  strong: { fontWeight: 500 },
  about: { fontSize: font.xs, color: colors.mutedForeground },
  cut: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
})
