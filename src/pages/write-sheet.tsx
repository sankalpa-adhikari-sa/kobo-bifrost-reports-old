// Before an Excel file is made: the fields that are marked in it, such as a place or a date.
import * as stylex from "@stylexjs/stylex"
import { Ban, CircleCheckBig, Copy, CopyX, Ellipsis, Eraser, Eye, EyeOff, FileSpreadsheet, SlidersHorizontal } from "lucide-react"
import { useMemo } from "react"

import { LinkButton } from "@/components/link-button"
import { useRun } from "@/components/run"
import { Button } from "@/components/ui/button"
import { Field, Input, TextArea } from "@/components/ui/controls"
import { Empty } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { Menu, type MenuEntry } from "@/components/ui/menu"
import { Page, Panel } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import type { Design } from "@/lib/bindings/Design"
import type { Report } from "@/lib/bindings/Report"
import { isUnwritten, leaveField, noField, placesText, renameField, type SheetField, sheetFields, splitField, titleOf, writeField } from "@/lib/design"
import { plural } from "@/lib/format"
import { sentence } from "@/lib/sentence"

import { useDesignHistory } from "./design/history"
import { AskFields, writeStyles } from "./write-fields"

export function WriteSheet({ report }: { report: Report }) {
  const { id } = report.info
  const history = useDesignHistory(id, report.design)
  const { design, change } = history
  const run = useRun()
  const order = useMemo(() => report.sheets.map((s) => s.name), [report.sheets])
  const fields = useMemo(() => sheetFields(design, order), [design, order])
  const open = fields.filter((f) => isUnwritten(design, f.name)).length
  const several = design.split.kind !== "oneFile"

  // Under the sheet that has it first.
  const sheets = [...new Set(fields.map((f) => f.places[0]?.sheet ?? ""))]

  const empty = () => {
    const { written, without } = design.blanks
    const set = (blanks: Partial<Design["blanks"]>) => change((d) => ({ ...d, blanks: { ...d.blanks, ...blanks } }))
    set({ written: {}, without: [] })
    toast.done("All fields are empty", { action: { label: "Undo", onClick: () => set({ written, without }) } })
  }
  const create = async () => {
    await history.flush()
    run(report.info, "written")
  }

  return (
    <Page
      title={report.info.name}
      description="Write what only you know. Everything else comes from the submissions."
      actions={
        <>
          {fields.some((f) => design.blanks.written[f.name]) && (
            <Button icon={Eraser} onClick={empty}>
              Empty all fields
            </Button>
          )}
          <LinkButton to="/reports/$id/design" params={{ id }} icon={SlidersHorizontal}>
            Set up
          </LinkButton>
          <LinkButton to="/reports/$id/design" params={{ id }} search={{ view: "result" }} icon={Eye}>
            See the result
          </LinkButton>
        </>
      }
    >
      {fields.length === 0 && (
        <Empty small icon={CircleCheckBig} title="There is nothing to write">
          This file has no fields to write yourself. Under “Set up” you can add one to any cell, or find those that are marked in the file.
        </Empty>
      )}
      {sheets.map((sheet) => (
        <Panel key={sheet} title={sheet ? (sheets.length > 1 || order.length > 1 ? `Sheet “${sheet}”` : "In the file") : "Name of the file"} about={several && sheet ? "The same in every file" : undefined}>
          <AskFields>
            {fields
              .filter((f) => (f.places[0]?.sheet ?? "") === sheet)
              .map((f) => (
                <OneField key={f.name} field={f} fields={fields} report={report} design={design} change={change} />
              ))}
          </AskFields>
        </Panel>
      ))}

      <div {...stylex.props(writeStyles.end)}>
        <p {...stylex.props(writeStyles.quiet)}>
          {open > 0 ? `${plural(open, "field")} ${open === 1 ? "is" : "are"} empty. They stay marked in the file, so you can also finish it in Excel.` : fields.length > 0 && "Everything is written. It is kept for the next time."}
        </p>
        <Button variant="primary" size="lg" icon={FileSpreadsheet} onClick={() => void create()}>
          {several ? "Create Excel files" : "Create Excel file"}
        </Button>
      </div>
    </Page>
  )
}

type FieldProps = {
  field: SheetField
  fields: readonly SheetField[]
  report: Report
  design: Design
  change: (change: (design: Design) => Design, tag?: string | null) => void
}

function OneField({ field, fields, report, design, change }: FieldProps) {
  const { name, places } = field
  const value = design.blanks.written[name] ?? ""
  const out = design.blanks.without.includes(name)
  const set = (text: string) => change((d) => writeField(d, name, text), `write-${name}`)
  const long = value.includes("\n") || value.length > 70
  const others = fields.filter((f) => f.name !== name)
  // For what takes the field off the page.
  const changeAndSay = (next: (design: Design) => Design, title: string, description: string) => {
    const before = design
    change(next)
    toast.done(title, { description, action: { label: "Undo", onClick: () => change(() => before) } })
  }

  const items: MenuEntry[] = [
    { label: "Leave it empty in the file", icon: EyeOff, onClick: () => change((d) => leaveField(d, name, true)) },
    ...(others.length > 0 ? [{ label: "Same text as", icon: Copy, items: others.map((f) => ({ label: f.name, onClick: () => changeAndSay((d) => renameField(d, name, f.name), `“${name}” now has the text of “${f.name}”`, "You write it once for both.") })) }] : []),
    ...(places.length > 1 ? [{ label: "Write each cell on its own", icon: CopyX, onClick: () => change((d) => splitField(d, report.sheets, name)) }] : []),
    "separator",
    {
      label: "This is no field",
      icon: Ban,
      onClick: () => changeAndSay((d) => noField(d, name), `“${name}” is not asked for any more`, "The text stays as it is in the file."),
    },
  ]
  return (
    <div {...stylex.props(writeStyles.one, long && writeStyles.wide)}>
      <Field label={<span {...stylex.props(writeStyles.label, styles.beside, out && writeStyles.out)}>{name}</span>} help={out ? "It is left empty in the file." : about(field, report, design)}>
        {!out && (long ? <TextArea value={value} onValueChange={set} /> : <Input value={value} onValueChange={set} />)}
      </Field>
      {out ? (
        <Button size="sm" variant="ghost" icon={Eye} aria-label={`Write something: ${name}`} onClick={() => change((d) => leaveField(d, name, false))} style={writeStyles.leave}>
          Write something
        </Button>
      ) : (
        <div {...stylex.props(styles.more)}>
          <Menu trigger={<IconButton variant="ghost" size="iconSm" icon={Ellipsis} label={`More for ${name}`} />} items={items} />
        </div>
      )}
    </div>
  )
}

/** Where the text goes, so people know which field it is. */
function about(field: SheetField, report: Report, design: Design): string {
  const { places } = field
  const [first] = places
  if (!first) return "In the name of the file."
  if (places.length > 1) return `The same in ${placesText(places)}.`
  const view = report.sheets.find((s) => s.name === first.sheet)
  const words = sentence(field) || (view && !field.before.trim() && !field.after.trim() ? titleOf(design, view, first.cell) : "")
  // One made in the app may be called that.
  return words ? `${words} (${first.cell})` : field.name === `Cell ${first.cell}` ? "" : `Cell ${first.cell}`
}

const styles = stylex.create({
  beside: { paddingInlineEnd: 32 },
  more: { position: "absolute", insetInlineEnd: 0, top: -4 },
})
