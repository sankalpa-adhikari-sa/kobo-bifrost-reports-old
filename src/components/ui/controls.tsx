import { Checkbox as CheckboxPrimitive } from "@base-ui/react/checkbox"
import { Field as FieldPrimitive } from "@base-ui/react/field"
import { Input as InputPrimitive } from "@base-ui/react/input"
import { Select as SelectPrimitive } from "@base-ui/react/select"
import { Switch as SwitchPrimitive } from "@base-ui/react/switch"
import { Toggle } from "@base-ui/react/toggle"
import { ToggleGroup } from "@base-ui/react/toggle-group"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { Check, ChevronDown, Search, X } from "lucide-react"
import { type ComponentProps, type ReactNode, useRef, useState } from "react"

import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { menu } from "./menu-styles"
import { popupWithHotkeys } from "./overlay-hotkeys"

const invalid = ":is([data-invalid])"
const checked = ":is([data-checked])"
const ring = (color: string) => `0 0 0 2px color-mix(in oklch, ${color} 35%, transparent)`

/** A label over a control, with help or an error under it. */
export function Field({ label, help, error, children }: { label: ReactNode; help?: ReactNode; error?: string | null; children: ReactNode }) {
  return (
    <FieldPrimitive.Root invalid={!!error} {...stylex.props(styles.field)}>
      <FieldPrimitive.Label {...stylex.props(styles.label)}>{label}</FieldPrimitive.Label>
      {children}
      {error ? (
        <FieldPrimitive.Error match {...stylex.props(styles.error)}>
          {error}
        </FieldPrimitive.Error>
      ) : (
        help && <FieldPrimitive.Description {...stylex.props(styles.help)}>{help}</FieldPrimitive.Description>
      )}
    </FieldPrimitive.Root>
  )
}

type InputProps = Omit<ComponentProps<typeof InputPrimitive>, "style" | "className"> & { style?: stylex.StyleXStyles }

export function Input({ style, ...props }: InputProps) {
  return <InputPrimitive spellCheck={false} autoComplete="off" {...props} {...stylex.props(styles.control, style)} />
}

/** An empty one says so: some systems show today in it, as if that were chosen. */
export function DateInput({ value, onValueChange, empty, ...props }: { value: string; onValueChange: (value: string) => void; empty: string; "aria-label"?: string }) {
  const [editing, setEditing] = useState(false)
  const bare = !value && !editing
  return (
    <div {...stylex.props(styles.date)}>
      <Input type="date" value={value} onValueChange={onValueChange} onFocus={() => setEditing(true)} onBlur={() => setEditing(false)} style={[styles.dateControl, bare && styles.dateBare]} {...props} />
      {bare && (
        <span aria-hidden {...stylex.props(styles.dateEmpty)}>
          {empty}
        </span>
      )}
      {value && (
        <button type="button" aria-label="Empty this date" onClick={() => onValueChange("")} {...stylex.props(styles.searchClear)}>
          <X size={13} aria-hidden />
        </button>
      )}
    </div>
  )
}

type AreaProps = Omit<ComponentProps<"textarea">, "style" | "className"> & { onValueChange: (value: string) => void }

/** For whole sentences; it grows with them. */
export function TextArea({ onValueChange, ...props }: AreaProps) {
  return <FieldPrimitive.Control render={<textarea rows={2} spellCheck={false} {...props} onChange={(e) => onValueChange(e.target.value)} />} {...stylex.props(styles.control, styles.area)} />
}

type SearchProps = {
  value: string
  onChange: (value: string) => void
  /** What it searches: shown in the empty field, and its name. */
  label: string
  /** As wide as its place, instead of widening while typing. */
  fill?: boolean
  style?: stylex.StyleXStyles
}

/** Escape or the × empties it. */
export function SearchInput({ value, onChange, label, fill, style }: SearchProps) {
  const input = useRef<HTMLInputElement>(null)
  return (
    <div {...stylex.props(styles.search, style)}>
      <Search size={14} aria-hidden {...stylex.props(styles.searchIcon)} />
      <Input
        ref={input}
        type="search"
        aria-label={label}
        placeholder={label}
        value={value}
        onValueChange={onChange}
        onKeyDown={(e) => {
          if (e.key !== "Escape" || !value) return
          e.preventDefault()
          e.stopPropagation()
          onChange("")
        }}
        style={[styles.searchControl, fill && styles.searchFill]}
      />
      {value && (
        <button
          type="button"
          aria-label="Clear the search"
          onClick={() => {
            onChange("")
            input.current?.focus()
          }}
          {...stylex.props(styles.searchClear)}
        >
          <X size={13} aria-hidden />
        </button>
      )}
    </div>
  )
}

export type Option<T extends string> = { value: T; label: string; hint?: string }

