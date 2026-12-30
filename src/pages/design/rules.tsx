// Which submissions, and in which order: the same for a list of an Excel file and for a Word file.
import { Collapsible } from "@base-ui/react/collapsible"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { ArrowDownUp, ChevronDown, CopyCheck, ListFilter, Plus, Trash2 } from "lucide-react"
import type { ComponentProps, ReactNode } from "react"
import { useEffect, useRef, useState } from "react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { DateInput, Field, Input, Select } from "@/components/ui/controls"
import type { Filter } from "@/lib/bindings/Filter"
import type { FilterOp } from "@/lib/bindings/FilterOp"
import type { Sort } from "@/lib/bindings/Sort"
import { columnName, columnNumber, plural } from "@/lib/format"
import { type Catalog, labelIn, type Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"

type Rules = { filters: Filter[]; sort: Sort[]; newestPer: string | null }
type Props = {
  rules: Rules
  /** `tag`: see useDesignHistory. */
  onChange: (change: Partial<Rules>, tag?: string) => void
  /** What it can be ordered by, when that is not every question that has one answer. */
  sortable?: (q: Question) => boolean
}

const own = (q: Question) => !q.field.repeat

const NAMED = 2
const LONGEST = 40
const short = (text: string) => (text.length > LONGEST ? `${text.slice(0, LONGEST).trimEnd()}…` : text)

/** "Decision is Suitable, Ward is 3 and 1 more condition". Nothing when every submission passes. */
export function conditionText(filters: readonly Filter[], catalog: Catalog, language: number): string {
  const texts = filters
    .filter((f) => !needsValue(f.op) || f.value.trim())
    .map((f) => {
      const choice = f.op === "contains" ? undefined : catalog.byKey.get(f.key)?.field.choices.find((c) => c.name === f.value)
      const value = needsValue(f.op) ? ` ${short(choice ? labelIn(choice.labels, language, choice.name) : f.value.trim())}` : ""
      return `${short(nameOf(catalog, f.key))} ${opName(f, catalog)}${value}`
    })
  const more = texts.length - NAMED
  return more > 0 ? `${texts.slice(0, NAMED).join(", ")} and ${plural(more, "more condition")}` : texts.join(" and ")
}

/** " where Decision is Suitable", for the end of a sentence. */
export const where = (...about: Parameters<typeof conditionText>) => {
  const text = conditionText(...about)
  return text && ` where ${text}`
}

/** Which submissions, for an `Options` list. */
export function FilterOption({ filters, all = "All submissions are in it.", onChange }: { filters: Filter[]; /** What is in it without a condition. */ all?: string; onChange: (filters: Filter[], tag?: string) => void }) {
  const { catalog } = useEditor()
  return (
    <Option icon={ListFilter} title="Submissions" value={filters.length === 0 ? "All" : plural(filters.length, "condition")} on={filters.length > 0}>
      {filters.length !== 1 && <p {...stylex.props(ruleStyles.hint)}>{filters.length === 0 ? `${all} Add a condition to have only some of them.` : "All of these have to be true."}</p>}
      {filters.map((f, i) => (
        <FilterRow
          // The rows have no identity of their own.
          key={`${i}-${f.key}`}
          filter={f}
          only={own}
          onChange={(next, typing) =>
            onChange(
              filters.map((x, n) => (n === i ? { ...x, ...next } : x)),
              typing ? `filter-${i}` : undefined,
            )
          }
          onRemove={() => onChange(filters.filter((_, n) => n !== i))}
        />
      ))}
      <QuestionPicker catalog={catalog} value={null} only={own} onChange={(key) => key && onChange([...filters, { key, op: "is", value: "" }])} trigger={<Add>Add a condition</Add>} />
    </Option>
  )
}

/** Three choices for an `Options` list. */
export function RuleOptions({ rules: { filters, sort, newestPer }, onChange, sortable }: Props) {
  const { catalog } = useEditor()
  const [first, ...others] = sort
  return (
    <>
      <FilterOption filters={filters} onChange={(next, tag) => onChange({ filters: next }, tag)} />

      <Option icon={ArrowDownUp} title="Order" value={first ? nameOf(catalog, first.key) + (others.length > 0 ? ` +${others.length}` : "") : "Oldest first"} on={!!first}>
        {!first && <p {...stylex.props(ruleStyles.hint)}>The oldest submission comes first.</p>}
        {sort.map((s, i) => (
          <Rule
            key={`${i}-${s.key}`}
            onRemove={() => onChange({ sort: sort.filter((_, n) => n !== i) })}
            picker={<QuestionPicker catalog={catalog} value={s.key} only={sortable ?? own} onChange={(key) => key && onChange({ sort: sort.map((x, n) => (n === i ? { ...x, key } : x)) })} />}
          >
            <Select
              aria-label="Direction"
              value={s.descending ? "down" : "up"}
              onChange={(v) => onChange({ sort: sort.map((x, n) => (n === i ? { ...x, descending: v === "down" } : x)) })}
              options={directionsOf(catalog.byKey.get(s.key))}
            />
          </Rule>
        ))}
        <QuestionPicker
          catalog={catalog}
          value={null}
          only={sortable ?? own}
          onChange={(key) => key && onChange({ sort: [...sort, { key, descending: false }] })}
          trigger={<Add>{first ? "Then by another question" : "Order by a question"}</Add>}
        />
      </Option>

      <Option icon={CopyCheck} title="Same person twice" value={newestPer ? "Newest only" : "Keep all"} on={!!newestPer}>
        <Field label="Keep only the newest for each" help={newestPer ? undefined : "For example the name or the registration number."}>
          <QuestionPicker catalog={catalog} value={newestPer} none="Keep all" only={own} onChange={(next) => onChange({ newestPer: next })} />
        </Field>
      </Option>
    </>
  )
}

export const nameOf = (catalog: Catalog, key: string) => catalog.byKey.get(key)?.label ?? "A question that is gone"

/** A box with one line for every choice. */
export function Options({ children }: { children: ReactNode }) {
  return <ul {...stylex.props(ruleStyles.options)}>{children}</ul>
}

// Clicking a cell or a blank shows its tab; back here, what was open still is.
const opened = new Set<string>()
const UNFOLD = 150

/** One choice about a list: what it is now, and the controls under it once it is opened. */
export function Option({ icon: Icon, title, value, on, children }: { icon: LucideIcon; title: string; value: string; on: boolean; children: ReactNode }) {
  const [open, setOpen] = useState(() => opened.has(title))
  const item = useRef<HTMLLIElement>(null)
  const show = (next: boolean) => {
    opened[next ? "add" : "delete"](title)
    setOpen(next)
    // Near the bottom it opens out of sight, so once it has its height the panel follows.
    if (next) setTimeout(() => item.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }), UNFOLD + 20)
  }
  return (
    <Collapsible.Root open={open} onOpenChange={show} render={<li ref={item} />} {...stylex.props(ruleStyles.option)}>
      <Collapsible.Trigger {...stylex.props(ruleStyles.head, ruleStyles.trigger, stylex.defaultMarker())}>
        <Icon size={14} aria-hidden {...stylex.props(ruleStyles.faint)} />
        <span {...stylex.props(ruleStyles.name)}>{title}</span>
        <span title={on ? value : undefined} {...stylex.props(ruleStyles.value, on && ruleStyles.valueOn)}>
          {value}
        </span>
        <ChevronDown size={14} aria-hidden {...stylex.props(ruleStyles.faint, ruleStyles.chevron)} />
      </Collapsible.Trigger>
      <Collapsible.Panel {...stylex.props(ruleStyles.fold)}>
        <div {...stylex.props(ruleStyles.body)}>{children}</div>
      </Collapsible.Panel>
    </Collapsible.Root>
  )
}

