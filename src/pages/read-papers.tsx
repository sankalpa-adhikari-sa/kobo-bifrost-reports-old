// Scans and photos of a person's papers: Claude reads them for the empty fields, people look it over.
import * as stylex from "@stylexjs/stylex"
import { useMutation } from "@tanstack/react-query"
import { open } from "@tauri-apps/plugin-dialog"
import { ScanText } from "lucide-react"
import { type Dispatch, type SetStateAction, useState } from "react"

import { Button } from "@/components/ui/button"
import { Checkbox, Input, Select } from "@/components/ui/controls"
import { Dialog } from "@/components/ui/dialog"
import { Notice, Pill, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api } from "@/lib/api"
import type { Person } from "@/lib/bindings/Person"
import type { PersonTexts } from "@/lib/bindings/PersonTexts"
import { type Finding, findingsOf, paperFields, wanted } from "@/lib/claude"
import { plural } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

const FILES = ["pdf", "jpg", "jpeg", "png", "webp"]

type Props = { person: Person; texts: PersonTexts; onUse: Dispatch<SetStateAction<PersonTexts>> }

export function ReadPapers({ person, texts, onUse }: Props) {
  const [shown, setShown] = useState(false)
  const [findings, setFindings] = useState<Finding[]>([])
  const read = useMutation({
    mutationFn: async (files: string[]) => {
      const fields = paperFields(person, texts)
      return findingsOf(fields, await api.readPapers(files, wanted(fields)))
    },
    onSuccess: setFindings,
  })
  const choose = async () => {
    const files = await open({ multiple: true, title: `Choose papers of ${person.who}`, filters: [{ name: "Scans and photos", extensions: FILES }] })
    if (!files?.length) return
    setShown(true)
    read.mutate(files)
  }
  const change = (n: number, next: Partial<Finding>) => setFindings((all) => all.map((f, i) => (i === n ? { ...f, ...next } : f)))
  const missing = paperFields(person, texts).filter((f) => !f.now.trim() && !findings.some((x) => x.field.id === f.id)).length
  const chosen = findings.filter((f) => f.on && f.text.trim())
  const use = () => {
    onUse((t) => chosen.reduce((next, f) => f.field.set(next, f.text.trim()), t))
    setShown(false)
    toast.done(`${plural(chosen.length, "field")} filled in`, {
      timeout: 9000,
      action: { label: "Undo", onClick: () => onUse((t) => chosen.reduce((next, f) => f.field.set(next, f.field.now), t)) },
    })
  }
  return (
    <>
      <Button icon={ScanText} onClick={() => void choose().catch(toast.problem)}>
        Read from papers
      </Button>
      <Dialog wide open={shown} onClose={() => setShown(false)} title={`From the papers of ${person.who}`} description="Compare it with the paper. Only what you tick is written into the fields.">
        {read.isPending && <ProgressBar label={`Claude is reading ${plural(read.variables?.length ?? 1, "file")}. This can take a minute.`} value={null} />}
        {read.error && (
          <ProblemNotice
            error={read.error}
            action={
              <Button onClick={() => void choose().catch(toast.problem)}>Choose other files</Button>
            }
          />
        )}
        {read.isSuccess && findings.length === 0 && <Notice>Claude found nothing in these papers that is new for the fields of this submission.</Notice>}
        {read.isSuccess && findings.length > 0 && (
          <form
            {...stylex.props(styles.form)}
            onSubmit={(e) => {
              e.preventDefault()
              use()
            }}
          >
            <ul {...stylex.props(styles.list)}>
              {findings.map((f, n) => (
                <FoundRow key={f.field.id} finding={f} onChange={(next) => change(n, next)} />
              ))}
            </ul>
            <div {...stylex.props(styles.end)}>
              <p {...stylex.props(styles.quiet)}>{missing > 0 && `${plural(missing, "empty field")} could not be found on the papers.`}</p>
              <Button type="submit" variant="primary" disabled={chosen.length === 0}>
                Fill in {plural(chosen.length, "field")}
              </Button>
            </div>
          </form>
        )}
      </Dialog>
    </>
  )
}

function FoundRow({ finding, onChange }: { finding: Finding; onChange: (next: Partial<Finding>) => void }) {
  const { field, text, quote, sure, on } = finding
  const label = `${field.name}, from the paper`
  // Typing in a field means that it should be used.
  const set = (next: string) => onChange({ text: next, on: true })
  return (
    <li {...stylex.props(styles.row)}>
      <Checkbox bare label={`Use “${field.name}”`} checked={on} onChange={(next) => onChange({ on: next })} />
      <div {...stylex.props(styles.text)}>
        <span {...stylex.props(styles.name)}>
          {field.name}
          {!sure && <Pill tone="warn">Hard to read</Pill>}
        </span>
        {field.choices.length > 0 ? (
          <Select aria-label={label} value={text} onChange={set} options={field.choices.map((c) => ({ value: c, label: c }))} />
        ) : (
          <Input aria-label={label} value={text} onValueChange={set} />
        )}
        {quote && <span {...stylex.props(styles.quiet)}>On the paper: “{quote}”</span>}
        {field.now.trim() && <span {...stylex.props(styles.quiet)}>You have now: {field.now}</span>}
      </div>
    </li>
  )
}

const styles = stylex.create({
  form: { display: "flex", flexDirection: "column", gap: space[4], minHeight: 0 },
  list: { display: "flex", flexDirection: "column", overflowY: "auto", maxHeight: "52vh", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg },
  row: { display: "flex", alignItems: "flex-start", gap: space[3], padding: space[3], borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  text: { display: "flex", flexDirection: "column", flexGrow: 1, gap: space[1.5], minWidth: 0 },
  name: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[2], minHeight: 22, fontSize: font.ui, fontWeight: 500 },
  quiet: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  end: { display: "flex", flexWrap: "wrap", alignItems: "center", justifyContent: "space-between", gap: space[3] },
})
