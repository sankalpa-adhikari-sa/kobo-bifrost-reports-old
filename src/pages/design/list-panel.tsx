// The list of a sheet: which submissions, in which order, and which rows of the file.
import { Collapsible } from "@base-ui/react/collapsible"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { ArrowDownUp, ChevronDown, CopyCheck, Eraser, Group, ListFilter, Plus, Table2, Trash2, UnfoldVertical } from "lucide-react"
import type { ComponentProps, ReactNode } from "react"
import { useCallback, useEffect, useRef, useState } from "react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Field, Input, Select, Switch } from "@/components/ui/controls"
import { Empty } from "@/components/ui/feedback"
import type { Filter } from "@/lib/bindings/Filter"
import type { FilterOp } from "@/lib/bindings/FilterOp"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import { removeSheet, setGroup, setList, setListRows } from "@/lib/design"
import { parseCell } from "@/lib/format"
import { labelIn, type Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"

export function ListPanel() {
  const { sheet, view, layout, change, cell, catalog } = useEditor()
  const { list } = sheet
  const repeats = catalog.groups.filter((g) => g.kind === "repeat").flatMap((g) => (g.questions[0]?.field.repeat ? [{ value: g.questions[0].field.repeat, label: `Every entry of “${g.title}”` }] : []))
  const own = useCallback((q: Question) => !q.field.repeat, [])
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
  const setFilter = (i: number, f: Partial<Filter>, tag?: string) => set({ filters: list.filters.map((x, n) => (n === i ? { ...x, ...f } : x)) }, tag)
  const name = (key: string) => catalog.byKey.get(key)?.label ?? "A question that is gone"
  const [first, ...others] = list.sort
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
      <div {...stylex.props(styles.pair)}>
        <Field label="Starts in row">
          <RowInput value={list.row} onChange={(row) => row && setRows(row, Math.max(row, list.lastRow))} />
        </Field>
        <Field label="Old entries until row">
          <RowInput value={list.lastRow} onChange={(last) => last && setRows(list.row, last)} />
        </Field>
      </div>

      <ul {...stylex.props(styles.options)}>
        <Option icon={ListFilter} title="Submissions" value={list.filters.length === 0 ? "All" : list.filters.length === 1 ? "1 condition" : `${list.filters.length} conditions`} on={list.filters.length > 0}>
          {list.filters.length !== 1 && <p {...stylex.props(styles.hint)}>{list.filters.length === 0 ? "All submissions are in the list. Add a condition to have only some of them." : "All of these have to be true."}</p>}
          {list.filters.map((f, i) => (
            <FilterRow
              // The rows have no identity of their own.
              key={`${i}-${f.key}`}
              filter={f}
              only={own}
              onChange={(next, typing) => setFilter(i, next, typing ? `filter-${i}` : undefined)}
              onRemove={() => set({ filters: list.filters.filter((_, n) => n !== i) })}
            />
          ))}
          <QuestionPicker catalog={catalog} value={null} only={own} onChange={(key) => key && set({ filters: [...list.filters, { key, op: "is", value: "" }] })} trigger={<Add>Add a condition</Add>} />
        </Option>

        <Option icon={ArrowDownUp} title="Order" value={first ? name(first.key) + (others.length > 0 ? ` +${others.length}` : "") : "Oldest first"} on={!!first}>
          {!first && <p {...stylex.props(styles.hint)}>The oldest submission comes first.</p>}
          {list.sort.map((s, i) => (
            <Rule key={`${i}-${s.key}`} onRemove={() => set({ sort: list.sort.filter((_, n) => n !== i) })} picker={<QuestionPicker catalog={catalog} value={s.key} only={inRow} onChange={(key) => key && set({ sort: list.sort.map((x, n) => (n === i ? { ...x, key } : x)) })} />}>
              <Select
                aria-label="Direction"
                value={s.descending ? "down" : "up"}
                onChange={(v) => set({ sort: list.sort.map((x, n) => (n === i ? { ...x, descending: v === "down" } : x)) })}
                options={directionsOf(catalog.byKey.get(s.key))}
              />
            </Rule>
          ))}
          <QuestionPicker
            catalog={catalog}
            value={null}
            only={inRow}
            onChange={(key) => key && set({ sort: [...list.sort, { key, descending: false }] })}
            trigger={<Add>{first ? "Then by another question" : "Order by a question"}</Add>}
          />
        </Option>

        <Option icon={CopyCheck} title="Same person twice" value={list.newestPer ? "Newest only" : "Keep all"} on={!!list.newestPer}>
          <Field label="Keep only the newest for each" help={list.newestPer ? undefined : "For example the farmer or the citizenship number."}>
            <QuestionPicker catalog={catalog} value={list.newestPer} none="Keep all" only={own} onChange={(newestPer) => set({ newestPer })} />
          </Field>
        </Option>

        <Option icon={Group} title="Groups" value={list.group ? name(list.group.by) : "None"} on={!!list.group}>
          <Field label="One part of the list for each" help={list.group ? undefined : "For example the ward or the programme."}>
            <QuestionPicker catalog={catalog} value={list.group?.by ?? null} none="No groups" only={inRow} onChange={(by) => change((d) => setGroup(d, view, layout, by))} />
          </Field>
          {list.group && (
            <>
              <div {...stylex.props(styles.pair)}>
                <Field label="Heading from row">
                  <RowInput value={list.group.headRow} empty="None" max={list.row - 1} onChange={(headRow) => list.group && set({ group: { ...list.group, headRow } })} />
                </Field>
                <Field label="Subtotal to row">
                  <RowInput value={list.group.footRow} empty="None" min={list.lastRow + 1} onChange={(footRow) => list.group && set({ group: { ...list.group, footRow } })} />
                </Field>
              </div>
              <p {...stylex.props(styles.hint)}>The heading and the subtotal are written again for every group.</p>
            </>
          )}
        </Option>

        <li {...stylex.props(styles.option, styles.head, styles.switch)}>
          <UnfoldVertical size={14} aria-hidden {...stylex.props(styles.faint)} />
          <div {...stylex.props(styles.grow)}>
            <Switch label="Taller rows for long answers" checked={list.growRows} onChange={(growRows) => set({ growRows })} />
          </div>
        </li>
      </ul>

      <Button size="sm" icon={Eraser} onClick={() => change((d) => removeSheet(d, sheet.name))} style={styles.start}>
        Leave this sheet as it is in the file
      </Button>
    </div>
  )
}