export function Select<T extends string>({
  value,
  onChange,
  options,
  style,
  ...props
}: {
  value: T
  onChange: (value: T) => void
  options: readonly Option<T>[]
  style?: stylex.StyleXStyles
  "aria-label"?: string
  disabled?: boolean
}) {
  return (
    <SelectPrimitive.Root items={options} value={value} onValueChange={(v) => v !== null && onChange(v as T)} disabled={props.disabled}>
      <SelectPrimitive.Trigger aria-label={props["aria-label"]} {...stylex.props(styles.control, styles.trigger, style)}>
        <SelectPrimitive.Value {...stylex.props(styles.triggerText)} />
        <SelectPrimitive.Icon {...stylex.props(styles.triggerIcon)}>
          <ChevronDown size={14} />
        </SelectPrimitive.Icon>
      </SelectPrimitive.Trigger>
      <SelectPrimitive.Portal>
        <SelectPrimitive.Positioner sideOffset={4} alignItemWithTrigger={false} {...stylex.props(menu.positioner)}>
          <SelectPrimitive.Popup render={popupWithHotkeys} {...stylex.props(menu.popup)}>
            <SelectPrimitive.List>
              {options.map((o) => (
                <SelectPrimitive.Item key={o.value} value={o.value} {...stylex.props(menu.item)}>
                  <span {...stylex.props(styles.itemText)}>
                    <SelectPrimitive.ItemText>{o.label}</SelectPrimitive.ItemText>
                    {o.hint && <span {...stylex.props(styles.itemHint)}>{o.hint}</span>}
                  </span>
                  <SelectPrimitive.ItemIndicator {...stylex.props(styles.itemCheck)}>
                    <Check size={14} />
                  </SelectPrimitive.ItemIndicator>
                </SelectPrimitive.Item>
              ))}
            </SelectPrimitive.List>
          </SelectPrimitive.Popup>
        </SelectPrimitive.Positioner>
      </SelectPrimitive.Portal>
    </SelectPrimitive.Root>
  )
}

/** With `bare`, only the switch: its place says what it is for. */
export function Switch({ label, help, bare, checked: on, onChange }: { label: string; help?: ReactNode; bare?: boolean; checked: boolean; onChange: (on: boolean) => void }) {
  const control = (
    <SwitchPrimitive.Root aria-label={bare ? label : undefined} checked={on} onCheckedChange={onChange} {...stylex.props(styles.switch)}>
      <SwitchPrimitive.Thumb {...stylex.props(styles.thumb)} />
    </SwitchPrimitive.Root>
  )
  if (bare) return control
  return (
    <label {...stylex.props(styles.row)}>
      <span {...stylex.props(styles.rowText)}>
        <span>{label}</span>
        {help && <span {...stylex.props(styles.help)}>{help}</span>}
      </span>
      {control}
    </label>
  )
}

type CheckboxProps = { checked: boolean; onChange: (on: boolean) => void } & ({ label: ReactNode; bare?: false } | { label: string; bare: true })

/** With `bare`, only the box: its place says what it is for. */
export function Checkbox({ label, bare, checked: on, onChange }: CheckboxProps) {
  const box = (
    <CheckboxPrimitive.Root aria-label={bare ? label : undefined} checked={on} onCheckedChange={(v) => onChange(v)} {...stylex.props(styles.checkbox)}>
      <CheckboxPrimitive.Indicator>
        <Check size={12} strokeWidth={3} />
      </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  )
  if (bare) return box
  return (
    <label {...stylex.props(styles.row, styles.checkRow)}>
      {box}
      <span>{label}</span>
    </label>
  )
}

/** Two to four choices side by side, one of them on. */
export function Segmented<T extends string>({
  value,
  onChange,
  options,
  label,
  full,
}: {
  value: T
  onChange: (value: T) => void
  options: readonly { value: T; label: string; icon?: LucideIcon }[]
  label: string
  full?: boolean
}) {
  return (
    <ToggleGroup
      aria-label={label}
      value={[value]}
      onValueChange={(next) => next[0] && onChange(next[0] as T)}
      {...stylex.props(styles.segments, full && styles.segmentsFull)}
    >
      {options.map(({ value: v, label: text, icon: Icon }) => (
        <Toggle key={v} value={v} {...stylex.props(styles.segment, full && styles.segmentFull)}>
          {Icon && <Icon size={14} aria-hidden />}
          {text}
        </Toggle>
      ))}
    </ToggleGroup>
  )
}