/** A question with a button to remove it, and what is asked of it. */
function Rule({ picker, onRemove, children }: { picker: ReactNode; onRemove: () => void; children: ReactNode }) {
  return (
    <div {...stylex.props(ruleStyles.rule)}>
      <div {...stylex.props(ruleStyles.ruleTop)}>
        {picker}
        <Button variant="ghost" size="iconSm" icon={Trash2} aria-label="Remove" onClick={onRemove} />
      </div>
      {children}
    </div>
  )
}

/** The `trigger` of a QuestionPicker that adds a rule. */
function Add(props: ComponentProps<typeof Button>) {
  return <Button size="sm" icon={Plus} {...props} style={ruleStyles.start} />
}

/** Choices go by their place in the form, the rest by number or letter. */
function directionsOf(question: Question | undefined): { value: "up" | "down"; label: string }[] {
  const kind = question?.field.kind
  const [up, down] =
    kind === "date" || kind === "dateTime" || kind === "time"
      ? ["Earliest first", "Latest first"]
      : kind === "number"
        ? ["Smallest first", "Largest first"]
        : question?.field.choices.length
          ? ["In the order of the form", "In the opposite order"]
          : ["From 1 to 9, from A to Z", "From Z to A, from 9 to 1"]
  return [
    { value: "up", label: up as string },
    { value: "down", label: down as string },
  ]
}

