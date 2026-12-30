// The lists of a sheet: which submissions, in which order, and which rows of the file.
import * as stylex from "@stylexjs/stylex"
import { Eraser, Group, Plus, Table2, TableColumnsSplit, Trash2, UnfoldVertical } from "lucide-react"
import { useCallback, useState } from "react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Field, Select, Switch } from "@/components/ui/controls"
import { Empty } from "@/components/ui/feedback"
import type { Across } from "@/lib/bindings/Across"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import { canStart, isFree, openTables, placeOf, removeList, removeSheet, roomFor, setGroup, setList, setListColumns, setListRows } from "@/lib/design"
import { capital, columnName, parseCell } from "@/lib/format"
import type { Question } from "@/lib/questions"
import { colors, font, space } from "@/styles/tokens.stylex"

import { useEditor, useSheet } from "./context"
import { conditionText, LAST_COLUMN, nameOf, NumberInput, Option, Options, RuleOptions, ruleStyles } from "./rules"

export function ListPanel() {
  const { design, change, catalog } = useEditor()
  const { sheet, view, tables, list, goTo, startList, startAcross } = useSheet()
  const [turning, setTurning] = useState(false)
  const repeats = catalog.groups.filter((g) => g.kind === "repeat").flatMap((g) => (g.questions[0]?.field.repeat ? [{ value: g.questions[0].field.repeat, label: `Every entry of “${g.title}”` }] : []))
  const inRow = useCallback((q: Question) => !q.field.repeat || q.field.repeat === list?.repeat, [list?.repeat])

  if (!list) return <Starts />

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
    void (right ? startAcross(list.row, null, list) : startList(table.row, table.lastRow, list)).finally(() => setTurning(false))
  }
  return (
    <div {...stylex.props(styles.panel)}>
      {lists.length > 1 && (
        <Field label={`One of the ${lists.length} lists on this sheet`}>
          <Select value={String(list.row)} onChange={(row) => goTo(Number(row))} options={lists.map((l) => ({ value: String(l.row), label: [capital(placeOf(l)), conditionText(l.filters, catalog, design.language)].filter(Boolean).join(": ") }))} />
        </Field>
      )}
      <div>
        {lists.length === 1 && <h3 {...stylex.props(styles.title)}>{across ? `List from column ${columnName(across.col)}` : `List in row ${list.row}`}</h3>}
        <p {...stylex.props(styles.text)}>
          {across ? "Every column of the list is made like this one. What is after it in these rows moves to the right." : "Every row of the list is made like this one. What is below the list moves down."}
          {lists.length > 1 && " The settings here are only for this list."}
        </p>
      </div>

      <Field label="Each new entry goes">
        <Select
          value={across ? "right" : "down"}
          disabled={turning}
          onChange={(way) => turn(way === "right")}
          options={[
            { value: "down", label: "Down, in a row of its own" },
            { value: "right", label: "To the right, in a column of its own" },
          ]}
        />
      </Field>
      {repeats.length > 0 && (
        <Field label={`Write one ${across ? "column" : "row"} for`}>
          <Select value={list.repeat ?? ""} onChange={(repeat) => set({ repeat: repeat || null })} options={[{ value: "", label: "Every submission" }, ...repeats]} />
        </Field>
      )}
      {across && (
        <div {...stylex.props(ruleStyles.pair)}>
          <Field label="Starts in column">
            <NumberInput letters value={across.col} max={LAST_COLUMN} onChange={(col) => col && setColumns({ col })} />
          </Field>
          <Field label="Old entries until">
            <NumberInput letters value={across.lastCol} min={across.col} max={LAST_COLUMN} onChange={(lastCol) => lastCol && setColumns({ lastCol })} />
          </Field>
        </div>
      )}
      <div {...stylex.props(ruleStyles.pair)}>
        <Field label={across ? "First row" : "Starts in row"}>
          <NumberInput value={list.row} min={from} max={across ? list.lastRow : to} onChange={(row) => row && setRows(row, Math.max(row, list.lastRow))} />
        </Field>
        <Field label={across ? "Last row" : "Old entries until row"}>
          <NumberInput value={list.lastRow} min={list.row} max={to} onChange={(last) => last && setRows(list.row, last)} />
        </Field>
      </div>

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

      <div {...stylex.props(styles.buttons)}>
        {lists.length > 1 && (
          <Button size="sm" icon={Trash2} onClick={() => change((d) => removeList(d, sheet.name, list.row))}>
            Remove this list
          </Button>
        )}
        <Button size="sm" icon={Eraser} onClick={() => change((d) => removeSheet(d, sheet.name))}>
          Leave this sheet as it is in the file
        </Button>
      </div>

      <Starts />
    </div>
  )
}

type Start = { id: string; label: string; start: () => Promise<void> }

/** Where a list can start: in the tables of the file without one, and at the selected cell, from where it can also grow to the right. */
function Starts() {
  const { sheet, tables, list, cell, startList, startAcross } = useSheet()
  const [starting, setStarting] = useState<string | null>(null)
  const at = cell ? parseCell(cell) : null
  const word = list ? "Start another list" : "Start the list"
  const starts: Start[] = openTables(sheet, tables).map((t) => ({ id: `row ${t.row}`, label: `${word} in row ${t.row}`, start: () => startList(t.row, t.lastRow) }))
  if (at && canStart(sheet, tables, at.row)) starts.push({ id: `row ${at.row}`, label: `${word} in row ${at.row}`, start: () => startList(at.row, at.row) })
  if (at && isFree(sheet.lists, at.row, at.row)) starts.push({ id: "right", label: `${word} to the right, at ${cell}`, start: () => startAcross(at.row, at.col) })
  const buttons = starts.map(({ id, label, start }, i) => (
    <Button
      key={id}
      size={list ? "sm" : undefined}
      icon={list ? Plus : undefined}
      variant={list || i > 0 ? "outline" : "primary"}
      pending={starting === id}
      onClick={() => {
        setStarting(id)
        void start().finally(() => setStarting(null))
      }}
    >
      {label}
    </Button>
  ))
  if (list) {
    return (
      <div {...stylex.props(styles.another)}>
        <h3 {...stylex.props(styles.title)}>Another list on this sheet</h3>
        <p {...stylex.props(styles.text)}>It has its own conditions and its own order. To start it in another place, click a cell there, then come back here.</p>
        {starts.length > 0 && <div {...stylex.props(styles.buttons)}>{buttons}</div>}
      </div>
    )
  }
  return (
    <Empty small icon={Table2} title="No list on this sheet yet" action={<div {...stylex.props(styles.starts)}>{buttons}</div>}>
      A list writes one row for every submission, or one column when it grows to the right.{!at && " Click a cell where it should start."}
    </Empty>
  )
}

const styles = stylex.create({
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  title: { fontSize: font.sm, fontWeight: 600 },
  text: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  buttons: { display: "flex", flexWrap: "wrap", gap: space[2] },
  another: { display: "flex", flexDirection: "column", gap: space[2], paddingTop: space[4], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
  starts: { display: "flex", flexDirection: "column", alignItems: "center", gap: space[2] },
})