// Clicking a cell shows the Cell tab; back here, what was open still is.
const opened = new Set<string>()
const UNFOLD = 150

/** One choice about the list: what it is now, and the controls under it once it is opened. */
function Option({ icon: Icon, title, value, on, children }: { icon: LucideIcon; title: string; value: string; on: boolean; children: ReactNode }) {
  const [open, setOpen] = useState(() => opened.has(title))
  const item = useRef<HTMLLIElement>(null)
  const show = (next: boolean) => {
    opened[next ? "add" : "delete"](title)
    setOpen(next)
    // Near the bottom it opens out of sight, so once it has its height the panel follows.
    if (next) setTimeout(() => item.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }), UNFOLD + 20)
  }
  return (
    <Collapsible.Root open={open} onOpenChange={show} render={<li ref={item} />} {...stylex.props(styles.option)}>
      <Collapsible.Trigger {...stylex.props(styles.head, styles.trigger, stylex.defaultMarker())}>
        <Icon size={14} aria-hidden {...stylex.props(styles.faint)} />
        <span {...stylex.props(styles.name)}>{title}</span>
        <span title={on ? value : undefined} {...stylex.props(styles.value, on && styles.valueOn)}>
          {value}
        </span>
        <ChevronDown size={14} aria-hidden {...stylex.props(styles.faint, styles.chevron)} />
      </Collapsible.Trigger>
      <Collapsible.Panel {...stylex.props(styles.fold)}>
        <div {...stylex.props(styles.body)}>{children}</div>
      </Collapsible.Panel>
    </Collapsible.Root>
  )
}

