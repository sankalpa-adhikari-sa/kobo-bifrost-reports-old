// Before an Excel file is made: the fields that are marked in it, such as a place or a date.
import * as stylex from "@stylexjs/stylex"
import { CircleCheckBig, Eraser, Eye, FileSpreadsheet, SlidersHorizontal } from "lucide-react"
import { useMemo } from "react"

import { LinkButton } from "@/components/link-button"
import { useRun } from "@/components/run"
import { Button } from "@/components/ui/button"
import { Empty } from "@/components/ui/feedback"
import { Page, Panel } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import type { Design } from "@/lib/bindings/Design"
import type { Report } from "@/lib/bindings/Report"
import { isUnwritten, placesText, replacedFields, type SheetField, sheetFields, titleOf } from "@/lib/design"
import { plural } from "@/lib/format"
import { sentence } from "@/lib/sentence"

import { useDesignHistory } from "./design/history"
import { SheetFieldInput } from "./sheet-field"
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
                <SheetFieldInput key={f.name} field={f} fields={fields} views={report.sheets} design={design} change={change} about={about(f, report, design)} wide={70} />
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

/** Where the text goes, so people know which field it is. */
function about(field: SheetField, report: Report, design: Design): string {
  const { places } = field
  const [first] = places
  if (!first) return "In the name of the file."
  if (places.length > 1) {
    // Someone may look for a field that has the text of this one now.
    const others = new Set(replacedFields(design, report.sheets).flatMap((r) => (r.name === field.name ? [`“${r.was}”`] : [])))
    return `The same in ${placesText(places)}.${others.size > 0 ? ` Also for ${[...others].join(", ")}.` : ""}`
  }
  const view = report.sheets.find((s) => s.name === first.sheet)
  const words = sentence(field) || (view && !field.before.trim() && !field.after.trim() ? titleOf(design, view, first.cell) : "")
  // One made in the app may be called that.
  return words ? `${words} (${first.cell})` : field.name === `Cell ${first.cell}` ? "" : `Cell ${first.cell}`
}
