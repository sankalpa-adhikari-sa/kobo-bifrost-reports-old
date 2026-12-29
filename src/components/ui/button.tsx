import { Button as Primitive } from "@base-ui/react/button"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { LoaderCircle } from "lucide-react"
import type { ComponentProps } from "react"

import { colors, font, radius, space } from "@/styles/tokens.stylex"

type Props = Omit<ComponentProps<typeof Primitive>, "style" | "className"> & {
  variant?: "primary" | "outline" | "ghost" | "danger"
  size?: "sm" | "md" | "lg" | "icon" | "iconSm"
  icon?: LucideIcon
  /** Under way: a spinner takes the icon's place and the button waits. */
  pending?: boolean
  style?: stylex.StyleXStyles
}

export function Button({ variant = "outline", size = "md", icon: Icon, pending, disabled, style, children, ...props }: Props) {
  const sx = stylex.props(styles.base, variants[variant], sizes[size], style)
  return (
    <Primitive {...props} disabled={disabled || pending} className={`ui-button ${sx.className ?? ""}`} style={sx.style}>
      {pending ? <LoaderCircle aria-hidden {...stylex.props(styles.spin)} /> : Icon && <Icon aria-hidden />}
      {children}
    </Primitive>
  )
}

const turn = stylex.keyframes({ to: { transform: "rotate(360deg)" } })
const ring = `0 0 0 2px color-mix(in oklch, ${colors.ring} 35%, transparent)`
const open = ':is([aria-expanded="true"], [data-popup-open])'

const styles = stylex.create({
  base: {
    display: "inline-flex",
    flexShrink: 0,
    alignItems: "center",
    justifyContent: "center",
    gap: space[1.5],
    borderRadius: radius.full,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: "transparent", ":focus-visible": colors.ring },
    fontSize: font.ui,
    lineHeight: 1.5,
    fontWeight: 500,
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    boxShadow: { default: null, ":focus-visible": ring },
    transitionProperty: "background-color, color, border-color, box-shadow",
    transitionDuration: "150ms",
    opacity: { default: 1, ":is([data-disabled])": 0.5 },
    pointerEvents: { default: null, ":is([data-disabled])": "none" },
  },
  spin: { animationName: turn, animationDuration: "0.8s", animationTimingFunction: "linear", animationIterationCount: "infinite" },
})

const variants = stylex.create({
  primary: {
    backgroundColor: { default: colors.primary, ":hover": `color-mix(in oklab, ${colors.primary} 85%, ${colors.background})` },
    color: colors.primaryForeground,
  },
  outline: {
    borderColor: { default: colors.border, ":focus-visible": colors.ring },
    backgroundColor: { default: colors.card, ":hover": colors.muted, [open]: colors.muted },
    color: colors.foreground,
  },
  ghost: {
    backgroundColor: { default: "transparent", ":hover": colors.muted, [open]: colors.muted },
    color: colors.foreground,
  },
  danger: {
    backgroundColor: {
      default: `color-mix(in oklch, ${colors.destructive} 10%, transparent)`,
      ":hover": `color-mix(in oklch, ${colors.destructive} 20%, transparent)`,
    },
    color: colors.destructive,
  },
})

const sizes = stylex.create({
  sm: { height: 28, paddingInline: space[2.5], fontSize: font.xs, "--button-icon": "14px" },
  md: { height: 32, paddingInline: space[3], "--button-icon": "16px" },
  lg: { height: 40, paddingInline: space[5], fontSize: font.sm, "--button-icon": "18px" },
  icon: { width: 32, height: 32, padding: 0, "--button-icon": "16px" },
  iconSm: { width: 28, height: 28, padding: 0, "--button-icon": "15px" },
})
