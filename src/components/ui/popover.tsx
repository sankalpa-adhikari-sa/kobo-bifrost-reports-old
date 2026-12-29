import { Popover as Primitive } from "@base-ui/react/popover"
import * as stylex from "@stylexjs/stylex"
import type { ReactElement, ReactNode } from "react"

import { colors, font, shadows } from "@/styles/tokens.stylex"

import { popupWithHotkeys } from "./overlay-hotkeys"

/** A card with settings, opened from a button. */
export function Popover({
  trigger,
  label,
  open,
  onOpenChange,
  align = "end",
  children,
  style,
}: {
  trigger: ReactElement
  label: string
  open: boolean
  onOpenChange: (open: boolean) => void
  align?: "start" | "end"
  children: ReactNode
  style?: stylex.StyleXStyles
}) {
  return (
    <Primitive.Root open={open} onOpenChange={onOpenChange}>
      <Primitive.Trigger render={trigger} />
      <Primitive.Portal>
        <Primitive.Positioner align={align} sideOffset={4} {...stylex.props(styles.positioner)}>
          <Primitive.Popup aria-label={label} render={popupWithHotkeys} {...stylex.props(styles.popup, style)}>
            {children}
          </Primitive.Popup>
        </Primitive.Positioner>
      </Primitive.Portal>
    </Primitive.Root>
  )
}

const moving = ":is([data-starting-style], [data-ending-style])"

const styles = stylex.create({
  positioner: { isolation: "isolate", zIndex: 60, outline: "none" },
  popup: {
    width: 300,
    maxHeight: "var(--available-height)",
    overflowY: "auto",
    borderRadius: 12,
    backgroundColor: colors.popover,
    boxShadow: shadows.menu,
    fontSize: font.ui,
    outline: "none",
    transformOrigin: "var(--transform-origin)",
    opacity: { default: 1, [moving]: 0 },
    transform: { default: "none", [moving]: "scale(0.97)" },
    transitionProperty: "opacity, transform",
    transitionDuration: "120ms",
    transitionTimingFunction: "ease-out",
  },
})
