import * as stylex from "@stylexjs/stylex"
import { useQuery } from "@tanstack/react-query"
import { Link, type LinkProps, useLocation, useParams } from "@tanstack/react-router"
import type { LucideIcon } from "lucide-react"
import { ChevronRight, Monitor, Moon, Sun } from "lucide-react"
import { createContext, Fragment, type ReactNode, useContext, useState } from "react"
import { createPortal } from "react-dom"

import { pages, SidebarButton } from "@/components/sidebar"
import { useSidebar } from "@/components/sidebar-state"
import { IconButton } from "@/components/ui/icon-button"
import { Menu } from "@/components/ui/menu"
import { queries } from "@/lib/api"
import { setTheme, useDark, useTheme } from "@/lib/theme"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

type Crumb = Pick<LinkProps, "to" | "params" | "search"> & { label: string; icon?: LucideIcon; /** Given by people, so it can be long. */ name?: boolean }

const ToolsContext = createContext<HTMLElement | null>(null)

/** The bar over every page: where you are, and room for the page's own tools. */
export function AppHeader({ children }: { children: ReactNode }) {
  const { pinned } = useSidebar()
  const [tools, setTools] = useState<HTMLElement | null>(null)
  return (
    <>
      <header {...stylex.props(styles.header)}>
        {!pinned && <SidebarButton />}
        <Crumbs />
        <div ref={setTools} {...stylex.props(styles.tools)} />
        <ThemeMenu />
      </header>
      <ToolsContext value={tools}>{children}</ToolsContext>
    </>
  )
}

/** Puts a page's tools into the bar at the top. */
export function HeaderTools({ children }: { children: ReactNode }) {
  const place = useContext(ToolsContext)
  return place && createPortal(children, place)
}

function useCrumbs(): Crumb[] {
  const path = useLocation({ select: (l) => l.pathname })
  const { id, uid } = useParams({ strict: false })
  const reports = useQuery(queries.reports)
  const forms = useQuery(queries.forms)
  const ofPerson = path.startsWith("/people/")
  const person = useQuery({ ...queries.people(uid ?? ""), enabled: ofPerson && uid !== undefined }).data?.people.find((p) => p.id === id)
  const page = Object.values(pages).find((p) => path === p.to || p.starts.some((s) => path.startsWith(s))) ?? pages.reports
  const crumbs: Crumb[] = [{ to: page.to, label: page.label, icon: page.icon }]
  if (ofPerson) return [{ ...crumbs[0], label: page.label, search: { form: uid } }, { name: true, label: person?.who ?? "…" }]
  if (path === "/new") crumbs.push({ label: "New report" })
  if (id !== undefined) crumbs.push({ to: "/reports/$id", params: { id }, name: true, label: reports.data?.find((r) => r.id === id)?.name ?? "…" })
  if (path.endsWith("/design")) crumbs.push({ label: "Set up" })
  if (path.endsWith("/check")) crumbs.push({ label: "Check the answers" })
  if (uid !== undefined) crumbs.push({ name: true, label: forms.data?.find((f) => f.uid === uid)?.name ?? "…" })
  return crumbs
}

function Crumbs() {
  const crumbs = useCrumbs()
  return (
    <nav aria-label="Where you are" {...stylex.props(styles.crumbs)}>
      <ol {...stylex.props(styles.list)}>
        {crumbs.map(({ label, icon: Icon, name, ...link }, i) => {
          const last = i === crumbs.length - 1
          const content = (
            <>
              {Icon && <Icon size={15} aria-hidden {...stylex.props(styles.icon)} />}
              <span {...stylex.props(styles.cut)}>{label}</span>
            </>
          )
          return (
            <Fragment key={link.to ?? label}>
              <li {...stylex.props(styles.step, !name && styles.whole)}>
                {last ? (
                  <span aria-current="page" {...stylex.props(styles.crumb, styles.here)}>
                    {content}
                  </span>
                ) : (
                  <Link {...link} {...stylex.props(styles.crumb, styles.link)}>
                    {content}
                  </Link>
                )}
              </li>
              {!last && (
                <li aria-hidden {...stylex.props(styles.arrow)}>
                  <ChevronRight size={13} />
                </li>
              )}
            </Fragment>
          )
        })}
      </ol>
    </nav>
  )
}

export const themes = [
  { value: "system", label: "Same as computer", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
] as const

function ThemeMenu() {
  const theme = useTheme()
  const dark = useDark()
  return (
    <Menu
      trigger={<IconButton variant="ghost" icon={dark ? Moon : Sun} label="Colours" />}
      items={themes.map((t) => ({ label: t.label, icon: t.icon, on: t.value === theme, onClick: () => setTheme(t.value) }))}
    />
  )
}

const styles = stylex.create({
  header: {
    display: "flex",
    flexShrink: 0,
    alignItems: "center",
    gap: space[2],
    height: 45,
    paddingInlineStart: space[3],
    paddingInlineEnd: space[2],
    borderBottomWidth: 1,
    borderBottomStyle: "solid",
    borderBottomColor: colors.border,
  },
  tools: { display: "flex", flexGrow: 1, alignItems: "center", justifyContent: "flex-end", gap: space[1.5] },
  crumbs: { minWidth: 0 },
  list: { display: "flex", alignItems: "center", gap: 2, minWidth: 0 },
  step: { display: "flex", minWidth: 0 },
  whole: { flexShrink: 0 },
  crumb: { display: "inline-flex", alignItems: "center", gap: space[1.5], minWidth: 0, maxWidth: 320, height: 28, paddingInline: 7, borderRadius: radius.md, fontSize: font.ui, fontWeight: 500 },
  here: { color: colors.foreground },
  link: {
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    backgroundColor: { default: "transparent", ":hover": `color-mix(in oklch, ${colors.foreground} 5%, transparent)` },
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px ${colors.ring}` },
  },
  icon: { flexShrink: 0, color: colors.mutedForeground },
  cut: { minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  arrow: { display: "flex", flexShrink: 0, color: colors.mutedForeground, opacity: 0.6 },
})
