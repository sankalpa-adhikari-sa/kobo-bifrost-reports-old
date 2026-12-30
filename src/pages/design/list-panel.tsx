// The list of a sheet: which submissions, in which order, and which rows of the file.
import * as stylex from "@stylexjs/stylex"
import { Eraser, Group, Table2, TableColumnsSplit, UnfoldVertical } from "lucide-react"
import { useCallback } from "react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Field, Select, Switch } from "@/components/ui/controls"
import { Empty } from "@/components/ui/feedback"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import { removeSheet, setGroup, setList, setListRows } from "@/lib/design"
import { parseCell } from "@/lib/format"
import type { Question } from "@/lib/questions"
import { colors, font, space } from "@/styles/tokens.stylex"

import { useEditor, useSheet } from "./context"
import { nameOf, Option, Options, RowInput, RuleOptions, ruleStyles } from "./rules"

export function ListPanel() {
  const { change, catalog } = useEditor()
  const { sheet, view, layout, cell } = useSheet()
  const { list } = sheet
  const repeats = catalog.groups.filter((g) => g.kind === "repeat").flatMap((g) => (g.questions[0]?.field.repeat ? [{ value: g.questions[0].field.repeat, label: `Every entry of “${g.title}”` }] : []))
  const inRow = useCallback((q: Question) => !q.field.repeat || q.field.repeat === list?.repeat, [list?.repeat])

  if (!list) {
    const start = cell ? parseCell(cell).row : null
    const startIn = (row: number, lastRow: number, variant: "primary" | "outline") => (
      <Button variant={variant} onClick={() => change((d) => setListRows(d, sheet.name, row, lastRow))}>
        Start the list in row {row}
      </Button>
    )
    return (
      <Empty
        small
        icon={Table2}
        title="No list on this sheet yet"
        action={
          <div {...stylex.props(styles.starts)}>
            {layout && startIn(layout.row, layout.lastRow, "primary")}
            {start && start !== layout?.row && startIn(start, start, layout ? "outline" : "primary")}
          </div>
        }
      >
        A list writes one row for every submission.{!layout && !start && " Click a cell in the row where it should start."}
      </Empty>
    )
  }

  const set = (next: Partial<ListDesign>, tag?: string) => change((d) => setList(d, sheet.name, next), tag)
  const setRows = (row: number, lastRow: number) => change((d) => setListRows(d, sheet.name, row, lastRow))
  return (
    <div {...stylex.props(styles.panel)}>
      <div>
        <h3 {...stylex.props(styles.title)}>List in row {list.row}</h3>
        <p {...stylex.props(styles.text)}>Every row of the list is made like this one. What is below the list moves down.</p>
      </div>

      {repeats.length > 0 && (
        <Field label="Write one row for">
          <Select value={list.repeat ?? ""} onChange={(repeat) => set({ repeat: repeat || null })} options={[{ value: "", label: "Every submission" }, ...repeats]} />
        </Field>
      )}
      <div {...stylex.props(ruleStyles.pair)}>
        <Field label="Starts in row">
          <RowInput value={list.row} onChange={(row) => row && setRows(row, Math.max(row, list.lastRow))} />
        </Field>
        <Field label="Old entries until row">
          <RowInput value={list.lastRow} onChange={(last) => last && setRows(list.row, last)} />
        </Field>
      </div>

      <Options>
        <RuleOptions rules={list} onChange={set} sortable={inRow} />

        <Option icon={Group} title="Groups" value={list.group ? nameOf(catalog, list.group.by) : "None"} on={!!list.group}>
          <Field label="One part of the list for each" help={list.group ? undefined : "For example the district or the project."}>
            <QuestionPicker catalog={catalog} value={list.group?.by ?? null} none="No groups" only={inRow} onChange={(by) => change((d) => setGroup(d, view, layout, by))} />
          </Field>
          {list.group && (
            <>
              <div {...stylex.props(ruleStyles.pair)}>
                <Field label="Heading from row">
                  <RowInput value={list.group.headRow} empty="None" max={list.row - 1} onChange={(headRow) => list.group && set({ group: { ...list.group, headRow } })} />
                </Field>
                <Field label="Subtotal to row">
                  <RowInput value={list.group.footRow} empty="None" min={list.lastRow + 1} onChange={(footRow) => list.group && set({ group: { ...list.group, footRow } })} />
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
      </Options>

      <Button size="sm" icon={Eraser} onClick={() => change((d) => removeSheet(d, sheet.name))} style={ruleStyles.start}>
        Leave this sheet as it is in the file
      </Button>
    </div>
  )
}

const styles = stylex.create({
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  title: { fontSize: font.sm, fontWeight: 600 },
  text: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  starts: { display: "flex", flexDirection: "column", alignItems: "center", gap: space[2] },
})
