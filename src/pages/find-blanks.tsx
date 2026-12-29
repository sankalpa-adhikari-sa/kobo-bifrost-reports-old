// A finished letter becomes a template: Claude says what changes in it, people say what is right.
import * as stylex from "@stylexjs/stylex"
import { useMutation } from "@tanstack/react-query"
import { useEffect, useEffectEvent, useState } from "react"

import type { Template } from "@/components/template-drop"
import { Button } from "@/components/ui/button"
import { Checkbox, Input } from "@/components/ui/controls"
import { Dialog } from "@/components/ui/dialog"
import { Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { api } from "@/lib/api"
import type { NewBlank } from "@/lib/bindings/NewBlank"
import { byName, type Named } from "@/lib/claude"
import { plural } from "@/lib/format"
import { nearby } from "@/lib/sentence"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

type Props = { open: boolean; template: Template; formUid: string; onClose: () => void; onDone: (template: Template) => void }

export function FindBlanks({ open, onClose, ...rest }: Props) {
  return (
    <Dialog wide open={open} onClose={onClose} title="Make a template of this letter" description="Each name takes the place of a text that is another in the next letter. Your own file stays as it is.">
      <Finder {...rest} />
    </Dialog>
  )
}

type Row = Named & { on: boolean }

function Finder({ template, formUid, onDone }: Omit<Props, "open" | "onClose">) {
  const [rows, setRows] = useState<Row[]>([])
  const find = useMutation({
    mutationFn: () => api.findBlanks(template.source, formUid),
    onSuccess: (found) => setRows(byName(found).map((n) => ({ ...n, on: true }))),
  })
  const make = useMutation({
    mutationFn: (blanks: NewBlank[]) => api.putBlanks(template.source, blanks),
    onSuccess: (source) => onDone({ name: template.name, source }),
  })
  // The dialog was opened to look, so it does.
  const start = useEffectEvent(() => find.mutate())
  useEffect(() => start(), [])

  if (find.error) return <ProblemNotice error={find.error} action={<Button onClick={() => find.mutate()}>Try again</Button>} />
  if (!find.isSuccess) return <ProgressBar label="Claude is reading the letter. This can take a minute." value={null} />
  if (rows.length === 0) return <Notice>Claude found nothing that would change. In Word, write what changes in square brackets, such as [Name], and choose the file again.</Notice>
  const change = (n: number, next: Partial<Row>) => setRows((all) => all.map((r, i) => (i === n ? { ...r, ...next } : r)))
  const chosen = rows.filter((r) => r.on && r.name.trim())
  const isTwice = (r: Row) => r.on && chosen.filter((c) => c.name.trim() === r.name.trim()).length > 1
  return (
    <form
      {...stylex.props(styles.form)}
      onSubmit={(e) => {
        e.preventDefault()
        e.stopPropagation()
        make.mutate(chosen.flatMap((r) => r.places.map((p) => ({ ...p, name: r.name }))))
      }}
    >
      <ul {...stylex.props(styles.list)}>
        {rows.map((r, n) => (
          // Two rows can get the same name while someone types.
          <li key={n} {...stylex.props(styles.row, !r.on && styles.off)}>
            <div {...stylex.props(styles.tick)}>
              <Checkbox bare label={`Use “${r.name}”`} checked={r.on} onChange={(on) => change(n, { on })} />
            </div>
            <div {...stylex.props(styles.text)}>
              <Input aria-label={`Name for “${r.places[0]?.text}”`} value={r.name} disabled={!r.on} onValueChange={(name) => change(n, { name })} />
              <Places places={r.places} />
              {isTwice(r) && <p {...stylex.props(styles.twice)}>Another one has this name too, so both get the same text.</p>}
            </div>
          </li>
        ))}
      </ul>
      {make.error && <ProblemNotice error={make.error} />}
      <div {...stylex.props(styles.end)}>
        <p {...stylex.props(styles.quiet)}>If something is missing, you can write it in square brackets in Word later.</p>
        <Button type="submit" variant="primary" pending={make.isPending} disabled={chosen.length === 0}>
          Use {plural(chosen.length, "blank")}
        </Button>
      </div>
    </form>
  )
}

/** The first place in its line, and what else the name stands for. */
function Places({ places }: { places: readonly NewBlank[] }) {
  const [first, ...more] = places
  if (!first) return null
  const at = first.line.indexOf(first.text)
  const [before, after] = nearby(first.line.slice(0, Math.max(0, at)), first.line.slice(at + first.text.length))
  const others = [...new Set(more.map((p) => p.text))].filter((t) => t !== first.text)
  return (
    <p {...stylex.props(styles.quiet)}>
      {before}
      <mark {...stylex.props(styles.mark)}>{first.text}</mark>
      {after}
      {more.length > 0 && <span {...stylex.props(styles.more)}>{others.length > 0 ? `Also ${others.map((t) => `“${t}”`).join(", ")}` : `In ${places.length} places`}</span>}
    </p>
  )
}

const styles = stylex.create({
  form: { display: "flex", flexDirection: "column", gap: space[4], minHeight: 0 },
  list: { display: "flex", flexDirection: "column", overflowY: "auto", maxHeight: "50vh", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg },
  row: { display: "flex", alignItems: "flex-start", gap: space[3], padding: space[3], borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  off: { opacity: 0.55 },
  tick: { paddingTop: 7 },
  text: { display: "flex", flexDirection: "column", flexGrow: 1, gap: space[1.5], minWidth: 0 },
  quiet: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  twice: { fontSize: font.xs, lineHeight: 1.5, color: colors.warnIcon },
  mark: { paddingInline: 2, borderRadius: 3, color: "#4a3200", backgroundColor: "#fbe0a0" },
  more: { display: "block", fontSize: font.xs },
  end: { display: "flex", flexWrap: "wrap", alignItems: "center", justifyContent: "space-between", gap: space[3] },
})