/** The last column of a sheet: XFD. */
export const LAST_COLUMN = 16_384

type NumberInputProps = { value: number | null; onChange: (place: number | null) => void; empty?: string; min?: number; max?: number; /** It is a column and has letters. */ letters?: boolean }

/** Takes a number when the person is done typing, not at every digit. */
export function NumberInput({ value, onChange, empty, min = 1, max = 1_000_000, letters }: NumberInputProps) {
  const shown = value === null ? "" : letters ? columnName(value) : String(value)
  const [typed, setTyped] = useState(shown)
  useEffect(() => setTyped(shown), [shown])
  const done = () => {
    if (typed.trim() === "" && empty) return value !== null && onChange(null)
    const place = Math.min(max, Math.max(min, letters ? columnNumber(typed.trim()) : Math.trunc(Number(typed))))
    if (!Number.isFinite(place) || typed.trim() === "") return setTyped(shown)
    setTyped(letters ? columnName(place) : String(place))
    if (place !== value) onChange(place)
  }
  return <Input inputMode={letters ? undefined : "numeric"} value={typed} placeholder={empty} onValueChange={setTyped} onBlur={done} onKeyDown={(e) => e.key === "Enter" && done()} />
}

const opNames: Record<FilterOp, string> = {
  is: "is",
  isNot: "is not",
  contains: "contains",
  atLeast: "is at least",
  atMost: "is at most",
  answered: "has an answer",
  notAnswered: "has no answer",
}

function opsFor(question: Question | undefined): { value: FilterOp; label: string }[] {
  const kind = question?.field.kind
  const date = kind === "date" || kind === "dateTime"
  const ops: FilterOp[] =
    kind === "selectOne" || kind === "selectMany"
      ? ["is", "isNot"]
      : date || kind === "number"
        ? ["is", "isNot", "atLeast", "atMost"]
        : kind === "location" || kind === "media" || kind === "photo"
          ? []
          : ["is", "isNot", "contains", "atLeast", "atMost"]
  const name = (op: FilterOp) => {
    if (date) return { atLeast: "is on or after", atMost: "is on or before" }[op as string] ?? opNames[op]
    if (kind === "selectMany") return { is: "includes", isNot: "does not include" }[op as string] ?? opNames[op]
    return opNames[op]
  }
  return [...ops, "answered" as const, "notAnswered" as const].map((op) => ({ value: op, label: name(op) }))
}

