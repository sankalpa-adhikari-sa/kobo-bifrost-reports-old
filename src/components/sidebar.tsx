import { Collapsible } from "@base-ui/react/collapsible"
import * as stylex from "@stylexjs/stylex"
import { useQuery } from "@tanstack/react-query"
import { Link, type LinkProps, useLocation } from "@tanstack/react-router"
import type { Update } from "@tauri-apps/plugin-updater"
import type { LucideIcon } from "lucide-react"
import { ArrowDownToLine, ClipboardList, FileSpreadsheet, FolderClock, PanelLeft, Settings } from "lucide-react"
import type { ReactNode } from "react"

import { closePeek, peekEnter, peekLeave, toggleSidebar, useSidebar } from "@/components/sidebar-state"
import { Button } from "@/components/ui/button"
import { ProgressBar, Tile } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { useUpdating } from "@/components/update-button"
import { queries } from "@/lib/api"
import type { Connection } from "@/lib/bindings/Connection"
import { updateQuery, useRemindLater } from "@/lib/updates"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { Logo } from "./logo"

export const pages = {
  reports: { to: "/", label: "Reports", icon: FileSpreadsheet, starts: ["/reports", "/new"] },
  forms: { to: "/forms", label: "Forms", icon: ClipboardList, starts: ["/forms"] },
  files: { to: "/files", label: "Created files", icon: FolderClock, starts: ["/files"] },
  settings: { to: "/settings", label: "Settings", icon: Settings, starts: ["/settings"] },
} as const

/** As many reports as are at hand without scrolling; the list has them all. */
const AT_HAND = 8

/** AgCom's sidebar: part of the window, or away and floating over the page while the pointer asks for it. */
export function Sidebar({ connection }: { connection: Connection }) {
  const { pinned, peek, floating, width, resizing } = useSidebar()
  const path = useLocation({ select: (l) => l.pathname })
  const reports = useQuery(queries.reports)
  const { data: update } = useQuery(updateQuery)
  const latest = [...(reports.data ?? [])].sort((a, b) => (b.lastFileAt ?? b.createdAt).localeCompare(a.lastFileAt ?? a.createdAt)).slice(0, AT_HAND)
  const open = latest.find((r) => path === `/reports/${r.id}` || path.startsWith(`/reports/${r.id}/`))
  const page = (p: (typeof pages)[keyof typeof pages]) => (
    <Item to={p.to} icon={p.icon} label={p.label} active={!(p === pages.reports && open) && (path === p.to || p.starts.some((s) => path.startsWith(s)))} />
  )
  return (
    <>
      <aside
        aria-label="Kobo Bifrost Reports"
        inert={!pinned && !peek}
        onPointerEnter={peekEnter}
        onPointerLeave={peekLeave}
        {...stylex.props(styles.sidebar, styles.width(width), floating && styles.floating, pinned && styles.pinned, !pinned && !peek && styles.away, resizing && styles.instant)}
      >
        <div {...stylex.props(styles.top)}>
          <Logo size={26} />
          <span {...stylex.props(styles.who)}>
            <span {...stylex.props(styles.app, styles.cut)}>Kobo Bifrost Reports</span>
            <span title={`Connected to ${connection.server.replace("https://", "")} as ${connection.username}`} {...stylex.props(styles.account, styles.cut)}>
              {connection.username}
            </span>
          </span>
          <SidebarButton />
        </div>
        <nav aria-label="Main" {...stylex.props(styles.nav)}>
          <div {...stylex.props(styles.items)}>
            {page(pages.reports)}
            {page(pages.forms)}
            {page(pages.files)}
          </div>
          {latest.length > 0 && (
            <Section title="Latest reports">
              {latest.map((r) => (
                <Item key={r.id} to="/reports/$id" params={{ id: r.id }} label={r.name} active={r === open} />
              ))}
            </Section>
          )}
        </nav>
        <div {...stylex.props(styles.bottom)}>
          {update && <UpdateCard update={update} />}
          {page(pages.settings)}
        </div>
      </aside>
      {/* Dims the page while the sidebar floats over it. */}
      <div aria-hidden {...stylex.props(styles.dim, peek && styles.dimOn)} />
    </>
  )
}

