import * as stylex from "@stylexjs/stylex"
import { useHotkey } from "@tanstack/react-hotkeys"
import { useQuery } from "@tanstack/react-query"
import { type ErrorComponentProps, Outlet, useLocation } from "@tanstack/react-router"
import { useLayoutEffect } from "react"

import { AppHeader } from "@/components/app-header"
import { Sidebar } from "@/components/sidebar"
import { SidebarLayout } from "@/components/sidebar-layout"
import { setPlace, toggleSidebar, useSidebar } from "@/components/sidebar-state"
import { Button } from "@/components/ui/button"
import { ProblemNotice } from "@/components/ui/feedback"
import { Page } from "@/components/ui/page"
import { queries } from "@/lib/api"
import type { Connection } from "@/lib/bindings/Connection"
import { ConnectPage } from "@/pages/connect"
import { colors, radius } from "@/styles/tokens.stylex"

export function AppShell() {
  const status = useQuery(queries.status)
  if (status.isPending) return null
  if (status.error) {
    return (
      <Page narrow title="The app could not start">
        <ProblemNotice error={status.error} />
      </Page>
    )
  }
  if (!status.data.connection) return <ConnectPage />
  return <Shell connection={status.data.connection} />
}

function Shell({ connection }: { connection: Connection }) {
  const place = useLocation({ select: (l) => (l.pathname.endsWith("/design") ? "design" : "pages") })
  useLayoutEffect(() => setPlace(place), [place])
  useHotkey("[", toggleSidebar, { requireReset: true })
  const { pinned } = useSidebar()
  return (
    <div {...stylex.props(styles.shell)}>
      <Sidebar connection={connection} />
      <SidebarLayout>
        <div {...stylex.props(styles.frame, pinned && styles.besideSidebar)}>
          <div {...stylex.props(styles.panel)}>
            <AppHeader>
              <main {...stylex.props(styles.main)}>
                <Outlet />
              </main>
            </AppHeader>
          </div>
        </div>
      </SidebarLayout>
    </div>
  )
}

export function RouteProblem({ error, reset }: ErrorComponentProps) {
  return (
    <Page narrow title="Something went wrong">
      <ProblemNotice error={error} action={<Button onClick={reset}>Try again</Button>} />
    </Page>
  )
}

const styles = stylex.create({
  shell: { position: "relative", display: "flex", height: "100dvh", overflow: "hidden", backgroundColor: colors.sidebar },
  frame: { height: "100%", padding: 8, transitionProperty: "padding-left", transitionDuration: "300ms", transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)" },
  besideSidebar: { paddingLeft: 0 },
  panel: { display: "flex", flexDirection: "column", height: "100%", overflow: "hidden", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.background },
  main: { flexGrow: 1, minHeight: 0 },
})
