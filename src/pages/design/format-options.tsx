// How one answer is written: only the choices that make sense for its kind of question.
import * as stylex from "@stylexjs/stylex"
import { useState } from "react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Checkbox, Field, Input, Select } from "@/components/ui/controls"
import type { AreaUnit } from "@/lib/bindings/AreaUnit"
import type { FieldKind } from "@/lib/bindings/FieldKind"
import type { Format } from "@/lib/bindings/Format"
import { labelIn, type Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"

const dates = [
  { value: "excel", label: "Excel date", hint: "Looks as the cell is formatted" },
  { value: "bs", label: "Nepali date", hint: "2083/9/14" },
  { value: "bsLong", label: "Nepali date, long", hint: "14 पुस 2083" },
  { value: "iso", label: "Year first", hint: "2026-12-29" },
  { value: "dayFirst", label: "Day first", hint: "29/12/2026" },
] as const

const digits = [
  { value: "asIs", label: "As they are" },
  { value: "nepali", label: "Nepali digits ०१२" },
  { value: "latin", label: "English digits 012" },
] as const

const picks = [
  { value: "newest", label: "The newest answer" },
  { value: "oldest", label: "The oldest answer" },
  { value: "all", label: "Every different answer" },
  { value: "sum", label: "All added up" },
  { value: "smallest", label: "The smallest" },
  { value: "largest", label: "The largest" },
] as const

const units: { value: AreaUnit; label: string }[] = [
  { value: "kattha", label: "Kattha" },
  { value: "bigha", label: "Bigha" },
  { value: "dhur", label: "Dhur" },
  { value: "ropani", label: "Ropani" },
  { value: "aana", label: "Aana" },
  { value: "squareMetre", label: "Square metre" },
  { value: "hectare", label: "Hectare" },
]

type Props = {
  format: Format
  onChange: (change: Partial<Format>) => void
  /** None for today's date. */
  question?: Question
  kind: FieldKind
  /** The cell stands for many submissions, so one of their answers has to be chosen. */
  many: boolean
  /** Nothing else is in the cell. */
  alone: boolean
}

export function FormatOptions({ format, onChange, question, kind, many, alone }: Props) {
  const isDate = kind === "date" || kind === "dateTime"
  const isChoice = kind === "selectOne" || kind === "selectMany"
  const isNumber = kind === "number" || kind === "calculated"
  return (
    <div {...stylex.props(styles.options)}>
      {many && (
        <Field label="When there are several submissions, write">
          <Select value={format.pick} onChange={(pick) => onChange({ pick })} options={picks} />
        </Field>
      )}
      {kind === "photo" && (
        <Field
          label="Write"
          help={format.photo ? (alone ? "It is made to fit the cell. Rows of a list get taller for it." : "A photo needs the cell for itself. Next to other things only its file name is written.") : undefined}
        >
          <Select
            value={format.photo ? "photo" : "name"}
            onChange={(v) => onChange({ photo: v === "photo" })}
            options={[
              { value: "photo", label: "The photo" },
              { value: "name", label: "Its file name" },
            ]}
          />
        </Field>
      )}
      {(isDate || (kind === "calculated" && format.date !== "excel")) && (
        <Field label="Write the date as">
          <Select value={format.date} onChange={(date) => onChange({ date })} options={dates} />
        </Field>
      )}
      {isChoice && question && <ChoiceOptions format={format} onChange={onChange} question={question} />}
      {isNumber && <NumberOptions format={format} onChange={onChange} />}
      {(isNumber || kind === "text") && (
        <Field label="Write it as">
          <Select
            value={format.writeAs}
            onChange={(writeAs) => onChange({ writeAs })}
            options={[
              { value: "auto", label: "Automatic", hint: "Numbers as numbers, the rest as text" },
              { value: "text", label: "Always text", hint: "Keeps 0 at the start, as in phone numbers" },
              { value: "number", label: "Always a number", hint: "So Excel can add it up" },
            ]}
          />
        </Field>
      )}
      {(!isDate || format.date !== "excel") && kind !== "media" && kind !== "photo" && (
        <Field label="Digits">
          <Select value={format.digits} onChange={(d) => onChange({ digits: d })} options={digits} />
        </Field>
      )}
      {question && !format.picked && (
        <Field label="When there is no answer, write">
          <Input value={format.empty} placeholder="Nothing" onValueChange={(empty) => onChange({ empty })} />
        </Field>
      )}
    </div>
  )
}

function NumberOptions({ format, onChange }: Pick<Props, "format" | "onChange">) {
  const { catalog } = useEditor()
  const { area } = format
  return (
    <>
      <Field label="Digits after the point">
        <Select
          value={format.decimals === null ? "any" : String(format.decimals)}
          onChange={(v) => onChange({ decimals: v === "any" ? null : Number(v) })}
          options={[
            { value: "any", label: "As answered" },
            { value: "0", label: "None" },
            { value: "1", label: "1" },
            { value: "2", label: "2" },
            { value: "3", label: "3" },
          ]}
        />
      </Field>
      <Checkbox
        label="This is land, turn it into another unit"
        checked={!!area}
        onChange={(on) => onChange({ area: on ? { unitKey: "", to: "kattha" } : null })}
      />
      {area && (
        <div {...stylex.props(styles.inner)}>
          <Field label="Its unit is the answer to">
            <QuestionPicker catalog={catalog} value={area.unitKey || null} onChange={(key) => onChange({ area: { ...area, unitKey: key ?? "" } })} />
          </Field>
          <Field label="Write it in">
            <Select value={area.to} onChange={(to) => onChange({ area: { ...area, to } })} options={units} />
          </Field>
        </div>
      )}
    </>
  )
}

const YES = ["yes", "y", "true", "1", "ho", "xa", "chha", "cha"]

function ChoiceOptions({ format, onChange, question }: { format: Format; onChange: Props["onChange"]; question: Question }) {
  const { design } = useEditor()
  const { choices, kind } = question.field
  const names = choices.map((c) => ({ value: c.name, label: labelIn(c.labels, design.language, c.name) }))
  const [open, setOpen] = useState(Object.keys(format.replace).length > 0 && !format.picked)
  const setText = (code: string, text: string) => {
    const { [code]: _, ...others } = format.replace
    onChange({ replace: text ? { ...others, [code]: text } : others })
  }
  const many = kind === "selectMany"
  return (
    <>
      {many && (
        <Field label="Write" help={format.picked ? "One column for each choice, with a tick when it was picked." : undefined}>
          <Select
            value={format.picked ?? ""}
            onChange={(picked) => onChange({ picked: picked || null, replace: {} })}
            options={[{ value: "", label: "All the picked answers" }, ...names.map((n) => ({ value: n.value, label: `A tick for “${n.label}”` }))]}
          />
        </Field>
      )}
      {format.picked ? (
        <div {...stylex.props(styles.pair)}>
          <Field label="When picked">
            <Input value={format.replace.yes ?? "✓"} onValueChange={(t) => onChange({ replace: { ...format.replace, yes: t } })} />
          </Field>
          <Field label="When not">
            <Input value={format.replace.no ?? ""} placeholder="Nothing" onValueChange={(t) => onChange({ replace: { ...format.replace, no: t } })} />
          </Field>
        </div>
      ) : (
        <>
          {many && (
            <Field label="Between the answers">
              <Select
                value={format.separator ?? ", "}
                onChange={(s) => onChange({ separator: s === ", " ? null : s })}
                options={[
                  { value: ", ", label: "Comma" },
                  { value: "\n", label: "New line" },
                  { value: " / ", label: "Slash" },
                  { value: " र ", label: "र" },
                ]}
              />
            </Field>
          )}
          <Checkbox label="Write the short code instead of the label" checked={format.code} onChange={(code) => onChange({ code })} />
          {choices.length > 0 && choices.length <= 60 && (
            <div {...stylex.props(styles.words)}>
              <div {...stylex.props(styles.wordsHead)}>
                <Button size="sm" onClick={() => setOpen(!open)} aria-expanded={open}>
                  {open ? "Hide the wording" : "Change the wording"}
                </Button>
                {choices.length === 2 && (
                  <Button
                    size="sm"
                    onClick={() => {
                      const yes = choices.find((c) => YES.includes(c.name.toLowerCase())) ?? choices[0]
                      onChange({ replace: Object.fromEntries(choices.map((c) => [c.name, c === yes ? "✓" : "✗"])) })
                      setOpen(true)
                    }}
                  >
                    Use ✓ and ✗
                  </Button>
                )}
              </div>
              {open &&
                names.map((n) => (
                  <label key={n.value} {...stylex.props(styles.word)}>
                    <span {...stylex.props(styles.wordName)}>{n.label}</span>
                    <Input value={format.replace[n.value] ?? ""} placeholder={format.code ? n.value : n.label} onValueChange={(t) => setText(n.value, t)} />
                  </label>
                ))}
            </div>
          )}
        </>
      )}
    </>
  )
}

const styles = stylex.create({
  options: { display: "flex", flexDirection: "column", gap: space[3] },
  inner: { display: "flex", flexDirection: "column", gap: space[3], paddingInlineStart: space[3], borderInlineStartWidth: 2, borderInlineStartStyle: "solid", borderInlineStartColor: colors.border },
  pair: { display: "grid", gridTemplateColumns: "1fr 1fr", gap: space[2] },
  words: { display: "flex", flexDirection: "column", gap: space[2] },
  wordsHead: { display: "flex", flexWrap: "wrap", gap: space[2] },
  word: { display: "grid", gridTemplateColumns: "1fr 1fr", alignItems: "center", gap: space[2], fontSize: font.xs },
  wordName: { overflowWrap: "anywhere", color: colors.mutedForeground, borderRadius: radius.sm },
})
