import { Toast } from "@base-ui/react/toast"
import * as stylex from "@stylexjs/stylex"
import { CircleAlert, CircleCheck, X } from "lucide-react"
import type { ReactNode } from "react"

import { problemOf } from "@/lib/api"
import { colors, font, shadows, space } from "@/styles/tokens.stylex"

import { Button } from "./button"

const manager = Toast.createToastManager()

type Action = { label: string; onClick: () => void }

const show = (type: "done" | "problem", title: ReactNode, description?: ReactNode, action?: Action, timeout?: number) => {
  const id = manager.add({
    type,
    title,
    description,
    priority: type === "problem" ? "high" : "low",
    timeout: timeout ?? (type === "problem" ? 9000 : 5000),
    actionProps: action && {
      children: action.label,
      onClick: () => {
        action.onClick()
        manager.close(id)
      },
    },
  })
}

/** Short news in the corner, from anywhere in the app. */
export const toast = {
  done: (title: ReactNode, options?: { description?: ReactNode; action?: Action; timeout?: number }) =>
    show("done", title, options?.description, options?.action, options?.timeout),
  problem: (error: unknown, title?: string) => {
    const { message } = problemOf(error)
    show("problem", title ?? message, title ? message : undefined)
  },
}

export function ToastProvider({ children }: { children: ReactNode }) {
  return (
    <Toast.Provider toastManager={manager}>
      {children}
      <Toast.Portal>
        <Toast.Viewport {...stylex.props(styles.viewport)}>
          <Toasts />
        </Toast.Viewport>
      </Toast.Portal>
    </Toast.Provider>
  )
}

function Toasts() {
  const { toasts } = Toast.useToastManager()
  return toasts.map((t) => (
    <Toast.Root key={t.id} toast={t} swipeDirection="right" {...stylex.props(styles.toast)}>
      {t.type === "problem" ? (
        <CircleAlert size={18} aria-hidden {...stylex.props(styles.icon, styles.problem)} />
      ) : (
        <CircleCheck size={18} aria-hidden {...stylex.props(styles.icon, styles.done)} />
      )}
      <Toast.Content {...stylex.props(styles.content)}>
        <Toast.Title {...stylex.props(styles.title)} />
        <Toast.Description {...stylex.props(styles.description)} />
        {t.actionProps && <Toast.Action render={<Button size="sm" style={styles.action} />} />}
      </Toast.Content>
      <Toast.Close render={<Button variant="ghost" size="iconSm" icon={X} aria-label="Close" />} />
    </Toast.Root>
  ))
}

const moving = ":is([data-starting-style], [data-ending-style])"

const styles = stylex.create({
  viewport: {
    position: "fixed",
    zIndex: 80,
    right: space[5],
    bottom: space[5],
    display: "flex",
    flexDirection: "column",
    gap: space[2],
    width: 360,
  },
  toast: {
    display: "flex",
    alignItems: "flex-start",
    gap: space[2.5],
    padding: space[3],
    borderRadius: 12,
    backgroundColor: colors.popover,
    boxShadow: shadows.menu,
    fontSize: font.ui,
    opacity: { default: 1, [moving]: 0 },
    transform: { default: "none", [moving]: "translateY(8px)" },
    transitionProperty: "opacity, transform",
    transitionDuration: "200ms",
  },
  icon: { flexShrink: 0, marginTop: 1 },
  done: { color: colors.primary },
  problem: { color: colors.destructive },
  content: { display: "flex", flexDirection: "column", gap: space[1], flexGrow: 1, minWidth: 0, overflowWrap: "anywhere" },
  title: { fontWeight: 500 },
  description: { color: colors.mutedForeground },
  action: { alignSelf: "flex-start", marginTop: space[1] },
})