/** What an answer is compared with; nothing for "has an answer". */
export function FilterValue({ filter, catalog, language, onChange }: { filter: Filter; catalog: Catalog; language: number; onChange: (value: string, typing?: boolean) => void }) {
  const question = catalog.byKey.get(filter.key)
  const kind = question?.field.kind
  if (!needsValue(filter.op)) return null
  if (question && question.field.choices.length > 0 && filter.op !== "contains") {
    return (
      <Select
        aria-label="Answer"
        value={filter.value}
        onChange={(value) => onChange(value)}
        options={[{ value: "", label: filter.value ? "Any" : "Choose…" }, ...question.field.choices.map((c) => ({ value: c.name, label: labelIn(c.labels, language, c.name) }))]}
      />
    )
  }
  if (kind === "date" || kind === "dateTime") return <DateInput aria-label="Day" empty="Any day" value={filter.value} onValueChange={(value) => onChange(value, true)} />
  return <Input aria-label="Value" inputMode={kind === "number" ? "decimal" : undefined} placeholder="Any" value={filter.value} onValueChange={(value) => onChange(value, true)} />
}

export const needsValue = (op: FilterOp) => op !== "answered" && op !== "notAnswered"

/** "Visit date is on or after" */
export const filterName = (filter: Filter, catalog: Catalog) => `${nameOf(catalog, filter.key)} ${opName(filter, catalog)}`

const opName = ({ key, op }: Filter, catalog: Catalog) => opsFor(catalog.byKey.get(key)).find((o) => o.value === op)?.label ?? opNames[op]

function FilterRow({ filter, only, onChange, onRemove }: { filter: Filter; only: (q: Question) => boolean; onChange: (f: Partial<Filter>, typing?: boolean) => void; onRemove: () => void }) {
  const { catalog, design } = useEditor()
  const ops = opsFor(catalog.byKey.get(filter.key))
  const op = ops.some((o) => o.value === filter.op) ? filter.op : (ops[0]?.value ?? "answered")
  return (
    <Rule onRemove={onRemove} picker={<QuestionPicker catalog={catalog} value={filter.key} only={only} onChange={(key) => key && onChange({ key, op: "is", value: "" })} />}>
      <div {...stylex.props(needsValue(op) ? ruleStyles.pair : undefined)}>
        <Select aria-label="Condition" value={op} onChange={(next) => onChange({ op: next })} options={ops} />
        <FilterValue filter={{ ...filter, op }} catalog={catalog} language={design.language} onChange={(value, typing) => onChange({ value }, typing)} />
      </div>
    </Rule>
  )
}

const moving = ":is([data-starting-style], [data-ending-style])"

export const ruleStyles = stylex.create({
  hint: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  // A label that needs two lines leaves the fields beside each other.
  pair: { display: "grid", gridTemplateColumns: "1fr 1fr", alignItems: "end", gap: space[2] },
  start: { alignSelf: "flex-start" },
  options: { borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.card },
  option: { scrollMarginBlock: space[3], borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  head: { display: "flex", alignItems: "center", gap: space[2], width: "100%", minHeight: 40, paddingInline: 10, fontSize: font.ui, fontWeight: 500, textAlign: "start" },
  trigger: { borderRadius: radius.lg, cursor: "pointer", outline: "none", boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` } },
  switch: { paddingBlock: space[2], paddingInlineEnd: space[2] },
  grow: { flexGrow: 1, minWidth: 0 },
  name: { flexShrink: 0 },
  value: { flexGrow: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", textAlign: "end", fontWeight: 400, color: colors.mutedForeground },
  valueOn: { fontWeight: 600, color: colors.primary },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  chevron: { transitionProperty: "transform", transitionDuration: "150ms", transform: { default: "none", [stylex.when.ancestor(":is([data-panel-open])")]: "rotate(180deg)" } },
  fold: { height: { default: "var(--collapsible-panel-height)", [moving]: 0 }, overflow: "hidden", transitionProperty: "height", transitionDuration: `${UNFOLD}ms`, transitionTimingFunction: "ease-out" },
  body: { display: "flex", flexDirection: "column", gap: space[3], paddingInline: 10, paddingTop: space[0.5], paddingBottom: space[3] },
  rule: { display: "flex", flexDirection: "column", gap: space[2] },
  ruleTop: { display: "flex", alignItems: "center", gap: space[1] },
})
