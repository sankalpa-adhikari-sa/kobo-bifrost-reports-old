// AgCom's list filters: a button (or F) opens the properties, each with its values to tick. What is
// in use shows as chips under the bar: "Form is any of 2 ×".
import { Menu as Primitive } from "@base-ui/react/menu"
import * as stylex from "@stylexjs/stylex"
import { useHotkey } from "@tanstack/react-hotkeys"
import { ListFilter, Search, X } from "lucide-react"
import type { ReactElement, ReactNode } from "react"
import { useState } from "react"

import { IconButton } from "@/components/ui/icon-button"
import { MenuCard, SubMenu, TickItem } from "@/components/ui/menu"
import { menu } from "@/components/ui/menu-styles"
import { type FilterField, type Filters, isFiltered, tick } from "@/lib/filters"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

type Props<T> = { fields: readonly FilterField<T>[]; value: Filters; onChange: (next: Filters) => void }

/** The values of a property, to tick. */
function Values<T>({ field, value, onChange }: { field: FilterField<T> } & Omit<Props<T>, "fields">) {
  const filter = value[field.key]
  return field.options.map((o) => (
    <TickItem
      key={o.value}
      label={o.label}
      hint={o.count?.toLocaleString("en")}
      checked={!!filter?.values.includes(o.value)}
      onChange={(on) => onChange({ ...value, [field.key]: tick(filter, o.value, on) })}
    />
  ))
}

/** A menu whose entries are found by typing. */
export function SearchMenu({ trigger, label, none, open, onOpenChange, children }: { trigger: ReactElement; label: string; none: string; open?: boolean; onOpenChange?: (open: boolean) => void; children: ReactNode }) {
  return (
    <Primitive.FilterProvider autoHighlight>
      <Primitive.Root modal={false} open={open} onOpenChange={onOpenChange}>
        <Primitive.Trigger render={trigger} />
        <MenuCard style={styles.card}>
          <div {...stylex.props(menu.search)}>
            <Search size={14} aria-hidden {...stylex.props(menu.icon)} />
            <Primitive.Input aria-label={label} placeholder={label} {...stylex.props(menu.input)} />
          </div>
          <Primitive.Empty>
            <div {...stylex.props(menu.empty)}>{none}</div>
          </Primitive.Empty>
          <Primitive.List {...stylex.props(menu.list)}>{children}</Primitive.List>
        </MenuCard>
      </Primitive.Root>
    </Primitive.FilterProvider>
  )
}

export function FilterMenu<T>({ fields, value, onChange }: Props<T>) {
  const [open, setOpen] = useState(false)
  useHotkey("F", () => setOpen(true), { requireReset: true })
  return (
    <SearchMenu
      label="Filter by…"
      none="Nothing to filter by with that name."
      open={open}
      onOpenChange={setOpen}
      trigger={<IconButton label="Filter" icon={ListFilter} shortcut="F" active={open || isFiltered(value)} />}
    >
      {fields.map((field) => (
        <SubMenu key={field.key} label={field.label} icon={field.icon}>
          <Values field={field} value={value} onChange={onChange} />
        </SubMenu>
      ))}
    </SearchMenu>
  )
}

/** The filters in use, one chip each. Nothing when there are none. */
export function FilterChips<T>({ fields, value, onChange }: Props<T>) {
  const active = fields.filter((f) => value[f.key]?.values.length)
  if (active.length === 0) return null
  return (
    <div role="group" aria-label="Filters in use" {...stylex.props(styles.chips)}>
      {active.map((f) => {
        const filter = value[f.key] ?? { values: [] }
        const one = filter.values.length === 1 ? (f.options.find((o) => o.value === filter.values[0])?.label ?? filter.values[0]) : undefined
        const how = one ? (filter.not ? "is not" : "is") : filter.not ? "is none of" : "is any of"
        return (
          <span key={f.key} {...stylex.props(styles.chip)}>
            <span title={f.label} {...stylex.props(styles.part, styles.field)}>
              <span {...stylex.props(styles.cut)}>{f.label}</span>
            </span>
            <button
              type="button"
              title={filter.not ? "Show only these" : "Show everything but these"}
              aria-label={`${f.label} ${how}. Turn it round`}
              onClick={() => onChange({ ...value, [f.key]: { ...filter, not: !filter.not } })}
              {...stylex.props(styles.part, styles.button, styles.how)}
            >
              {how}
            </button>
            <Primitive.Root modal={false}>
              <Primitive.Trigger aria-label={`${f.label}: change what is shown`} {...stylex.props(styles.part, styles.button)}>
                <span {...stylex.props(styles.cut)}>{one ?? `${filter.values.length} values`}</span>
              </Primitive.Trigger>
              <MenuCard align="start">
                <Values field={f} value={value} onChange={onChange} />
              </MenuCard>
            </Primitive.Root>
            <button type="button" aria-label={`Remove the filter ${f.label}`} onClick={() => onChange({ ...value, [f.key]: undefined })} {...stylex.props(styles.button, styles.remove)}>
              <X size={12} aria-hidden />
            </button>
          </span>
        )
      })}
      <button type="button" onClick={() => onChange({})} {...stylex.props(styles.clear)}>
        Clear filters
      </button>
    </div>
  )
}

const focus = { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` }

const styles = stylex.create({
  card: { minWidth: 240 },
  chips: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[1.5] },
  // One pill, split by thin lines.
  chip: {
    display: "inline-flex",
    alignItems: "stretch",
    height: 28,
    overflow: "hidden",
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: colors.border,
    borderRadius: radius.full,
    backgroundColor: colors.card,
    fontSize: font.xs,
    color: colors.foreground,
  },
  part: { display: "inline-flex", alignItems: "center", paddingInline: space[2], borderInlineEndWidth: 1, borderInlineEndStyle: "solid", borderInlineEndColor: colors.border, whiteSpace: "nowrap" },
  field: { paddingInlineStart: 10, fontWeight: 500 },
  cut: { maxWidth: 220, overflow: "hidden", textOverflow: "ellipsis" },
  how: { color: { default: colors.mutedForeground, ":hover": colors.foreground } },
  button: { cursor: "pointer", outline: "none", backgroundColor: { default: "transparent", ":hover": colors.muted }, boxShadow: focus },
  remove: { display: "inline-grid", placeItems: "center", width: 28, color: { default: colors.mutedForeground, ":hover": colors.foreground } },
  clear: {
    height: 28,
    paddingInline: space[2.5],
    borderRadius: radius.full,
    fontSize: font.xs,
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    boxShadow: focus,
  },
})
