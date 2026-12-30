// The lists of a sheet: which submissions, in which order, and which rows of the file.
import { Toggle } from "@base-ui/react/toggle"
import { ToggleGroup } from "@base-ui/react/toggle-group"
import * as stylex from "@stylexjs/stylex"
import { Columns3, Eraser, Group, Repeat2, Rows3, TableColumnsSplit, UnfoldVertical } from "lucide-react"
import { useCallback, useState } from "react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Field, Select, Switch } from "@/components/ui/controls"
import type { Across } from "@/lib/bindings/Across"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import { listTitle, placeOf, removeSheet, roomFor, setGroup, setList, setListColumns, setListRows, zoneOf } from "@/lib/design"
import { cellName, parseCell } from "@/lib/format"
import type { Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor, useSheet } from "./context"
import { Lists } from "./lists"
import { LAST_COLUMN, nameOf, NumberInput, Option, Options, RuleOptions, ruleStyles } from "./rules"

export function ListPanel() {
  const { change, catalog } = useEditor()
  const { sheet, view, tables, list, cell, goTo, startList, startAcross } = useSheet()
  const [turning, setTurning] = useState(false)
  const repeats = catalog.groups.filter((g) => g.kind === "repeat").flatMap((g) => (g.questions[0]?.field.repeat ? [{ value: g.questions[0].field.repeat, label: `Every entry of “${g.title}”` }] : []))
  const inRow = useCallback((q: Question) => !q.field.repeat || q.field.repeat === list?.repeat, [list?.repeat])

  if (!list) return <Lists />

  const { lists } = sheet
  const { across } = list
  const [from, to] = roomFor(lists, list)
  const set = (next: Partial<ListDesign>, tag?: string) => change((d) => setList(d, sheet.name, list.row, next), tag && `${list.row}-${tag}`)
  const setRows = (row: number, lastRow: number) => {
    change((d) => setListRows(d, sheet.name, list.row, row, lastRow))
    goTo(row)
  }
  const setColumns = (next: Partial<Across>) => {
    change((d) => setListColumns(d, sheet.name, list.row, next))
    goTo(list.row)
  }
  const turn = (right: boolean) => {
    if (right === !!across) return
    setTurning(true)
    // The headings of a table may have become rows of the list.
    const table = tables.find((t) => t.row > list.row && t.header[0] <= list.lastRow) ?? { row: list.row, lastRow: list.row }
    // One that was just started stays at the cell someone chose for it.
    const at = cell ? parseCell(cell) : null
    const isNew = Object.keys(sheet.cells).every((c) => {
      const { row, col } = parseCell(c)
      return zoneOf([list], row, col) !== "list"
    })
    void (right ? startAcross(list.row, isNew && at?.row === list.row ? at.col : null, list) : startList(table.row, table.lastRow, list)).finally(() => setTurning(false))
  }
  const title = listTitle(view, lists, tables, list)
  return (
    <div {...stylex.props(styles.panel)}>
      <Lists />

      <section {...stylex.props(styles.own)}>
        {lists.length > 1 && <h3 {...stylex.props(styles.title)}>{title ? `Only for “${title}”` : `Only for the list in ${placeOf(list)}`}</h3>}
        <Direction right={!!across} disabled={turning} onChange={turn} />
        <Options>
          <RuleOptions rules={list} onChange={set} sortable={inRow} />

          <Option icon={Group} title="Groups" value={list.group ? nameOf(catalog, list.group.by) : "None"} on={!!list.group}>
            <Field label="One part of the list for each" help={list.group ? undefined : "For example the district or the project."}>
              <QuestionPicker catalog={catalog} value={list.group?.by ?? null} none="No groups" only={inRow} onChange={(by) => change((d) => setGroup(d, view, tables, list.row, by))} />
            </Field>
            {list.group && across && (
              <>
                <div {...stylex.props(ruleStyles.pair)}>
                  <Field label="Heading from column">
                    <NumberInput letters value={across.headCol} empty="None" max={across.col - 1} onChange={(headCol) => setColumns({ headCol })} />
                  </Field>
                  <Field label="Subtotal to column">
                    <NumberInput letters value={across.footCol} empty="None" min={across.lastCol + 1} max={LAST_COLUMN} onChange={(footCol) => setColumns({ footCol })} />
                  </Field>
                </div>
                <p {...stylex.props(ruleStyles.hint)}>The heading and the subtotal are written again for every group.</p>
              </>
            )}
            {list.group && !across && (
              <>
                <div {...stylex.props(ruleStyles.pair)}>
                  <Field label="Heading from row">
                    <NumberInput value={list.group.headRow} empty="None" min={from} max={list.row - 1} onChange={(headRow) => list.group && set({ group: { ...list.group, headRow } })} />
                  </Field>
                  <Field label="Subtotal to row">
                    <NumberInput value={list.group.footRow} empty="None" min={list.lastRow + 1} max={to} onChange={(footRow) => list.group && set({ group: { ...list.group, footRow } })} />
                  </Field>
                </div>
                <p {...stylex.props(ruleStyles.hint)}>The heading and the subtotal are written again for every group.</p>
              </>
            )}
          </Option>

          {repeats.length > 0 && (
            <Option icon={Repeat2} title="Written for" value={repeats.find((r) => r.value === list.repeat)?.label ?? "Every submission"} on={!!list.repeat}>
              <Select aria-label="Written for" value={list.repeat ?? ""} onChange={(repeat) => set({ repeat: repeat || null })} options={[{ value: "", label: "Every submission" }, ...repeats]} />
            </Option>
          )}

          <Option icon={across ? Columns3 : Rows3} title="Place in the file" value={across ? `${cellName(list.row, across.col)}:${cellName(list.lastRow, across.lastCol)}` : list.row === list.lastRow ? `Row ${list.row}` : `Rows ${list.row} to ${list.lastRow}`} on={false}>
            {across && (
              <div {...stylex.props(ruleStyles.pair)}>
                <Field label="Starts in column">
                  <NumberInput letters value={across.col} max={LAST_COLUMN} onChange={(col) => col && setColumns({ col })} />
                </Field>
                <Field label="Old entries to">
                  <NumberInput letters value={across.lastCol} min={across.col} max={LAST_COLUMN} onChange={(lastCol) => lastCol && setColumns({ lastCol })} />
                </Field>
              </div>
            )}
            <div {...stylex.props(ruleStyles.pair)}>
              <Field label={across ? "First row" : "Starts in row"}>
                <NumberInput value={list.row} min={from} max={across ? list.lastRow : to} onChange={(row) => row && setRows(row, Math.max(row, list.lastRow))} />
              </Field>
              <Field label={across ? "Last row" : "Old entries to row"}>
                <NumberInput value={list.lastRow} min={list.row} max={to} onChange={(last) => last && setRows(list.row, last)} />
              </Field>
            </div>
            <p {...stylex.props(ruleStyles.hint)}>The list replaces the old entries. {across ? "What is after them in these rows moves to the right." : "What is below them moves down."}</p>
          </Option>

          <li {...stylex.props(ruleStyles.option, ruleStyles.head, ruleStyles.switch)}>
            <UnfoldVertical size={14} aria-hidden {...stylex.props(ruleStyles.faint)} />
            <div {...stylex.props(ruleStyles.grow)}>
              <Switch label="Taller rows for long answers" checked={list.growRows} onChange={(growRows) => set({ growRows })} />
            </div>
          </li>
          {!across && (
            <li {...stylex.props(ruleStyles.option, ruleStyles.head, ruleStyles.switch)}>
              <TableColumnsSplit size={14} aria-hidden {...stylex.props(ruleStyles.faint)} />
              <div {...stylex.props(ruleStyles.grow)}>
                <Switch
                  label="Leave out empty columns"
                  help="When the form asked nobody in the file that question."
                  checked={list.skipUnasked}
                  onChange={(skipUnasked) => set({ skipUnasked })}
                />
              </div>
            </li>
          )}
        </Options>

      </section>

      <Button size="sm" variant="ghost" icon={Eraser} style={styles.leave} onClick={() => change((d) => removeSheet(d, sheet.name))}>
        Leave this sheet as it is in the file
      </Button>
    </div>
  )
}

