import { Tabs as Primitive } from "@base-ui/react/tabs"
import * as stylex from "@stylexjs/stylex"

import { colors, font, radius, space } from "@/styles/tokens.stylex"

/** Round tabs over a list, each showing some of its rows. The fill slides to the one that is on. */
export function PillTabs<T extends string>({ label, value, onChange, options }: { label: string; value: T; onChange: (value: T) => void; options: readonly { value: T; label: string; count?: number }[] }) {
  return (
    <Primitive.Root value={value} onValueChange={(v) => onChange(v as T)}>
      <Primitive.List aria-label={label} {...stylex.props(styles.list)}>
        <Primitive.Indicator {...stylex.props(styles.indicator)} />
        {options.map((o) => (
          <Primitive.Tab key={o.value} value={o.value} {...stylex.props(styles.tab)}>
            {o.label}
            {o.count != null && <span {...stylex.props(styles.count)}>{o.count.toLocaleString("en")}</span>}
          </Primitive.Tab>
        ))}
      </Primitive.List>
    </Primitive.Root>
  )
}

const active = ":is([data-active])"

const styles = stylex.create({
  list: { position: "relative", zIndex: 0, display: "inline-flex", alignItems: "center", gap: space[1] },
  // Base UI gives the current tab's box as CSS variables.
  indicator: {
    position: "absolute",
    zIndex: -1,
    top: "var(--active-tab-top)",
    left: "var(--active-tab-left)",
    width: "var(--active-tab-width)",
    height: "var(--active-tab-height)",
    borderRadius: radius.full,
    backgroundColor: `color-mix(in oklch, ${colors.foreground} 10%, transparent)`,
    transitionProperty: "left, top, width, height",
    transitionDuration: "200ms",
    transitionTimingFunction: "cubic-bezier(0.22, 1, 0.36, 1)",
  },
  tab: {
    display: "inline-flex",
    flexShrink: 0,
    alignItems: "center",
    gap: space[1.5],
    height: 28,
    paddingInline: 11,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, [active]: "transparent" },
    borderRadius: radius.full,
    fontSize: font.xs,
    fontWeight: 500,
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground, [active]: colors.foreground },
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` },
    transitionProperty: "color, border-color",
    transitionDuration: "150ms",
  },
  count: { color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
})