/** Puts the sidebar away or back; while it is away, resting on it shows it for a moment. */
export function SidebarButton() {
  const { pinned } = useSidebar()
  return (
    <span onPointerEnter={peekEnter} onPointerLeave={peekLeave}>
      <IconButton variant="ghost" icon={PanelLeft} label={pinned ? "Hide the sidebar" : "Keep the sidebar open"} shortcut="[" side={pinned ? "bottom" : "right"} onClick={toggleSidebar} />
    </span>
  )
}

function Item({ icon: Icon, label, active, ...link }: Pick<LinkProps, "to" | "params"> & { icon?: LucideIcon; label: string; active: boolean }) {
  return (
    <Link {...link} title={Icon ? undefined : label} onClick={closePeek} aria-current={active ? "page" : undefined} {...stylex.props(styles.item, !Icon && styles.plain, active && styles.itemActive)}>
      {Icon && <Icon size={16} aria-hidden {...stylex.props(styles.icon, active && styles.iconActive)} />}
      <span {...stylex.props(styles.cut)}>{label}</span>
    </Link>
  )
}

/** Folds away under its heading, and stays that way. */
function Section({ title, children }: { title: string; children: ReactNode }) {
  const key = `sidebar.${title}`
  return (
    <Collapsible.Root defaultOpen={localStorage.getItem(key) !== "closed"} onOpenChange={(open) => localStorage.setItem(key, open ? "open" : "closed")}>
      <Collapsible.Trigger {...stylex.props(styles.section, stylex.defaultMarker())}>
        {title}
        <svg viewBox="0 0 8 8" aria-hidden {...stylex.props(styles.caret)}>
          <path d="M1 2.5h6L4 6z" fill="currentColor" />
        </svg>
      </Collapsible.Trigger>
      <Collapsible.Panel {...stylex.props(styles.panel)}>
        <div {...stylex.props(styles.items)}>{children}</div>
      </Collapsible.Panel>
    </Collapsible.Root>
  )
}

/** Shows only when there is a new version, and not for a day after "Remind me later". */
function UpdateCard({ update }: { update: Update }) {
  const { installing, itself, start } = useUpdating(update)
  const { width } = useSidebar()
  const [later, remindLater] = useRemindLater(update.version)
  if (later && !installing) return null
  const loading = installing && (installing.value === null ? "Downloading…" : `Downloading ${installing.value}%`)
  return (
    <section aria-label="New version" {...stylex.props(styles.update)}>
      <div {...stylex.props(styles.updateTop)}>
        <Tile icon={ArrowDownToLine} tone="good" />
        <div {...stylex.props(styles.updateText)}>
          <p {...stylex.props(styles.updateTitle, styles.cut)}>New version</p>
          <p {...stylex.props(styles.updateAbout, styles.cut)}>{loading || update.version}</p>
        </div>
      </div>
      <div {...stylex.props(styles.updateEnd)}>
        {loading ? (
          <ProgressBar label={loading} value={installing.value} bare />
        ) : (
          <>
            <Button size="sm" variant="ghost" style={[styles.updateButton, styles.updateLater]} onClick={remindLater}>
              {width < ROOM_FOR_LATER ? "Later" : "Remind me later"}
            </Button>
            <Button size="sm" variant="primary" style={styles.updateButton} title={itself ? "Installs it and starts the app again" : "Opens the download page"} onClick={start}>
              {itself ? "Update" : "Download"}
            </Button>
          </>
        )}
      </div>
    </section>
  )
}

