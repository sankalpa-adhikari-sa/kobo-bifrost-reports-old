// How one answer is written: only the choices that make sense for its kind of question.
import * as stylex from "@stylexjs/stylex"
import { Plus } from "lucide-react"
import { useRef, useState } from "react"

import { useNepal } from "@/components/country"
import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Checkbox, Field, Input, Select } from "@/components/ui/controls"
import { Menu } from "@/components/ui/menu"
import type { AreaUnit } from "@/lib/bindings/AreaUnit"
import type { DateStyle } from "@/lib/bindings/DateStyle"
import type { FieldKind } from "@/lib/bindings/FieldKind"
import type { Format } from "@/lib/bindings/Format"
import type { Pick } from "@/lib/bindings/Pick"
import type { WriteAs } from "@/lib/bindings/WriteAs"
import { forCountry, isInWords, unknownNames } from "@/lib/design"
import { labelIn, type Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"

const dates: { value: DateStyle; label: string; hint: string }[] = [
  { value: "excel", label: "Excel date", hint: "Looks as the cell is formatted" },
  { value: "bs", label: "Nepali date", hint: "2083/9/14" },
  { value: "bsFull", label: "Nepali date, two digits", hint: "2083/09/14" },
  { value: "bsLong", label: "Nepali date, long", hint: "14 पुस 2083" },
  { value: "bsMonth", label: "Nepali month", hint: "पुस, 2083" },
  { value: "bsYear", label: "Nepali fiscal year", hint: "2083/084" },
  { value: "long", label: "With the month's name", hint: "29 December 2026" },
  { value: "dayFirst", label: "Day first", hint: "29/12/2026" },
  { value: "monthFirst", label: "Month first", hint: "12/29/2026" },
  { value: "iso", label: "Year first", hint: "2026-12-29" },
  { value: "month", label: "Only the month", hint: "December 2026" },
  { value: "year", label: "Only the year", hint: "2026" },
]

const digits = [
  { value: "asIs", label: "As they are" },
  { value: "nepali", label: "Nepali digits ०१२" },
  { value: "latin", label: "English digits 012" },
] as const

const picksOf = (isDate: boolean): { value: Pick; label: string }[] => [
  { value: "newest", label: "The newest answer" },
  { value: "oldest", label: "The oldest answer" },
  { value: "all", label: "Every different answer" },
  ...(isDate ? [] : [{ value: "sum" as const, label: "All added up" }]),
  { value: "smallest", label: isDate ? "The earliest date" : "The smallest" },
  { value: "largest", label: isDate ? "The latest date" : "The largest" },
]

const inWords: { value: WriteAs; label: string; hint?: string }[] = [
  { value: "wordsEnglish", label: "An amount in English words", hint: "one thousand two hundred" },
  { value: "words", label: "An amount in Nepali words", hint: "एक हजार दुई सय रुपैया" },
]

const inExcel: { value: WriteAs; label: string; hint?: string }[] = [
  { value: "auto", label: "Automatic", hint: "Numbers as numbers, the rest as text" },
  { value: "text", label: "Always text", hint: "Keeps 0 at the start, as in phone numbers" },
  { value: "number", label: "Always a number", hint: "So Excel can add it up" },
  ...inWords,
]

const inWord: { value: WriteAs; label: string; hint?: string }[] = [
  { value: "auto", label: "As answered" },
  { value: "moneyThousands", label: "An amount", hint: "149,589.00" },
  { value: "money", label: "An amount, with lakhs", hint: "1,49,589.00" },
  ...inWords,
]

const units: { value: AreaUnit; label: string }[] = [
  { value: "kattha", label: "Kattha" },
  { value: "bigha", label: "Bigha" },
  { value: "dhur", label: "Dhur" },
  { value: "ropani", label: "Ropani" },
  { value: "aana", label: "Aana" },
  { value: "hectare", label: "Hectare" },
  { value: "squareMetre", label: "Square metre" },
]

type FormatProps = {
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

export function FormatOptions({ format, onChange, question, kind, many, alone }: FormatProps) {
  const { report, catalog } = useEditor()
  const nepal = useNepal()
  const { word } = report.info
  const isDate = kind === "date" || kind === "dateTime"
  const isChoice = kind === "selectOne" || kind === "selectMany"
  // What a form works out is a number or a text; its example tells which.
  const isNumber = kind === "number" || (kind === "calculated" && !/[^\d०-९.,\s-]/.test(question?.sample ?? ""))
  // In Word there is no cell to say how a date looks.
  const date = word && format.date === "excel" ? "iso" : format.date
  const several = !format.picked && (kind === "selectMany" || (many && format.pick === "all")) && kind !== "photo"
  return (
    <div {...stylex.props(styles.options)}>
      {many && (
        <Field label="When there are several submissions, write">
          <Select value={format.pick} onChange={(pick) => onChange({ pick })} options={picksOf(isDate)} />
        </Field>
      )}
      {kind === "photo" && !word && (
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
          <Select value={date} onChange={(next) => onChange({ date: next })} options={forCountry(word ? dates.filter((d) => d.value !== "excel") : dates, nepal, date)} />
        </Field>
      )}
      {isChoice && question && <ChoiceOptions format={format} onChange={onChange} question={question} />}
      {several && <Between format={format} onChange={onChange} />}
      {isNumber && <NumberOptions format={format} onChange={onChange} />}
      {(isNumber || kind === "text" || kind === "calculated") && (
        <Field label="Write it as">
          <Select value={word && !inWord.some((o) => o.value === format.writeAs) ? "auto" : format.writeAs} onChange={(writeAs) => onChange({ writeAs })} options={forCountry(word ? inWord : inExcel, nepal, format.writeAs)} />
        </Field>
      )}
      {(nepal || format.digits !== "asIs") && (!isDate || date !== "excel") && kind !== "media" && kind !== "photo" && (
        <Field label="Digits">
          <Select value={format.digits} onChange={(d) => onChange({ digits: d })} options={digits} />
        </Field>
      )}
      {question && !format.picked && (
        <>
          <Field label="When there is no answer, take that of">
            <QuestionPicker catalog={catalog} value={format.otherwise} none="No other question" only={(q) => q.key !== question.key} onChange={(otherwise) => onChange({ otherwise })} />
          </Field>
          <Field label={format.otherwise ? "When both have none, write" : "Or write"}>
            <Input value={format.empty} placeholder="Nothing" onValueChange={(empty) => onChange({ empty })} />
          </Field>
        </>
      )}
    </div>
  )
}

const betweens = [
  { value: ", ", label: "Comma" },
  { value: "\n", label: "New line" },
  { value: " / ", label: "Slash" },
  { value: " र ", label: "र" },
  { value: " तथा ", label: "तथा" },
  { value: " and ", label: "and" },
]

function Between({ format, onChange }: { format: Format; onChange: FormatProps["onChange"] }) {
  const nepal = useNepal()
  const between = format.separator ?? ", "
  return (
    <div {...stylex.props(styles.pair)}>
      <Field label="Between them">
        <Select value={between} onChange={(s) => onChange({ separator: s === ", " ? null : s })} options={forCountry(betweens, nepal, between)} />
      </Field>
      <Field label="Before the last">
        <Select value={format.lastSeparator ?? ""} onChange={(s) => onChange({ lastSeparator: s || null })} options={[{ value: "", label: "The same" }, ...forCountry(betweens, nepal, format.lastSeparator ?? "").filter((o) => o.value !== between)]} />
      </Field>
    </div>
  )
}

/** A calculation with other blanks: `[total cost] * 50%`. */
export function SumOptions({ formula, names, onFormula, format, onChange }: { formula: string; names: readonly string[]; onFormula: (formula: string) => void; format: Format; onChange: FormatProps["onChange"] }) {
  const nepal = useNepal()
  const input = useRef<HTMLInputElement>(null)
  const [unknown] = unknownNames(formula, names)
  const insert = (name: string) => {
    const at = input.current?.selectionStart ?? formula.length
    onFormula(`${formula.slice(0, at)}[${name}]${formula.slice(at)}`)
    input.current?.focus()
  }
  return (
    <div {...stylex.props(styles.options)}>
      <Field label="Calculate" help={unknown === undefined ? "With + − × ÷ and %, such as [Total] * 50%." : `No blank is called “${unknown}”, so the app asks you for it when it makes the file.`}>
        <Input ref={input} value={formula} placeholder="[Total] * 50%" onValueChange={onFormula} />
      </Field>
      <Menu
        align="start"
        trigger={
          <Button size="sm" icon={Plus} style={styles.start}>
            Another blank
          </Button>
        }
        items={names.map((label) => ({ label, onClick: () => insert(label) }))}
      />
      <Field label="Write it as">
        <Select value={format.writeAs} onChange={(writeAs) => onChange({ writeAs })} options={[...forCountry(inWord.slice(1), nepal, format.writeAs), { value: "number", label: "A plain number" }]} />
      </Field>
      {!isInWords(format.writeAs) && (nepal || format.digits !== "asIs") && (
        <Field label="Digits">
          <Select value={format.digits} onChange={(d) => onChange({ digits: d })} options={digits} />
        </Field>
      )}
    </div>
  )
}

function NumberOptions({ format, onChange }: { format: Format; onChange: FormatProps["onChange"] }) {
  const { catalog } = useEditor()
  const nepal = useNepal()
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
        onChange={(on) => onChange({ area: on ? { unitKey: "", to: nepal ? "kattha" : "hectare" } : null })}
      />
      {area && (
        <div {...stylex.props(styles.inner)}>
          <Field label="Its unit is the answer to">
            <QuestionPicker catalog={catalog} value={area.unitKey || null} onChange={(key) => onChange({ area: { ...area, unitKey: key ?? "" } })} />
          </Field>
          <Field label="Write it in">
            <Select value={area.to} onChange={(to) => onChange({ area: { ...area, to } })} options={forCountry(units, nepal, area.to)} />
          </Field>
        </div>
      )}
    </>
  )
}

const YES = ["yes", "y", "true", "1", "ho", "xa", "chha", "cha"]

function ChoiceOptions({ format, onChange, question }: { format: Format; onChange: FormatProps["onChange"]; question: Question }) {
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
  start: { alignSelf: "flex-start" },
  inner: { display: "flex", flexDirection: "column", gap: space[3], paddingInlineStart: space[3], borderInlineStartWidth: 2, borderInlineStartStyle: "solid", borderInlineStartColor: colors.border },
  pair: { display: "grid", gridTemplateColumns: "1fr 1fr", gap: space[2] },
  words: { display: "flex", flexDirection: "column", gap: space[2] },
  wordsHead: { display: "flex", flexWrap: "wrap", gap: space[2] },
  word: { display: "grid", gridTemplateColumns: "1fr 1fr", alignItems: "center", gap: space[2], fontSize: font.xs },
  wordName: { overflowWrap: "anywhere", color: colors.mutedForeground, borderRadius: radius.sm },
})
