import { Collapsible } from "@base-ui/react/collapsible"
import * as stylex from "@stylexjs/stylex"
import { ChevronsDownUp, ChevronsUpDown, Hash, Repeat } from "lucide-react"
import { type ReactNode, useMemo, useState } from "react"

import { KindIcon } from "@/components/kind-icon"
import { SearchInput } from "@/components/ui/controls"
import { IconButton } from "@/components/ui/icon-button"
import { Tooltip } from "@/components/ui/tooltip"
import type { Auto } from "@/lib/bindings/Auto"
import type { Part } from "@/lib/bindings/Part"
import { autoNames, autoPart, fieldPart, whereUsed } from "@/lib/design"
import { kindNames, searchGroups } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"
import { useDrag } from "./drag"
import { SidePanel, StripButton } from "./side-panel"

// What was folded or opened in each report, for when people come back from the result.
const remembered = new Map<number, Record<string, boolean>>()

/** Everything that can go into the file: drag it onto a cell, or click it for the selected cell. */
export function QuestionList() {
  const { catalog, sheet, report } = useEditor()
  const [typed, setTyped] = useState("")
  const [chosen, setChosen] = useState(() => remembered.get(report.info.id) ?? {})
  const groups = useMemo(() => searchGroups(catalog.groups, typed), [catalog, typed])
  const used = useMemo(() => whereUsed(sheet), [sheet])
  const autos = (Object.keys(autoNames) as Auto[]).filter(
    (a) => (sheet.list?.group || !(a === "groupLetter" || a === "groupNumber" || a === "numberInGroup")) && autoNames[a].label.toLowerCase().includes(typed.trim().toLowerCase()),
  )
  const searching = typed.trim() !== ""
  // Numbers and dates that KoboToolbox adds by itself are seldom needed.
  const open = (id: string) => chosen[id] ?? !id.endsWith("about")
  const change = (next: Record<string, boolean>) => {
    remembered.set(report.info.id, next)
    setChosen(next)
  }
  const ids = [...catalog.groups.map((g) => g.id), "auto"]
  const anyOpen = ids.some(open)
  const section = (id: string) => ({ open: searching || open(id), onOpen: searching ? undefined : (next: boolean) => change({ ...chosen, [id]: next }) })
  return (
    <SidePanel side="left" label="Questions" shortcut="Q" width={272} strip={<StripButton side="left">Questions of the form</StripButton>}>
      <div {...stylex.props(styles.top)}>
        <h2 {...stylex.props(styles.title)}>Questions of the form</h2>
        <p {...stylex.props(styles.hint)}>Drag a question onto a cell.</p>
        <div {...stylex.props(styles.tools)}>
          <SearchInput fill label="Search questions" value={typed} onChange={setTyped} style={styles.search} />
          <IconButton
            variant="ghost"
            icon={anyOpen ? ChevronsDownUp : ChevronsUpDown}
            label={anyOpen ? "Fold all parts" : "Open all parts"}
            disabled={searching}
            onClick={() => change(Object.fromEntries(ids.map((id) => [id, !anyOpen])))}
          />
        </div>
      </div>
      <div {...stylex.props(styles.scroll)}>
        {groups.map((g) => (
          <Section key={g.id} title={g.title} count={g.questions.length} repeats={g.kind === "repeat"} {...section(g.id)}>
            {g.questions.map((q) => (
              <Item
                key={q.key}
                label={q.label}
                about={q.sample ? `For example ${q.sample}` : kindNames[q.field.kind]}
                icon={<KindIcon kind={q.field.kind} />}
                part={fieldPart(q.key)}
                cells={used.get(q.key)}
                // It may be the example that was found.
                found={searching ? q.sample : undefined}
              />
            ))}
          </Section>
        ))}
        {autos.length > 0 && (
          <Section title="Filled in by the app" count={autos.length} {...section("auto")}>
            {autos.map((a) => (
              <Item key={a} label={autoNames[a].label} about={autoNames[a].hint} icon={<Hash size={14} aria-hidden {...stylex.props(styles.faint)} />} part={autoPart(a)} />
            ))}
          </Section>
        )}
        {groups.length === 0 && autos.length === 0 && <p {...stylex.props(styles.none)}>No question contains “{typed}”.</p>}
      </div>
    </SidePanel>
  )
}