/** A question with a button to remove it, and what is asked of it. */
function Rule({ picker, onRemove, children }: { picker: ReactNode; onRemove: () => void; children: ReactNode }) {
  return (
    <div {...stylex.props(styles.rule)}>
      <div {...stylex.props(styles.ruleTop)}>
        {picker}
        <Button variant="ghost" size="iconSm" icon={Trash2} aria-label="Remove" onClick={onRemove} />
      </div>
      {children}
    </div>
  )
}

/** The `trigger` of a QuestionPicker that adds a rule. */
function Add(props: ComponentProps<typeof Button>) {
  return <Button size="sm" icon={Plus} {...props} style={styles.start} />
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

/** Takes the number when the person is done typing, not at every digit. */
function RowInput({ value, onChange, empty, min = 1, max = 1_000_000 }: { value: number | null; onChange: (row: number | null) => void; empty?: string; min?: number; max?: number }) {
  const [typed, setTyped] = useState(value === null ? "" : String(value))
  useEffect(() => setTyped(value === null ? "" : String(value)), [value])
  const done = () => {
    if (typed.trim() === "" && empty) return value !== null && onChange(null)
    const row = Math.min(max, Math.max(min, Math.trunc(Number(typed))))
    if (!Number.isFinite(row) || typed.trim() === "") return setTyped(value === null ? "" : String(value))
    setTyped(String(row))
    if (row !== value) onChange(row)
  }
  return <Input inputMode="numeric" value={typed} placeholder={empty} onValueChange={setTyped} onBlur={done} onKeyDown={(e) => e.key === "Enter" && done()} />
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

function FilterRow({ filter, only, onChange, onRemove }: { filter: Filter; only: (q: Question) => boolean; onChange: (f: Partial<Filter>, typing?: boolean) => void; onRemove: () => void }) {
  const { catalog, design } = useEditor()
  const question = catalog.byKey.get(filter.key)
  const kind = question?.field.kind
  const ops = opsFor(question)
  const op = ops.some((o) => o.value === filter.op) ? filter.op : (ops[0]?.value ?? "answered")
  const needsValue = op !== "answered" && op !== "notAnswered"
  return (
    <Rule onRemove={onRemove} picker={<QuestionPicker catalog={catalog} value={filter.key} only={only} onChange={(key) => key && onChange({ key, op: "is", value: "" })} />}>
      <div {...stylex.props(needsValue ? styles.pair : undefined)}>
        <Select aria-label="Condition" value={op} onChange={(next) => onChange({ op: next })} options={ops} />
        {needsValue &&
          (question && question.field.choices.length > 0 && op !== "contains" ? (
            <Select
              aria-label="Answer"
              value={filter.value}
              onChange={(value) => onChange({ value })}
              options={[...(filter.value ? [] : [{ value: "", label: "Choose…" }]), ...question.field.choices.map((c) => ({ value: c.name, label: labelIn(c.labels, design.language, c.name) }))]}
            />
          ) : (
            <Input
              aria-label="Value"
              type={kind === "date" || kind === "dateTime" ? "date" : "text"}
              inputMode={kind === "number" ? "decimal" : undefined}
              value={filter.value}
              onValueChange={(value) => onChange({ value }, true)}
            />
          ))}
      </div>
    </Rule>
  )
}

const moving = ":is([data-starting-style], [data-ending-style])"

const styles = stylex.create({
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  title: { fontSize: font.sm, fontWeight: 600 },
  text: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  hint: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  pair: { display: "grid", gridTemplateColumns: "1fr 1fr", gap: space[2] },
  start: { alignSelf: "flex-start" },
  starts: { display: "flex", flexDirection: "column", alignItems: "center", gap: space[2] },
  options: { borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.card },
  option: { scrollMarginBlock: space[3], borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  head: { display: "flex", alignItems: "center", gap: space[2], width: "100%", minHeight: 40, paddingInline: 10, fontSize: font.ui, fontWeight: 500, textAlign: "start" },
  trigger: { borderRadius: radius.lg, cursor: "pointer", outline: "none", boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` } },
  switch: { paddingInlineEnd: space[2] },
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
