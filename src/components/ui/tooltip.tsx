import { Tooltip as Primitive } from "@base-ui/react/tooltip"
import * as stylex from "@stylexjs/stylex"
import type { Hotkey } from "@tanstack/react-hotkeys"
import type { ReactElement, ReactNode } from "react"

import { colors, font, radius, shadows, space } from "@/styles/tokens.stylex"

import { Shortcut } from "./shortcut"

export const TooltipProvider = Primitive.Provider

type Props = {
  text: ReactNode
  children: ReactElement
  side?: "top" | "bottom" | "right" | "left"
  /** The keys that do the same. */
  shortcut?: Hotkey
}

export function Tooltip({ text, children, side = "bottom", shortcut }: Props) {
  return (
    <Primitive.Root>
      <Primitive.Trigger render={children} />
      <Primitive.Portal>
        <Primitive.Positioner side={side} sideOffset={6} {...stylex.props(styles.positioner)}>
          <Primitive.Popup {...stylex.props(styles.popup)}>
            {text}
            {shortcut && <Shortcut keys={shortcut} />}
          </Primitive.Popup>
        </Primitive.Positioner>
      </Primitive.Portal>
    </Primitive.Root>
  )
}

const moving = ":is([data-starting-style], [data-ending-style])"

const styles = stylex.create({
  positioner: { zIndex: 70, pointerEvents: "none" },
  popup: {
    display: "inline-flex",
    alignItems: "center",
    gap: space[2],
    maxWidth: 300,
    minHeight: 28,
    paddingInline: space[2],
    paddingBlock: space[1],
    borderRadius: radius.md,
    backgroundColor: colors.popover,
    color: colors.foreground,
    boxShadow: shadows.menu,
    fontSize: font.xs,
    lineHeight: 1.4,
    overflowWrap: "anywhere",
    transformOrigin: "var(--transform-origin)",
    opacity: { default: 1, [moving]: 0 },
    transform: { default: "none", [moving]: "scale(0.96)" },
    transitionProperty: "opacity, transform",
    transitionDuration: "100ms",
  },
})