/** One part of the form. Without `onOpen` it stays open: while searching, everything found shows. */
function Section({ title, count, repeats, open, onOpen, children }: { title: string; count: number; repeats?: boolean; open: boolean; onOpen?: (open: boolean) => void; children: ReactNode }) {
  return (
    <Collapsible.Root open={open} onOpenChange={onOpen} disabled={!onOpen} {...stylex.props(styles.section)}>
      <Collapsible.Trigger title={title} {...stylex.props(styles.heading, !onOpen && styles.still, stylex.defaultMarker())}>
        <span {...stylex.props(styles.cut)}>{title}</span>
        {repeats && <Repeat size={12} aria-label="Can have several entries" {...stylex.props(styles.faint)} />}
        {onOpen && (
          <svg viewBox="0 0 8 8" aria-hidden {...stylex.props(styles.caret)}>
            <path d="M1 2.5h6L4 6z" fill="currentColor" />
          </svg>
        )}
        <span {...stylex.props(styles.count)}>{count}</span>
      </Collapsible.Trigger>
      <Collapsible.Panel {...stylex.props(styles.items)}>{children}</Collapsible.Panel>
    </Collapsible.Root>
  )
}

function Item({ label, about, icon, part, cells, found }: { label: string; about: string; icon: ReactNode; part: Part; cells?: string[]; found?: string }) {
  const { put } = useEditor()
  const { ref, dragging } = useDrag<HTMLButtonElement>(label, { type: "part", part })
  return (
    <Tooltip
      side="right"
      text={
        <span {...stylex.props(styles.tip)}>
          <b {...stylex.props(styles.tipLabel)}>{label}</b>
          <span {...stylex.props(styles.tipAbout)}>{about}</span>
        </span>
      }
    >
      <button ref={ref} type="button" onClick={() => put(part)} {...stylex.props(styles.item, dragging && styles.dragging)}>
        {icon}
        <span {...stylex.props(styles.text)}>
          <span {...stylex.props(styles.label)}>{label}</span>
          {found && <span {...stylex.props(styles.found)}>{found}</span>}
        </span>
        {cells && <span {...stylex.props(styles.used)}>{cells.length > 1 ? `${cells[0]} +${cells.length - 1}` : cells[0]}</span>}
      </button>
    </Tooltip>
  )
}

const styles = stylex.create({
  top: { display: "flex", flexDirection: "column", gap: space[2.5], padding: space[3], paddingTop: 10, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  title: { fontSize: font.ui, fontWeight: 600, lineHeight: "28px" },
  hint: { marginTop: -10, fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  tools: { display: "flex", alignItems: "center", gap: space[1], marginInlineEnd: -7 },
  search: { flexGrow: 1 },
  scroll: { flexGrow: 1, minHeight: 0, overflowY: "auto", paddingInline: space[2], paddingBottom: space[4] },
  section: { paddingTop: space[2] },
  heading: {
    // Stays in sight while its questions scroll by.
    position: "sticky",
    top: 0,
    zIndex: 1,
    display: "flex",
    alignItems: "center",
    gap: space[1.5],
    width: "100%",
    height: 34,
    paddingInline: space[2],
    borderRadius: radius.md,
    fontSize: font.xs,
    fontWeight: 600,
    textAlign: "start",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    backgroundColor: colors.background,
    cursor: "pointer",
    outline: "none",
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  still: { cursor: "default" },
  caret: { width: 8, height: 8, flexShrink: 0, transitionProperty: "transform", transitionDuration: "150ms", transform: { default: "rotate(-90deg)", [stylex.when.ancestor(":is([data-panel-open])")]: "none" } },
  count: { marginInlineStart: "auto", paddingInlineStart: space[2], fontWeight: 400, color: colors.mutedForeground, fontVariantNumeric: "tabular-nums" },
  cut: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  items: { display: "flex", flexDirection: "column", gap: 1 },
  item: {
    display: "flex",
    alignItems: "center",
    gap: space[2.5],
    width: "100%",
    minHeight: 34,
    paddingInline: space[2],
    paddingBlock: 7,
    borderRadius: radius.md,
    textAlign: "start",
    cursor: "grab",
    outline: "none",
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  dragging: { opacity: 0.4 },
  text: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, lineHeight: 1.45 },
  label: { fontSize: font.ui, overflow: "hidden", overflowWrap: "anywhere", display: "-webkit-box", WebkitBoxOrient: "vertical", WebkitLineClamp: 2 },
  found: { fontSize: font.xs, color: colors.mutedForeground, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  used: { flexShrink: 0, paddingInline: 7, borderRadius: radius.full, fontSize: font.xxs, lineHeight: "18px", fontWeight: 600, color: colors.primary, backgroundColor: `color-mix(in oklch, ${colors.primary} 13%, transparent)` },
  none: { padding: space[3], fontSize: font.ui, color: colors.mutedForeground },
  tip: { display: "flex", flexDirection: "column", gap: 2, paddingBlock: 2 },
  tipLabel: { fontWeight: 600 },
  tipAbout: { color: colors.mutedForeground },
})
