import { Progress as ProgressPrimitive } from "@base-ui/react/progress"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { CircleAlert, Info, TriangleAlert } from "lucide-react"
import type { ReactNode } from "react"

import { problemOf } from "@/lib/api"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

export type Tone = "good" | "warn" | "problem" | "idle"

const mix = (color: string, percent: number) => `color-mix(in oklch, ${color} ${percent}%, transparent)`

/** The square behind an icon, in the colour of how things stand. */
export function Tile({ icon: Icon, tone = "idle", large }: { icon: LucideIcon; tone?: Tone; large?: boolean }) {
  return (
    <span aria-hidden {...stylex.props(styles.tile, large && styles.tileLarge, tiles[tone])}>
      <Icon size={16} />
    </span>
  )
}

/** A message that stays on the page. */
export function Notice({ tone = "info", children, action }: { tone?: "info" | "warn" | "problem"; children: ReactNode; action?: ReactNode }) {
  const Icon = tone === "info" ? Info : tone === "warn" ? TriangleAlert : CircleAlert
  return (
    <div role={tone === "problem" ? "alert" : undefined} {...stylex.props(styles.notice, tones[tone])}>
      <Icon size={16} aria-hidden {...stylex.props(styles.noticeIcon)} />
      <div {...stylex.props(styles.noticeText)}>{children}</div>
      {action}
    </div>
  )
}

export function ProblemNotice({ error, action }: { error: unknown; action?: ReactNode }) {
  return (
    <Notice tone="problem" action={action}>
      {problemOf(error).message}
    </Notice>
  )
}

/** What to show where there is nothing yet: what this place is for, and how to start. */
export function Empty({ icon: Icon, title, children, action, small }: { icon: LucideIcon; title: string; children?: ReactNode; action?: ReactNode; small?: boolean }) {
  return (
    <div {...stylex.props(styles.empty, small && styles.emptySmall)}>
      <div {...stylex.props(styles.emptyIcon, small && styles.emptyIconSmall)}>
        <Icon size={small ? 18 : 22} aria-hidden />
      </div>
      <h2 {...stylex.props(styles.emptyTitle, small && styles.emptyTitleSmall)}>{title}</h2>
      {children && <div {...stylex.props(styles.emptyText)}>{children}</div>}
      {action}
    </div>
  )
}

/** `bare` leaves out the text, where it is already said beside the bar. */
export function ProgressBar({ label, value, bare }: { label: string; value: number | null; bare?: boolean }) {
  return (
    <ProgressPrimitive.Root value={value} aria-label={bare ? label : undefined} {...stylex.props(styles.progress, bare && styles.progressBare)}>
      {!bare && <ProgressPrimitive.Label {...stylex.props(styles.progressLabel)}>{label}</ProgressPrimitive.Label>}
      <ProgressPrimitive.Track {...stylex.props(styles.track)}>
        <ProgressPrimitive.Indicator key={value === null ? "moving" : "known"} {...stylex.props(styles.bar, value === null && styles.barMoving)} />
      </ProgressPrimitive.Track>
    </ProgressPrimitive.Root>
  )
}

export function Pill({ tone = "idle", icon: Icon, children }: { tone?: Tone; icon?: LucideIcon; children: ReactNode }) {
  return (
    <span {...stylex.props(styles.pill, pills[tone])}>
      {Icon && <Icon size={13} aria-hidden />}
      {children}
    </span>
  )
}

/** Holds the place of rows while they load. */
export function Skeleton({ rows = 4, height = 60 }: { rows?: number; height?: number }) {
  return (
    <div aria-hidden {...stylex.props(styles.skeletons)}>
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} {...stylex.props(styles.skeleton(height))} />
      ))}
    </div>
  )
}

const slide = stylex.keyframes({ from: { transform: "translateX(-100%)" }, to: { transform: "translateX(300%)" } })
const fade = stylex.keyframes({ "50%": { opacity: 0.5 } })