/** A narrower sidebar has no room for the whole "Remind me later". */
const ROOM_FOR_LATER = 224
/** Just under the page's bar, so that its button stays in reach. */
const FLOATS_AT = 53
const EASE = "cubic-bezier(0.2, 0, 0, 1)"
const moving = ":is([data-starting-style], [data-ending-style])"
const focus = { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` }

const styles = stylex.create({
  sidebar: {
    position: "absolute",
    zIndex: 30,
    top: 0,
    bottom: 0,
    left: 0,
    display: "flex",
    flexDirection: "column",
    backgroundColor: colors.sidebar,
    transform: "translateX(0)",
    transitionProperty: "transform, background-color, box-shadow, border-radius",
    transitionDuration: "300ms, 150ms, 150ms, 150ms",
    transitionTimingFunction: EASE,
  },
  width: (width: number) => ({ width }),
  floating: {
    top: FLOATS_AT,
    bottom: 8,
    backgroundColor: colors.background,
    borderTopRightRadius: 12,
    borderBottomRightRadius: 12,
    boxShadow: `0 0 0 1px ${colors.border}, 0 8px 30px rgb(0 0 0 / 0.12)`,
  },
  // Kept from floating: the card rises into its place while the page makes room.
  pinned: { transitionProperty: "transform, top, bottom, background-color, box-shadow, border-radius", transitionDuration: "300ms, 300ms, 300ms, 150ms, 150ms, 150ms" },
  away: { transform: "translateX(calc(-100% - 16px))" },
  instant: { transitionDuration: "0s" },
  dim: { position: "absolute", zIndex: 20, inset: 0, backgroundColor: "rgb(0 0 0 / 0.2)", opacity: 0, pointerEvents: "none", transitionProperty: "opacity", transitionDuration: "150ms" },
  dimOn: { opacity: 1 },
  top: { display: "flex", flexShrink: 0, alignItems: "center", gap: space[2], height: 56, paddingInlineStart: space[4], paddingInlineEnd: space[2] },
  who: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, lineHeight: 1.35 },
  app: { fontSize: font.ui, fontWeight: 600 },
  account: { fontSize: font.xs, color: colors.mutedForeground },
  cut: { minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  nav: { display: "flex", flexDirection: "column", flexGrow: 1, gap: space[4], minHeight: 0, overflowY: "auto", paddingInline: space[3], paddingTop: space[1], paddingBottom: space[4] },
  items: { display: "flex", flexDirection: "column", gap: 1 },
  item: {
    display: "flex",
    flexShrink: 0,
    alignItems: "center",
    gap: space[2.5],
    height: 32,
    paddingInline: space[2.5],
    borderRadius: radius.md,
    fontSize: font.ui,
    outline: "none",
    color: colors.foreground,
    backgroundColor: { default: "transparent", ":hover": colors.sidebarAccent },
    boxShadow: focus,
  },
  plain: { height: 30, color: { default: colors.mutedForeground, ":hover": colors.foreground } },
  itemActive: { fontWeight: 500, color: colors.sidebarAccentForeground, backgroundColor: colors.sidebarAccent },
  icon: { flexShrink: 0, color: colors.mutedForeground },
  iconActive: { color: colors.sidebarAccentForeground },
  section: {
    display: "flex",
    alignItems: "center",
    gap: space[1.5],
    width: "100%",
    height: 28,
    marginBottom: 1,
    paddingInline: space[2.5],
    borderRadius: radius.md,
    fontSize: font.xs,
    fontWeight: 500,
    cursor: "pointer",
    outline: "none",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    backgroundColor: { default: "transparent", ":hover": colors.sidebarAccent },
    boxShadow: focus,
  },
  caret: { width: 8, height: 8, flexShrink: 0, transitionProperty: "transform", transitionDuration: "150ms", transform: { default: "rotate(-90deg)", [stylex.when.ancestor(":is([data-panel-open])")]: "none" } },
  panel: { height: { default: "var(--collapsible-panel-height)", [moving]: 0 }, overflow: "hidden", transitionProperty: "height", transitionDuration: "150ms", transitionTimingFunction: "ease-out" },
  bottom: { display: "flex", flexDirection: "column", flexShrink: 0, gap: space[2], paddingInline: space[3], paddingBottom: space[3] },
  update: { display: "flex", flexDirection: "column", gap: space[2], padding: space[2.5], borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.card },
  updateTop: { display: "flex", alignItems: "center", gap: space[2.5] },
  updateText: { flexGrow: 1, minWidth: 0, lineHeight: 1.35 },
  updateTitle: { fontSize: font.ui, fontWeight: 500 },
  updateAbout: { fontSize: font.xxs, color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
  // As tall with the bar as with the buttons, so that nothing jumps.
  updateEnd: { display: "flex", alignItems: "center", justifyContent: "space-between", height: 24 },
  updateButton: { height: 24, fontSize: font.xxs },
  // Its text starts under the tile.
  updateLater: { marginInlineStart: -6, paddingInline: space[2], color: { default: colors.mutedForeground, ":hover": colors.foreground } },
})
