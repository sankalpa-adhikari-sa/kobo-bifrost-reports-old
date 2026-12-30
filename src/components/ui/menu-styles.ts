// The card and rows of every menu, list and filter.
import * as stylex from "@stylexjs/stylex"

import { colors, font, radius, shadows, space } from "@/styles/tokens.stylex"

const moving = ":is([data-starting-style], [data-ending-style])"
const highlighted = ":is([data-highlighted], [data-popup-open])"
const disabled = ":is([data-disabled])"
const hairline = `color-mix(in oklch, ${colors.foreground} 8%, transparent)`

export const menu = stylex.create({
  // Over dialogs, since menus open from inside them; under tooltips.
  positioner: { isolation: "isolate", zIndex: 65, outline: "none" },
  popup: {
    minWidth: "max(var(--anchor-width), 190px)",
    maxWidth: "min(420px, var(--available-width))",
    maxHeight: "min(440px, var(--available-height))",
    overflowX: "hidden",
    overflowY: "auto",
    paddingBlock: space[1],
    borderRadius: 12,
    backgroundColor: colors.popover,
    boxShadow: shadows.menu,
    outline: "none",
    transformOrigin: "var(--transform-origin)",
    opacity: { default: 1, [moving]: 0 },
    transform: { default: "none", [moving]: "scale(0.97)" },
    transitionProperty: "opacity, transform",
    transitionDuration: "120ms",
    transitionTimingFunction: "ease-out",
  },
  item: {
    position: "relative",
    display: "flex",
    alignItems: "center",
    gap: space[2],
    minHeight: 32,
    marginInline: space[1],
    paddingInline: 10,
    paddingBlock: space[1],
    borderRadius: radius.md,
    fontSize: font.ui,
    outline: "none",
    cursor: "pointer",
    backgroundColor: { default: null, [highlighted]: `color-mix(in oklch, ${colors.foreground} 6%, transparent)` },
    opacity: { default: 1, [disabled]: 0.5 },
    pointerEvents: { default: null, [disabled]: "none" },
  },
  danger: {
    color: colors.destructive,
    backgroundColor: { default: null, [highlighted]: `color-mix(in oklch, ${colors.destructive} 10%, transparent)` },
  },
  icon: { flexShrink: 0, color: colors.mutedForeground },
  text: { flexGrow: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  end: { flexShrink: 0, marginInlineStart: "auto", color: colors.mutedForeground },
  hint: { maxWidth: 130, paddingInlineStart: space[2], overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: font.xs },
  /** A checkbox at the start of a row, where the menu stays open for more choices. */
  box: {
    display: "grid",
    placeItems: "center",
    flexShrink: 0,
    width: 16,
    height: 16,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: `color-mix(in oklch, ${colors.foreground} 30%, transparent)`,
    borderRadius: 4,
  },
  boxOn: { borderColor: colors.primary, backgroundColor: colors.primary, color: colors.primaryForeground },
  separator: { height: 1, marginBlock: 6, backgroundColor: hairline },
  /** Something to type in at the top of a menu, with a line under it. */
  search: {
    position: "sticky",
    top: -4,
    zIndex: 1,
    display: "flex",
    alignItems: "center",
    gap: space[2],
    height: 38,
    marginTop: -4,
    marginBottom: space[1],
    paddingInline: 14,
    borderBottomWidth: 1,
    borderBottomStyle: "solid",
    borderBottomColor: hairline,
    backgroundColor: colors.popover,
  },
  input: { flexGrow: 1, minWidth: 0, height: "100%", fontSize: font.ui, outline: "none", "::placeholder": { color: colors.mutedForeground } },
  empty: { paddingInline: 14, paddingBlock: space[2], fontSize: font.ui, color: colors.mutedForeground },
  list: { outline: "none" },
})
