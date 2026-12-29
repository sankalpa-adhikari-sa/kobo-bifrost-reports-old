import * as stylex from "@stylexjs/stylex"
import type { Hotkey } from "@tanstack/react-hotkeys"
import type { LucideIcon } from "lucide-react"
import type { ComponentProps } from "react"

import { colors } from "@/styles/tokens.stylex"

import { Button } from "./button"
import { AriaKeys } from "./shortcut"
import { Tooltip } from "./tooltip"

type Props = Omit<ComponentProps<typeof Button>, "children" | "aria-label" | "icon"> & {
  /** What it does: its name and its tooltip, since only an icon shows. */
  label: string
  icon: LucideIcon
  shortcut?: Hotkey
  /** Its menu is open, or what it switches is on. */
  active?: boolean
  side?: "top" | "bottom" | "right" | "left"
}

/** A round button with only an icon, muted until the pointer is on it. */
export function IconButton({ label, icon, shortcut, active, side, variant = "outline", size = "iconSm", style, ...props }: Props) {
  return (
    <AriaKeys keys={shortcut}>
      {(ariaKeys) => (
        <Tooltip text={label} shortcut={shortcut} side={side}>
          <Button variant={variant} size={size} icon={icon} aria-label={label} aria-keyshortcuts={ariaKeys} style={[styles.base, active && styles.active, style]} {...props} />
        </Tooltip>
      )}
    </AriaKeys>
  )
}

const styles = stylex.create({
  base: { color: { default: colors.mutedForeground, ":hover": colors.foreground, ':is([aria-expanded="true"], [data-popup-open])': colors.foreground } },
  active: { color: colors.foreground, backgroundColor: `color-mix(in oklch, ${colors.foreground} 7%, transparent)` },
})
