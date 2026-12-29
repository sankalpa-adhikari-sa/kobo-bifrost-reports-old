import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import type { ReactNode } from "react"

import { colors, font, radius, space } from "@/styles/tokens.stylex"

/** AgCom's strip of facts: equal cells side by side in one box. */
export function Summary({ items }: { items: readonly { icon: LucideIcon; label: string; value: ReactNode }[] }) {
  return (
    <dl {...stylex.props(styles.strip)}>
      {items.map(({ icon: Icon, label, value }) => (
        <div key={label} {...stylex.props(styles.cell)}>
          <dt {...stylex.props(styles.label)}>
            <Icon size={14} aria-hidden />
            {label}
          </dt>
          <dd {...stylex.props(styles.value)}>{value}</dd>
        </div>
      ))}
    </dl>
  )
}

const styles = stylex.create({
  strip: {
    display: "grid",
    gridAutoColumns: "minmax(0, 1fr)",
    gridAutoFlow: "column",
    // The lines between the cells are the box showing through.
    gap: 1,
    flexShrink: 0,
    overflow: "hidden",
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: colors.border,
    borderRadius: radius.lg,
    backgroundColor: colors.border,
  },
  cell: { display: "flex", flexDirection: "column", gap: space[1], minWidth: 0, paddingBlock: space[3], paddingInline: space[4], backgroundColor: colors.card },
  label: { display: "flex", alignItems: "center", gap: space[1.5], fontSize: font.xs, color: colors.mutedForeground },
  value: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: font.sm, fontWeight: 600, fontVariantNumeric: "tabular-nums" },
})