/** Down or to the right, with a small drawing of the new entry. */
function Direction({ right, disabled, onChange }: { right: boolean; disabled: boolean; onChange: (right: boolean) => void }) {
  return (
    <Field label="Each new entry goes">
      <ToggleGroup aria-label="Each new entry goes" disabled={disabled} value={[right ? "right" : "down"]} onValueChange={([way]) => way && onChange(way === "right")} {...stylex.props(styles.ways)}>
        <Toggle value="down" {...stylex.props(styles.way)}>
          <svg width="28" height="22" aria-hidden {...stylex.props(styles.drawing)}>
            <rect width="28" height="5" rx="1" {...stylex.props(styles.headings)} />
            <rect y="7.5" width="28" height="5" rx="1" {...stylex.props(styles.entry)} />
            <rect x="0.5" y="15.5" width="27" height="5" rx="1" {...stylex.props(styles.next)} />
          </svg>
          Down
        </Toggle>
        <Toggle value="right" {...stylex.props(styles.way)}>
          <svg width="28" height="22" aria-hidden {...stylex.props(styles.drawing)}>
            <rect width="7" height="22" rx="1" {...stylex.props(styles.headings)} />
            <rect x="9.5" width="7" height="22" rx="1" {...stylex.props(styles.entry)} />
            <rect x="19.5" y="0.5" width="7" height="21" rx="1" {...stylex.props(styles.next)} />
          </svg>
          To the right
        </Toggle>
      </ToggleGroup>
    </Field>
  )
}

const pressed = ":is([data-pressed])"

const styles = stylex.create({
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  own: { display: "flex", flexDirection: "column", gap: space[3] },
  title: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: font.sm, fontWeight: 600 },
  ways: { display: "grid", gridTemplateColumns: "1fr 1fr", gap: space[2] },
  way: {
    display: "flex",
    alignItems: "center",
    gap: space[2],
    height: 42,
    paddingInline: 10,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, [pressed]: colors.primary },
    borderRadius: radius.lg,
    fontSize: font.ui,
    fontWeight: 500,
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    backgroundColor: { default: colors.card, ":hover": colors.muted, [pressed]: `color-mix(in oklch, ${colors.primary} 9%, transparent)` },
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` },
    opacity: { default: 1, ":disabled": 0.5 },
  },
  drawing: { flexShrink: 0 },
  headings: { fill: colors.mutedForeground, opacity: 0.35 },
  entry: { fill: colors.primary },
  next: { fill: "none", stroke: colors.primary, strokeDasharray: "2.5 2" },
  leave: { alignSelf: "flex-start", color: colors.mutedForeground },
})
