import { AlertDialog } from "@base-ui/react/alert-dialog"
import { Dialog as Primitive } from "@base-ui/react/dialog"
import * as stylex from "@stylexjs/stylex"
import { X } from "lucide-react"
import type { ReactNode } from "react"

import { colors, font, shadows, space } from "@/styles/tokens.stylex"

import { Button } from "./button"
import { popupWithHotkeys } from "./overlay-hotkeys"

type Props = {
  open: boolean
  onClose: () => void
  title: ReactNode
  description?: ReactNode
  children?: ReactNode
  /** The buttons, right-aligned. */
  footer?: ReactNode
  wide?: boolean
  /** Something is under way that closing would lose sight of. */
  busy?: boolean
}

export function Dialog({ open, onClose, title, description, children, footer, wide, busy }: Props) {
  return (
    <Primitive.Root open={open} onOpenChange={(next) => !next && !busy && onClose()}>
      <Primitive.Portal>
        <Primitive.Backdrop {...stylex.props(styles.backdrop)} />
        <Primitive.Popup render={popupWithHotkeys} {...stylex.props(styles.popup, wide && styles.wide)}>
          <div {...stylex.props(styles.header)}>
            <Primitive.Title {...stylex.props(styles.title)}>{title}</Primitive.Title>
            {description && <Primitive.Description {...stylex.props(styles.description)}>{description}</Primitive.Description>}
          </div>
          {children}
          {footer && <div {...stylex.props(styles.footer)}>{footer}</div>}
          {!busy && (
            <Primitive.Close render={<Button variant="ghost" size="iconSm" icon={X} aria-label="Close" style={styles.close} />} />
          )}
        </Primitive.Popup>
      </Primitive.Portal>
    </Primitive.Root>
  )
}

/** Asks before something that cannot be taken back. */
export function Confirm({
  open,
  onClose,
  title,
  description,
  action,
  onConfirm,
  pending,
}: {
  open: boolean
  onClose: () => void
  title: string
  description: ReactNode
  action: string
  onConfirm: () => void
  pending?: boolean
}) {
  return (
    <AlertDialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop {...stylex.props(styles.backdrop)} />
        <AlertDialog.Popup render={popupWithHotkeys} {...stylex.props(styles.popup)}>
          <div {...stylex.props(styles.header)}>
            <AlertDialog.Title {...stylex.props(styles.title)}>{title}</AlertDialog.Title>
            <AlertDialog.Description {...stylex.props(styles.description)}>{description}</AlertDialog.Description>
          </div>
          <div {...stylex.props(styles.footer)}>
            <AlertDialog.Close render={<Button>Cancel</Button>} />
            <Button variant="danger" onClick={onConfirm} pending={pending}>
              {action}
            </Button>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  )
}

const moving = ":is([data-starting-style], [data-ending-style])"

const styles = stylex.create({
  backdrop: {
    position: "fixed",
    inset: 0,
    zIndex: 50,
    backgroundColor: colors.backdrop,
    opacity: { default: 1, [moving]: 0 },
    transitionProperty: "opacity",
    transitionDuration: "150ms",
  },
  popup: {
    position: "fixed",
    zIndex: 50,
    top: "18vh",
    left: "50%",
    display: "flex",
    flexDirection: "column",
    gap: space[4],
    width: "calc(100% - 32px)",
    maxWidth: 440,
    maxHeight: "calc(82vh - 16px)",
    overflowY: "auto",
    padding: space[5],
    borderRadius: 16,
    backgroundColor: colors.popover,
    fontSize: font.sm,
    boxShadow: shadows.dialog,
    outline: "none",
    opacity: { default: 1, [moving]: 0 },
    transform: { default: "translateX(-50%)", [moving]: "translateX(-50%) scale(0.98)" },
    transitionProperty: "opacity, transform",
    transitionDuration: "150ms",
  },
  wide: { maxWidth: 640 },
  header: { display: "flex", flexDirection: "column", gap: space[1], paddingInlineEnd: space[6] },
  title: { fontSize: font.base, fontWeight: 600, lineHeight: 1.4, overflowWrap: "anywhere" },
  description: { fontSize: font.ui, lineHeight: 1.55, color: colors.mutedForeground },
  footer: { display: "flex", justifyContent: "flex-end", gap: space[2] },
  close: { position: "absolute", top: space[4], insetInlineEnd: space[4], color: { default: colors.mutedForeground, ":hover": colors.foreground } },
})
