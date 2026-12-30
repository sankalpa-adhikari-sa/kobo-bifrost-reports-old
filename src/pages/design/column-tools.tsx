// Columns that the file itself does not have: adding one beside another, and taking it out again.
import * as stylex from "@stylexjs/stylex"
import { useMutation } from "@tanstack/react-query"
import { BetweenVerticalStart, Trash2 } from "lucide-react"
import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, Input, Select } from "@/components/ui/controls"
import { Dialog } from "@/components/ui/dialog"
import { ProblemNotice } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { cellAt, columnAt, headingRow } from "@/lib/design"
import { columnName, parseCell } from "@/lib/format"
import { space } from "@/styles/tokens.stylex"

import { type SheetEditor, useSheet } from "./context"

/** Whether a cell belongs to one column of the list: a heading or an entry, not a title over it. */
export function isInColumn({ view, table, list }: SheetEditor, row: number, col: number): boolean {
  if (list?.across) return false
  const from = list?.row ?? table?.row
  const to = list?.lastRow ?? table?.lastRow
  if (!from || !to) return false
  const inHeader = !!table && row >= table.header[0] && row <= table.header[1]
  const [first, last] = columnAt(view, list, col)
  return (inHeader || (row >= from && row <= to)) && (cellAt(view, row, col)?.span?.[0] ?? 1) <= last - first + 1
}

/** `title`: the heading of the column. */
export function ColumnTools({ title }: { title: string }) {
  const { sheet, cell, removeColumn } = useSheet()
  const [adding, setAdding] = useState(false)
  if (!cell) return null
  const { col } = parseCell(cell)
  return (
    <div {...stylex.props(styles.tools)}>
      <Button size="sm" icon={BetweenVerticalStart} onClick={() => setAdding(true)}>
        Add a column
      </Button>
      {sheet.added.some((a) => a.col === col) && (
        <Button size="sm" variant="ghost" icon={Trash2} onClick={() => void removeColumn().catch(toast.problem)}>
          Remove this column
        </Button>
      )}
      <Dialog open={adding} onClose={() => setAdding(false)} title="Add a column" description={`It gets the lines, the font and the width of the column beside it${sheet.lists.length > 1 ? ", in all lists of this sheet" : ""}. Your Excel file itself stays as it is.`}>
        {adding && <AddColumn col={col} beside={title || `column ${columnName(col)}`} onDone={() => setAdding(false)} />}
      </Dialog>
    </div>
  )
}

function AddColumn({ col, beside, onDone }: { col: number; beside: string; onDone: () => void }) {
  const { view, table, list, addColumn } = useSheet()
  const [heading, setHeading] = useState("")
  const [side, setSide] = useState<"before" | "after">("after")
  const name = beside.length > 40 ? `${beside.slice(0, 40).trimEnd()}…` : beside
  const add = useMutation({ mutationFn: () => addColumn(side, heading), onSuccess: onDone })
  return (
    <form
      {...stylex.props(styles.form)}
      onSubmit={(e) => {
        e.preventDefault()
        add.mutate()
      }}
    >
      {headingRow(view, table, columnAt(view, list, col)) !== null && (
        <Field label="Heading">
          <Input autoFocus value={heading} onValueChange={setHeading} />
        </Field>
      )}
      <Field label="Place">
        <Select
          value={side}
          onChange={setSide}
          options={[
            { value: "after", label: `After “${name}”` },
            { value: "before", label: `Before “${name}”` },
          ]}
        />
      </Field>
      {add.error && <ProblemNotice error={add.error} />}
      <Button type="submit" variant="primary" pending={add.isPending} style={styles.submit}>
        Add column
      </Button>
    </form>
  )
}

const styles = stylex.create({
  tools: { display: "flex", flexWrap: "wrap", gap: space[1.5] },
  form: { display: "flex", flexDirection: "column", gap: space[4] },
  submit: { alignSelf: "flex-end" },
})