const styles = stylex.create({
  notice: {
    display: "flex",
    alignItems: "center",
    gap: space[2.5],
    paddingBlock: space[2.5],
    paddingInline: space[3],
    borderWidth: 1,
    borderStyle: "solid",
    borderRadius: radius.lg,
    fontSize: font.ui,
    lineHeight: 1.5,
  },
  noticeIcon: { flexShrink: 0 },
  noticeText: { flexGrow: 1, minWidth: 0, color: colors.foreground, overflowWrap: "anywhere" },
  empty: {
    display: "flex",
    flexDirection: "column",
    alignItems: "center",
    gap: space[3],
    paddingBlock: 56,
    paddingInline: space[6],
    textAlign: "center",
  },
  emptyIcon: {
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    width: 48,
    height: 48,
    borderRadius: 14,
    backgroundColor: `color-mix(in oklch, ${colors.primary} 12%, transparent)`,
    color: colors.primary,
  },
  emptySmall: { gap: space[2.5], paddingBlock: 40 },
  emptyIconSmall: { width: 40, height: 40, borderRadius: radius.full, backgroundColor: colors.muted, color: colors.mutedForeground },
  emptyTitleSmall: { fontSize: font.sm, fontWeight: 500, overflowWrap: "anywhere" },
  emptyTitle: { fontSize: font.base, fontWeight: 600 },
  emptyText: { maxWidth: 420, fontSize: font.sm, lineHeight: 1.6, color: colors.mutedForeground },
  progress: { display: "flex", flexDirection: "column", gap: space[2] },
  progressBare: { flexGrow: 1 },
  progressLabel: { fontSize: font.ui, color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
  track: { height: 6, overflow: "hidden", borderRadius: radius.full, backgroundColor: colors.muted },
  bar: { height: "100%", borderRadius: radius.full, backgroundColor: colors.primary, transitionProperty: "width", transitionDuration: "100ms", transitionTimingFunction: "linear" },
  barMoving: {
    width: "34%",
    animationName: slide,
    animationDuration: "1.2s",
    animationTimingFunction: "ease-in-out",
    animationIterationCount: "infinite",
  },
  pill: {
    display: "inline-flex",
    flexShrink: 0,
    alignItems: "center",
    gap: space[1],
    height: 22,
    paddingInline: space[2],
    borderWidth: 1,
    borderStyle: "solid",
    borderRadius: radius.full,
    fontSize: font.xs,
    fontWeight: 500,
    whiteSpace: "nowrap",
  },
  tile: { display: "flex", flexShrink: 0, alignItems: "center", justifyContent: "center", width: 32, height: 32, borderRadius: radius.md },
  tileLarge: { width: 36, height: 36, borderRadius: radius.lg },
  skeletons: { display: "flex", flexDirection: "column", gap: space[2] },
  skeleton: (height: number) => ({
    height,
    borderRadius: radius.lg,
    backgroundColor: colors.muted,
    animationName: fade,
    animationDuration: "1.6s",
    animationIterationCount: "infinite",
  }),
})

const tones = stylex.create({
  info: { borderColor: colors.border, backgroundColor: mix(colors.muted, 50), color: colors.mutedForeground },
  warn: { borderColor: mix(colors.warn, 30), backgroundColor: mix(colors.warn, 8), color: colors.warnIcon },
  problem: { borderColor: mix(colors.destructive, 25), backgroundColor: mix(colors.destructive, 6), color: colors.destructive },
})

const tiles = stylex.create({
  good: { backgroundColor: mix(colors.primary, 11), color: colors.primary },
  warn: { backgroundColor: mix(colors.warn, 13), color: colors.warnIcon },
  problem: { backgroundColor: mix(colors.destructive, 10), color: colors.destructive },
  idle: { backgroundColor: colors.muted, color: colors.mutedForeground },
})

const pills = stylex.create({
  good: { borderColor: mix(colors.primary, 25), backgroundColor: mix(colors.primary, 10), color: colors.primary },
  warn: { borderColor: mix(colors.warn, 30), backgroundColor: mix(colors.warn, 10), color: colors.warnForeground },
  problem: { borderColor: mix(colors.destructive, 25), backgroundColor: mix(colors.destructive, 10), color: colors.destructive },
  idle: { borderColor: colors.border, backgroundColor: colors.muted, color: colors.mutedForeground },
})
