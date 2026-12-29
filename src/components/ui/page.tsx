import * as stylex from "@stylexjs/stylex"
import { Check, type LucideIcon } from "lucide-react"
import type { ReactNode, Ref } from "react"

import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { Tile, type Tone } from "./feedback"

type PageProps = {
  title: ReactNode
  /** What state it is in, beside the title. */
  state?: ReactNode
  description?: ReactNode
  actions?: ReactNode
  children?: ReactNode
}

/** A page that scrolls under the bar at the top. */
export function Page({ title, state, description, actions, children }: PageProps) {
  return (
    <div {...stylex.props(styles.scroll)}>
      <div {...stylex.props(styles.page)}>
        <PageHeader title={title} state={state} description={description} actions={actions} />
        {children}
      </div>
    </div>
  )
}

export function PageHeader({ title, state, description, actions }: Omit<PageProps, "children">) {
  return (
    <header {...stylex.props(styles.header)}>
      <div {...stylex.props(styles.heading)}>
        <div {...stylex.props(styles.titleRow)}>
          <h1 {...stylex.props(styles.title)}>{title}</h1>
          {state}
        </div>
        {description && <p {...stylex.props(styles.description)}>{description}</p>}
      </div>
      {actions && <div {...stylex.props(styles.actions)}>{actions}</div>}
    </header>
  )
}

/** A box with a quiet bar at the top: a title on the left, tools on the right. */
export function Panel({ ref, title, about, tools, children }: { ref?: Ref<HTMLElement>; title?: ReactNode; about?: ReactNode; tools?: ReactNode; children: ReactNode }) {
  return (
    <section ref={ref} {...stylex.props(panelStyles.panel)}>
      {title && (
        <div {...stylex.props(panelStyles.bar)}>
          <h2 {...stylex.props(panelStyles.title)}>{title}</h2>
          {about}
          {tools && <div {...stylex.props(panelStyles.tools)}>{tools}</div>}
        </div>
      )}
      {title ? <div>{children}</div> : children}
    </section>
  )
}

/** One line of a panel: a tile, what it is, and what can be done with it. */
export function PanelRow({ icon, tone, title, text, children }: { icon: LucideIcon; tone?: Tone; title: ReactNode; text?: ReactNode; children?: ReactNode }) {
  return (
    <div {...stylex.props(styles.row)}>
      <Tile icon={icon} tone={tone} large />
      <div {...stylex.props(styles.rowText)}>
        <span {...stylex.props(styles.rowTitle)}>{title}</span>
        {text && <span {...stylex.props(styles.rowAbout)}>{text}</span>}
      </div>
      {children && <div {...stylex.props(styles.rowEnd)}>{children}</div>}
    </div>
  )
}

/** One of the things to decide, ticked off once it is. */
export function Step({ n, done, title, tools, children }: { n: number; done: boolean; title: string; tools?: ReactNode; children: ReactNode }) {
  return (
    <Panel
      title={
        <span {...stylex.props(styles.step)}>
          <span {...stylex.props(styles.badge, done && styles.badgeDone)}>{done ? <Check size={12} strokeWidth={3} aria-label="Done" /> : n}</span>
          {title}
        </span>
      }
      tools={tools}
    >
      <div {...stylex.props(panelStyles.body)}>{children}</div>
    </Panel>
  )
}

export const panelStyles = stylex.create({
  panel: { display: "flex", flexDirection: "column", flexShrink: 0, minWidth: 0, overflow: "hidden", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.card },
  bar: {
    display: "flex",
    flexShrink: 0,
    alignItems: "center",
    columnGap: space[2],
    rowGap: space[1.5],
    minHeight: 46,
    paddingBlock: space[2],
    paddingInline: space[4],
    borderBottomWidth: 1,
    borderBottomStyle: "solid",
    borderBottomColor: colors.border,
    backgroundColor: `color-mix(in oklch, ${colors.muted} 40%, ${colors.card})`,
    fontSize: font.xs,
    color: colors.mutedForeground,
  },
  title: { fontSize: font.ui, fontWeight: 500, color: colors.foreground },
  tools: { display: "flex", alignItems: "center", gap: space[1], marginInlineStart: "auto" },
  body: { display: "flex", flexDirection: "column", gap: space[4], padding: space[4] },
})

const styles = stylex.create({
  scroll: { height: "100%", overflowY: "auto" },
  page: { display: "flex", flexDirection: "column", gap: space[5], minHeight: "100%", paddingInline: space[8], paddingTop: space[6], paddingBottom: 40 },
  header: { display: "flex", flexShrink: 0, alignItems: "flex-end", justifyContent: "space-between", gap: space[5] },
  heading: { display: "flex", flexDirection: "column", gap: space[1], minWidth: 0 },
  titleRow: { display: "flex", flexWrap: "wrap", alignItems: "center", columnGap: space[3], rowGap: space[1] },
  title: { fontSize: font.xl, fontWeight: 600, lineHeight: 1.35, letterSpacing: "-0.02em", textWrap: "balance", overflowWrap: "anywhere" },
  description: { fontSize: font.sm, lineHeight: 1.5, color: colors.mutedForeground, textWrap: "pretty" },
  actions: { display: "flex", flexShrink: 0, alignItems: "center", gap: space[2] },
  step: { display: "flex", alignItems: "center", gap: space[2.5] },
  badge: { display: "grid", placeItems: "center", flexShrink: 0, width: 20, height: 20, borderRadius: radius.full, fontSize: font.xxs, fontWeight: 600, color: colors.mutedForeground, backgroundColor: `color-mix(in oklch, ${colors.foreground} 8%, transparent)` },
  badgeDone: { color: colors.primaryForeground, backgroundColor: colors.primary },
  row: {
    // In a small window the controls go under the text.
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    columnGap: space[4],
    rowGap: space[3],
    minHeight: 68,
    paddingInline: space[4],
    paddingBlock: space[3.5],
    borderTopWidth: { default: 1, ":first-child": 0 },
    borderTopStyle: "solid",
    borderTopColor: colors.border,
  },
  rowText: { display: "flex", flexDirection: "column", flexGrow: 1, flexBasis: 240, minWidth: 0 },
  rowTitle: { fontSize: font.sm, fontWeight: 500, overflowWrap: "anywhere" },
  rowAbout: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  rowEnd: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[2] },
})
