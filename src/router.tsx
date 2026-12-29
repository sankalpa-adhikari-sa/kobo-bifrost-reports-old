import { createHashHistory, createRootRoute, createRoute, createRouter } from "@tanstack/react-router"

import { AppShell, RouteProblem } from "@/components/app-shell"
import { CheckPage } from "@/pages/check"
import { Designer } from "@/pages/design/designer"
import { FilesPage } from "@/pages/files"
import { FormPage } from "@/pages/form"
import { FormsPage } from "@/pages/forms"
import { NewReportPage } from "@/pages/new-report"
import { PeoplePage } from "@/pages/people"
import { PersonPage } from "@/pages/person"
import { ReportPage } from "@/pages/report"
import { ReportsPage } from "@/pages/reports"
import { SettingsPage } from "@/pages/settings"
import { WritePage } from "@/pages/write"

const root = createRootRoute({ component: AppShell, errorComponent: RouteProblem })
const at = <P extends string>(path: P) => ({ getParentRoute: () => root, path })
const withId = { params: { parse: (p: { id: string }) => ({ id: Number(p.id) }), stringify: (p: { id: number }) => ({ id: String(p.id) }) } }

const routes = root.addChildren([
  createRoute({ ...at("/"), component: ReportsPage }),
  createRoute({ ...at("/new"), component: NewReportPage, validateSearch: (s): { form?: string } => (typeof s.form === "string" ? { form: s.form } : {}) }),
  createRoute({ ...at("/reports/$id"), ...withId, component: ReportPage }),
  createRoute({ ...at("/reports/$id/check"), ...withId, component: CheckPage }),
  createRoute({
    ...at("/reports/$id/design"),
    ...withId,
    component: Designer,
    validateSearch: (s): { view?: "result"; tab?: "submissions" } => ({ ...(s.view === "result" && { view: "result" }), ...(s.tab === "submissions" && { tab: "submissions" }) }),
  }),
  createRoute({ ...at("/reports/$id/write"), ...withId, component: WritePage }),
  createRoute({ ...at("/people"), component: PeoplePage, validateSearch: (s): { form?: string } => (typeof s.form === "string" ? { form: s.form } : {}) }),
  createRoute({
    ...at("/people/$uid/$id"),
    params: { parse: (p: { uid: string; id: string }) => ({ uid: p.uid, id: Number(p.id) }), stringify: (p: { uid: string; id: number }) => ({ uid: p.uid, id: String(p.id) }) },
    component: PersonPage,
  }),
  createRoute({ ...at("/forms"), component: FormsPage }),
  createRoute({ ...at("/forms/$uid"), component: FormPage }),
  createRoute({ ...at("/files"), component: FilesPage }),
  createRoute({ ...at("/settings"), component: SettingsPage }),
])

export const router = createRouter({ routeTree: routes, history: createHashHistory(), defaultErrorComponent: RouteProblem, defaultRemountDeps: ({ params }) => params })

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router
  }
}
