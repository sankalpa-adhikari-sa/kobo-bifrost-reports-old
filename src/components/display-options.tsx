// AgCom's display options: how a list is grouped and ordered, and which columns show. Every change
// applies at once and is remembered per list.
import { Toggle } from "@base-ui/react/toggle"
import * as stylex from "@stylexjs/stylex"
import { ArrowDown, ArrowUp, ChevronDown, SlidersHorizontal } from "lucide-react"
import { type ReactNode, useCallback, useId, useState } from "react"

import { IconButton } from "@/components/ui/icon-button"
import { Menu } from "@/components/ui/menu"
import { Popover } from "@/components/ui/popover"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

export type Choice = { value: string; label: string }

/** `sort` is a column, with `-` before it from last to first, or "" for the list's own order. */
export type DisplayPrefs = { group: string; sort: string; hidden: string[] }

export function useDisplayPrefs(list: string, defaults: DisplayPrefs): [DisplayPrefs, (patch: Partial<DisplayPrefs>) => void] {
  const key = `display.${list}`
  const [prefs, setPrefs] = useState<DisplayPrefs>(() => {
    try {
      return { ...defaults, ...(JSON.parse(localStorage.getItem(key) ?? "{}") as Partial<DisplayPrefs>) }
    } catch {
      return defaults
    }
  })
  const change = useCallback(
    (patch: Partial<DisplayPrefs>) =>
      setPrefs((old) => {
        const next = { ...old, ...patch }
        localStorage.setItem(key, JSON.stringify(next))
        return next
      }),
    [key],
  )
  return [prefs, change]
}

export function DisplayOptions({ prefs, onChange, groupings, orderings, columns }: { prefs: DisplayPrefs; onChange: (patch: Partial<DisplayPrefs>) => void; groupings: readonly Choice[]; orderings: readonly Choice[]; columns: readonly Choice[] }) {
  const [open, setOpen] = useState(false)
  const down = prefs.sort.startsWith("-")
  const by = prefs.sort.replace(/^-/, "")
  return (
    <Popover label="Display" open={open} onOpenChange={setOpen} trigger={<IconButton label="Display" icon={SlidersHorizontal} active={open} />}>
      <div {...stylex.props(styles.section)}>
        {groupings.length > 0 && (
          <Row label="Group by">
            <Small label="Group by" value={prefs.group} options={[{ value: "", label: "No groups" }, ...groupings]} onChange={(group) => onChange({ group })} />
          </Row>
        )}
        <Row label="Order by">
          <Small label="Order by" value={by} options={[{ value: "", label: "Standard" }, ...orderings]} onChange={(sort) => onChange({ sort: sort && down ? `-${sort}` : sort })} />
          {by && <IconButton label={down ? "Last to first" : "First to last"} icon={down ? ArrowDown : ArrowUp} onClick={() => onChange({ sort: down ? by : `-${by}` })} />}
        </Row>
      </div>
      {columns.length > 0 && <Columns options={columns} hidden={prefs.hidden} onChange={(hidden) => onChange({ hidden })} />}
    </Popover>
  )
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div {...stylex.props(styles.row)}>
      <span {...stylex.props(styles.label)}>{label}</span>
      {children}
    </div>
  )
}

function Small({ label, value, options, onChange }: { label: string; value: string; options: readonly Choice[]; onChange: (value: string) => void }) {
  const current = options.find((o) => o.value === value) ?? options[0]
  return (
    <Menu
      trigger={
        <button type="button" aria-label={`${label}: ${current?.label}`} {...stylex.props(styles.select)}>
          <span {...stylex.props(styles.cut)}>{current?.label}</span>
          <ChevronDown size={13} aria-hidden {...stylex.props(styles.faint)} />
        </button>
      }
      items={options.map((o) => ({ label: o.label, on: o === current, onClick: () => onChange(o.value) }))}
    />
  )
}

/** A chip for every column, pressed while it shows. */
function Columns({ options, hidden, onChange }: { options: readonly Choice[]; hidden: readonly string[]; onChange: (hidden: string[]) => void }) {
  const id = useId()
  return (
    <div {...stylex.props(styles.section)}>
      <span id={id} {...stylex.props(styles.label, styles.heading)}>
        Columns
      </span>
      <div role="group" aria-labelledby={id} {...stylex.props(styles.chips)}>
        {options.map((o) => (
          <Toggle
            key={o.value}
            pressed={!hidden.includes(o.value)}
            onPressedChange={(shown) => onChange(shown ? hidden.filter((h) => h !== o.value) : [...hidden, o.value])}
            {...stylex.props(styles.chip)}
          >
            {o.label}
          </Toggle>
        ))}
      </div>
    </div>
  )
}

const pressed = ":is([data-pressed])"
const focus = { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` }

const styles = stylex.create({
  section: {
    display: "flex",
    flexDirection: "column",
    gap: space[0.5],
    paddingBlock: space[2],
    paddingInline: space[4],
    borderTopWidth: { default: 1, ":first-child": 0 },
    borderTopStyle: "solid",
    borderTopColor: `color-mix(in oklch, ${colors.foreground} 8%, transparent)`,
  },
  row: { display: "flex", alignItems: "center", gap: space[1.5], minHeight: 34 },
  label: { flexGrow: 1, fontSize: font.xs, color: colors.mutedForeground },
  heading: { paddingBlock: space[1] },
  select: {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: space[2],
    width: 150,
    height: 28,
    paddingInline: space[2.5],
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: colors.border,
    borderRadius: radius.md,
    fontSize: font.xs,
    cursor: "pointer",
    outline: "none",
    backgroundColor: { default: colors.popover, ":hover": colors.muted },
    boxShadow: focus,
  },
  cut: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  chips: { display: "flex", flexWrap: "wrap", gap: space[1], paddingBottom: space[1] },
  chip: {
    height: 26,
    paddingInline: space[2.5],
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, [pressed]: "transparent" },
    borderRadius: radius.full,
    fontSize: font.xs,
    fontWeight: 500,
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, [pressed]: colors.foreground },
    backgroundColor: { default: "transparent", [pressed]: `color-mix(in oklch, ${colors.foreground} 8%, transparent)`, ":hover": colors.muted },
    boxShadow: focus,
    transitionProperty: "background-color, border-color, color",
    transitionDuration: "150ms",
  },
})
