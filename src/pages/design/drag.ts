// What can be dragged onto the sheet, and how it looks on the way.
import { draggable } from "@atlaskit/pragmatic-drag-and-drop/element/adapter"
import { pointerOutsideOfPreview } from "@atlaskit/pragmatic-drag-and-drop/utils/pointer-outside-of-preview"
import { setCustomNativeDragPreview } from "@atlaskit/pragmatic-drag-and-drop/utils/set-custom-native-drag-preview"
import { useEffect, useEffectEvent, useRef, useState } from "react"

import type { Part } from "@/lib/bindings/Part"

export type Dragged = { type: "part"; part: Part } | { type: "cell"; cell: string }

export const isDragged = (data: Record<string | symbol, unknown>): data is Dragged => data.type === "part" || data.type === "cell"

/** Makes an element draggable, shown as a small tag with its name under the pointer. */
export function useDrag<E extends HTMLElement>(label: string, dragged: Dragged) {
  const ref = useRef<E>(null)
  const [dragging, setDragging] = useState(false)
  const data = useEffectEvent(() => dragged)
  const name = useEffectEvent(() => label)
  useEffect(() => {
    if (!ref.current) return
    return draggable({
      element: ref.current,
      getInitialData: () => data(),
      onGenerateDragPreview: ({ nativeSetDragImage }) =>
        setCustomNativeDragPreview({
          nativeSetDragImage,
          getOffset: pointerOutsideOfPreview({ x: "12px", y: "8px" }),
          render: ({ container }) => {
            const tag = document.createElement("div")
            tag.textContent = name()
            tag.style.cssText =
              "max-width:260px;padding:5px 12px;border-radius:9999px;background:#1f7a45;color:#fff;font:500 13px 'Noto Sans Variable','Noto Sans Devanagari Variable',sans-serif;white-space:nowrap;overflow:hidden;text-overflow:ellipsis"
            container.appendChild(tag)
          },
        }),
      onDragStart: () => setDragging(true),
      onDrop: () => setDragging(false),
    })
  }, [])
  return { ref, dragging }
}
