import * as stylex from "@stylexjs/stylex"
import { type Hotkey, useFormatForAria, useFormatForDisplay } from "@tanstack/react-hotkeys"
import type { ReactNode } from "react"

import { colors, font, radius, space } from "@/styles/tokens.stylex"

/** The keys that do the same as a button, in small boxes: Ctrl Z, or ⌘ Z on a Mac. */
export function Shortcut({ keys }: { keys: Hotkey }) {
  const parts = useFormatForDisplay()(keys, { parts: true }) as string[]
  return (
    <span {...stylex.props(styles.keys)}>
      {parts.map((key) => (
        <kbd key={key} {...stylex.props(styles.key)}>
          {key}
        </kbd>
      ))}
    </span>
  )
}

/** Hands its child the value for `aria-keyshortcuts`. */
export function AriaKeys({ keys, children }: { keys: Hotkey | undefined; children: (ariaKeys: string | undefined) => ReactNode }) {
  return keys ? <Named keys={keys}>{children}</Named> : children(undefined)
}

function Named({ keys, children }: { keys: Hotkey; children: (ariaKeys: string | undefined) => ReactNode }) {
  return children(useFormatForAria()(keys))
}

const styles = stylex.create({
  keys: { display: "inline-flex", alignItems: "center", gap: space[1], flexShrink: 0 },
  key: {
    display: "inline-grid",
    placeItems: "center",
    minWidth: 18,
    height: 18,
    paddingInline: space[1],
    borderRadius: radius.sm,
    fontFamily: "inherit",
    fontSize: font.xxs,
    fontWeight: 500,
    color: colors.mutedForeground,
    backgroundColor: `color-mix(in oklch, ${colors.foreground} 7%, transparent)`,
  },
})
