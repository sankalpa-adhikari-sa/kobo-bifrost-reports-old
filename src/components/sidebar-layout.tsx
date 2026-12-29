import * as stylex from "@stylexjs/stylex"
import { type ReactNode, useEffect, useRef, useState } from "react"
import { Group, type Layout, type LayoutChangedMeta, Panel, type PanelSize, Separator, usePanelRef } from "react-resizable-panels"

import { MAX_WIDTH, MIN_WIDTH, setPinned, setResizing, setWidth, useSidebar } from "@/components/sidebar-state"
import { colors } from "@/styles/tokens.stylex"

const SLIDE = "flex-grow 300ms cubic-bezier(0.2, 0, 0, 1)"
const HIT = { fine: 7, coarse: 20 }

/**
 * AgCom's frame for the page. The first panel only holds the room of the sidebar, which lies over it
 * (sidebar.tsx) so that it can also float over the page. Its edge can be dragged to make it wider,
 * dragged far to the left to put it away, or clicked to put it away.
 */
export function SidebarLayout({ children }: { children: ReactNode }) {
  const { pinned, width, resizing } = useSidebar()
  const panel = usePanelRef()
  const side = useRef<HTMLDivElement>(null)
  const main = useRef<HTMLDivElement>(null)
  const separator = useRef<HTMLDivElement>(null)
  const press = useRef<{ dragged: boolean; width: number } | null>(null)
  const widthNow = useRef(width)
  widthNow.current = width
  // Read once: the library lays everything out again whenever this changes, against the drag.
  const [start] = useState(() => (pinned ? width : 0))

  // Changed with the button or the `[` key: move the panel along.
  useEffect(() => {
    const p = panel.current
    if (!p) return
    if (pinned && p.isCollapsed()) p.resize(width)
    if (!pinned && !p.isCollapsed()) p.collapse()
    // `width` is only read, to go back to it.
  }, [pinned, panel])

  // The library sizes the panels' outer elements, so that is where they slide.
  useEffect(() => {
    for (const element of [side.current, main.current]) if (element) element.style.transition = resizing ? "none" : SLIDE
  }, [resizing])

  // A press on the edge that moves nothing is a click. Whether it is on the edge is for the library
  // to say: it has then focused the edge and prevented the event, before this hears of it.
  useEffect(() => {
    const down = (e: PointerEvent) => {
      if (!separator.current || !e.defaultPrevented || document.activeElement !== separator.current) return
      press.current = { dragged: false, width: widthNow.current }
      setResizing(true)
    }
    const up = (e: PointerEvent) => {
      const pressed = press.current
      if (!pressed) return
      // After the library has set its last size.
      requestAnimationFrame(() => {
        press.current = null
        setResizing(false)
        if (!pressed.dragged && e.type === "pointerup") setPinned(false)
      })
    }
    addEventListener("pointerdown", down)
    addEventListener("pointerup", up, true)
    addEventListener("pointercancel", up, true)
    return () => {
      removeEventListener("pointerdown", down)
      removeEventListener("pointerup", up, true)
      removeEventListener("pointercancel", up, true)
    }
  }, [])

  const follow = (pixels: number) => {
    // Dragged away, it comes back as wide as it was before.
    if (pixels > 0) setWidth(pixels)
    else if (press.current) setWidth(press.current.width)
    setPinned(pixels > 0)
  }
  const onResize = (size: PanelSize) => {
    if (!press.current) return
    press.current.dragged = true
    follow(size.inPixels)
  }
  // With the arrow keys, while the edge has the focus.
  const onLayoutChanged = (layout: Layout, meta: LayoutChangedMeta) => {
    if (!meta.isUserInteraction || press.current) return
    follow(((layout.sidebar ?? 0) / 100) * (side.current?.parentElement?.clientWidth ?? 0))
  }

  return (
    <Group orientation="horizontal" resizeTargetMinimumSize={HIT} onLayoutChanged={onLayoutChanged} {...stylex.props(styles.group)}>
      <Panel id="sidebar" panelRef={panel} elementRef={side} collapsible collapsedSize={0} minSize={MIN_WIDTH} maxSize={MAX_WIDTH} defaultSize={start} groupResizeBehavior="preserve-pixel-size" onResize={onResize} />
      <Separator elementRef={separator} disableDoubleClick aria-label="Width of the sidebar" {...stylex.props(styles.separator)} />
      <Panel id="main" elementRef={main}>
        {children}
      </Panel>
    </Group>
  )
}

const styles = stylex.create({
  group: { flexGrow: 1, minWidth: 0, height: "100%" },
  separator: { width: 0, zIndex: 25, outline: "none", boxShadow: { default: null, ":focus-visible": `0 0 0 1px ${colors.ring}` } },
})
