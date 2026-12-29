import * as stylex from "@stylexjs/stylex"
import { type Hotkey, useHotkey } from "@tanstack/react-hotkeys"
import { PanelLeftClose, PanelLeftOpen, PanelRightClose, PanelRightOpen } from "lucide-react"
import { type ReactNode, useRef, useState } from "react"

import { IconButton } from "@/components/ui/icon-button"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

const STRIP = 40

type Props = {
  side: "left" | "right"
  /** Its name, also in the button's words: "Hide the questions". */
  label: string
  shortcut: Hotkey
  width: number
  /** What the narrow strip offers: `StripButton`s. Any of them, or a click beside them, opens it. */
  strip: ReactNode
  children: ReactNode
}

/** A panel beside the sheet. It folds into a narrow strip to give the sheet its room, and stays that way. */
export function SidePanel({ side, label, shortcut, width, strip, children }: Props) {
  const key = `design.${label.toLowerCase()}`
  const [open, setOpen] = useState(() => localStorage.getItem(key) !== "closed")
  const button = useRef<HTMLButtonElement>(null)
  const folded = useRef<HTMLDivElement>(null)
  const show = (next: boolean) => {
    // What has the focus is about to go away.
    if (next && folded.current?.contains(document.activeElement)) button.current?.focus()
    localStorage.setItem(key, next ? "open" : "closed")
    setOpen(next)
  }
  useHotkey(shortcut, () => show(!open), { requireReset: true })
  const icon = side === "left" ? (open ? PanelLeftClose : PanelLeftOpen) : open ? PanelRightClose : PanelRightOpen
  return (
    <aside aria-label={label} {...stylex.props(styles.panel, styles[side])} style={{ width: open ? width : STRIP }}>
      {/* Stays while folded, with what was typed, folded and scrolled in it. */}
      <div inert={!open} {...stylex.props(styles.content, sides[side], !open && styles.gone)} style={{ width: width - 1 }}>
        {children}
      </div>
      <div ref={folded} inert={open} onClick={() => show(true)} {...stylex.props(styles.strip, sides[side], open && styles.gone)}>
        {strip}
      </div>
      <IconButton
        ref={button}
        variant="ghost"
        icon={icon}
        label={`${open ? "Hide" : "Show"} the ${label.toLowerCase()}`}
        shortcut={shortcut}
        side={open ? "bottom" : side === "left" ? "right" : "left"}
        onClick={() => show(!open)}
        style={[styles.button, buttons[side]]}
      />
    </aside>
  )
}

/** Words on the strip, turned to read along it. */
export function StripButton({ side, children, onClick }: { side: "left" | "right"; children: ReactNode; onClick?: () => void }) {
  return (
    <button type="button" onClick={onClick} {...stylex.props(styles.word, side === "left" && styles.upwards)}>
      {children}
    </button>
  )
}

const styles = stylex.create({
  panel: { position: "relative", flexShrink: 0, overflow: "hidden", borderColor: colors.border, transitionProperty: "width", transitionDuration: "200ms", transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)" },
  left: { borderInlineEndWidth: 1, borderInlineEndStyle: "solid" },
  right: { borderInlineStartWidth: 1, borderInlineStartStyle: "solid" },
  content: { position: "absolute", insetBlock: 0, display: "flex", flexDirection: "column", transitionProperty: "opacity, visibility", transitionDuration: "200ms" },
  strip: {
    position: "absolute",
    insetBlock: 0,
    display: "flex",
    flexDirection: "column",
    alignItems: "center",
    gap: space[1],
    width: STRIP - 1,
    paddingTop: 46,
    cursor: "pointer",
    backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.foreground} 3%, transparent)` },
    transitionProperty: "opacity, visibility, background-color",
    transitionDuration: "200ms",
  },
  gone: { opacity: 0, visibility: "hidden" },
  button: { position: "absolute", top: 10 },
  word: {
    paddingInline: 5,
    paddingBlock: space[2.5],
    borderRadius: radius.md,
    fontSize: font.ui,
    fontWeight: 500,
    lineHeight: "18px",
    writingMode: "vertical-rl",
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  upwards: { rotate: "180deg" },
})

/** Both are held at the edge that moves, so they slide with it. */
const sides = stylex.create({ left: { insetInlineEnd: 0 }, right: { insetInlineStart: 0 } })
const buttons = stylex.create({ left: { insetInlineEnd: 5 }, right: { insetInlineStart: 5 } })