const styles = stylex.create({
  field: { display: "flex", flexDirection: "column", gap: space[1.5], minWidth: 0 },
  label: { fontSize: font.ui, fontWeight: 500 },
  help: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground, fontWeight: 400 },
  error: { fontSize: font.xs, lineHeight: 1.5, color: colors.destructive },
  control: {
    width: "100%",
    minWidth: 0,
    height: 32,
    paddingInline: 10,
    fontSize: font.ui,
    color: colors.foreground,
    backgroundColor: colors.outlineBg,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, ":focus-visible": colors.ring, [invalid]: colors.destructive },
    borderRadius: radius.md,
    outline: "none",
    boxShadow: { default: null, ":focus-visible": ring(colors.ring) },
    transitionProperty: "border-color, box-shadow",
    transitionDuration: "150ms",
    opacity: { default: 1, ":disabled": 0.5, ":is([data-disabled])": 0.5 },
    "::placeholder": { color: colors.mutedForeground },
  },
  date: { position: "relative", display: "flex", alignItems: "center" },
  dateControl: { paddingInlineEnd: 30 },
  dateBare: { color: "transparent" },
  dateEmpty: { position: "absolute", insetInlineStart: 11, fontSize: font.ui, color: colors.mutedForeground, pointerEvents: "none" },
  area: { height: "auto", minHeight: 58, paddingBlock: 6, lineHeight: 1.55, resize: "vertical", fieldSizing: "content" },
  search: { position: "relative", display: "flex", alignItems: "center" },
  searchIcon: { position: "absolute", insetInlineStart: 10, color: colors.mutedForeground, pointerEvents: "none" },
  searchControl: {
    width: { default: 190, ":focus": 250 },
    height: 28,
    paddingInline: 30,
    borderColor: { default: colors.border, ":focus-visible": colors.ring },
    borderRadius: radius.full,
    backgroundColor: colors.card,
    boxShadow: null,
    transitionProperty: "width, border-color",
    transitionDuration: "160ms",
    "::-webkit-search-cancel-button": { display: "none" },
  },
  searchFill: { width: "100%" },
  searchClear: {
    position: "absolute",
    insetInlineEnd: 6,
    display: "grid",
    placeItems: "center",
    width: 20,
    height: 20,
    borderRadius: radius.full,
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.foreground} 8%, transparent)` },
    boxShadow: { default: null, ":focus-visible": ring(colors.ring) },
  },
  trigger: { display: "flex", alignItems: "center", justifyContent: "space-between", gap: space[2], textAlign: "start", cursor: "pointer" },
  triggerText: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  triggerIcon: { flexShrink: 0, color: colors.mutedForeground },
  itemText: { display: "flex", flexDirection: "column", minWidth: 0 },
  itemHint: { fontSize: font.xs, color: colors.mutedForeground },
  itemCheck: { flexShrink: 0, marginInlineStart: "auto", color: colors.primary },
  row: { display: "flex", alignItems: "center", justifyContent: "space-between", gap: space[4], fontSize: font.ui, cursor: "pointer" },
  rowText: { display: "flex", flexDirection: "column", gap: space[0.5], minWidth: 0 },
  checkRow: { justifyContent: "flex-start", gap: space[2] },
  switch: {
    display: "flex",
    flexShrink: 0,
    alignItems: "center",
    width: 34,
    height: 20,
    padding: 2,
    borderRadius: radius.full,
    cursor: "pointer",
    outline: "none",
    backgroundColor: { default: colors.input, [checked]: colors.primary },
    boxShadow: { default: null, ":focus-visible": ring(colors.ring) },
    transitionProperty: "background-color",
    transitionDuration: "150ms",
  },
  thumb: {
    width: 16,
    height: 16,
    borderRadius: radius.full,
    backgroundColor: "white",
    boxShadow: "0 1px 2px rgb(0 0 0 / 0.2)",
    transform: { default: "translateX(0)", [checked]: "translateX(14px)" },
    transitionProperty: "transform",
    transitionDuration: "150ms",
  },
  checkbox: {
    display: "flex",
    flexShrink: 0,
    alignItems: "center",
    justifyContent: "center",
    width: 18,
    height: 18,
    borderRadius: 5,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.mutedForeground, [checked]: colors.primary },
    backgroundColor: { default: "transparent", [checked]: colors.primary },
    color: colors.primaryForeground,
    cursor: "pointer",
    outline: "none",
    boxShadow: { default: null, ":focus-visible": ring(colors.ring) },
  },
  segments: { display: "inline-flex", gap: 2, padding: 2, borderRadius: radius.full, backgroundColor: colors.muted },
  segmentsFull: { display: "flex" },
  segment: {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    gap: space[1.5],
    height: 28,
    paddingInline: space[3],
    borderRadius: radius.full,
    fontSize: font.ui,
    fontWeight: 500,
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground, ":is([data-pressed])": colors.foreground },
    backgroundColor: { default: "transparent", ":is([data-pressed])": colors.card },
    boxShadow: { default: null, ":is([data-pressed])": "0 1px 2px rgb(0 0 0 / 0.08)", ":focus-visible": ring(colors.ring) },
  },
  segmentFull: { flexGrow: 1 },
})
