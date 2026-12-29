import { HotkeysProvider } from "@tanstack/react-hotkeys"
import { type ComponentProps, type ReactNode, useId } from "react"

function Scope({ open, children }: { open: boolean; children: ReactNode }) {
  return (
    <HotkeysProvider scope={useId()} exclusive enabled={open}>
      {children}
    </HotkeysProvider>
  )
}

/**
 * The `render` of a Base UI popup: while it is open, only the shortcuts inside it work, and the
 * page under it is out of reach for the keyboard as it is for the pointer.
 */
export function popupWithHotkeys({ children, ...props }: ComponentProps<"div">, { open }: { open: boolean }) {
  return (
    <div {...props}>
      <Scope open={open}>{children}</Scope>
    </div>
  )
}
