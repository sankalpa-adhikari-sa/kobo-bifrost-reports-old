import { Collapsible } from "@base-ui/react/collapsible"
import * as stylex from "@stylexjs/stylex"
import { ChevronRight, Hash, Repeat, Sparkles } from "lucide-react"
import { useMemo, useState } from "react"

import { KindIcon } from "@/components/kind-icon"
import { SearchInput } from "@/components/ui/controls"
import type { Auto } from "@/lib/bindings/Auto"
import { autoNames, autoPart, fieldPart, whereUsed } from "@/lib/design"
import { type Question, type QuestionGroup, searchGroups } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"
import { useDrag } from "./drag"
import { SidePanel, StripButton } from "./side-panel"

/** Everything that can go into the file: drag it onto a cell, or click it for the selected cell. */
export function QuestionList() {
  const { catalog, sheet } = useEditor()
  const [typed, setTyped] = useState("")
  const groups = useMemo(() => searchGroups(catalog.groups, typed), [catalog, typed])
  const used = useMemo(() => whereUsed(sheet), [sheet])
  const autos = (Object.keys(autoNames) as Auto[]).filter(
    (a) => (sheet.list?.group || !(a === "groupLetter" || a === "groupNumber" || a === "numberInGroup")) && autoNames[a].label.toLowerCase().includes(typed.trim().toLowerCase()),
  )
  return (
    <SidePanel side="left" label="Questions" shortcut="Q" width={272} strip={<StripButton side="left">Questions of the form</StripButton>}>
      <div {...stylex.props(styles.top)}>
        <h2 {...stylex.props(styles.title)}>Questions of the form</h2>
        <p {...stylex.props(styles.hint)}>Drag one onto a cell, or click a cell and then a question.</p>
        <SearchInput label="Search questions" value={typed} onChange={setTyped} />
      </div>
      <div {...stylex.props(styles.scroll)}>
        {groups.map((g) => (
          <Group key={g.id} group={g} used={used} />
        ))}
        {autos.length > 0 && (
          <Section title="Filled in by the app" icon="auto">
            {autos.map((a) => (
              <AutoItem key={a} what={a} />
            ))}
          </Section>
        )}
        {groups.length === 0 && autos.length === 0 && <p {...stylex.props(styles.none)}>No question contains “{typed}”.</p>}
      </div>
    </SidePanel>
  )
}

function Group({ group, used }: { group: QuestionGroup; used: Map<string, string[]> }) {
  return (
    <Section title={group.title} icon={group.kind === "repeat" ? "repeat" : undefined}>
      {group.questions.map((q) => (
        <Item key={q.key} question={q} cells={used.get(q.key)} />
      ))}
    </Section>
  )
}

function Section({ title, icon, children }: { title: string; icon?: "repeat" | "auto"; children: React.ReactNode }) {
  return (
    <Collapsible.Root defaultOpen>
      <Collapsible.Trigger {...stylex.props(styles.group, stylex.defaultMarker())}>
        <ChevronRight size={13} aria-hidden {...stylex.props(styles.chevron)} />
        <span {...stylex.props(styles.cut)}>{title}</span>
        {icon === "repeat" && <Repeat size={12} aria-label="Can have several entries" />}
        {icon === "auto" && <Sparkles size={12} aria-hidden />}
      </Collapsible.Trigger>
      <Collapsible.Panel>{children}</Collapsible.Panel>
    </Collapsible.Root>
  )
}

function Item({ question, cells }: { question: Question; cells?: string[] }) {
  const { put } = useEditor()
  const part = fieldPart(question.key)
  const { ref, dragging } = useDrag<HTMLButtonElement>(question.label, { type: "part", part })
  return (
    <button ref={ref} type="button" onClick={() => put(part)} title={question.label} {...stylex.props(styles.item, dragging && styles.dragging)}>
      <KindIcon kind={question.field.kind} />
      <span {...stylex.props(styles.text)}>
        <span {...stylex.props(styles.label)}>{question.label}</span>
        {question.sample && <span {...stylex.props(styles.sample)}>{question.sample}</span>}
      </span>
      {cells && <span {...stylex.props(styles.used)}>{cells.length > 1 ? `${cells[0]} +${cells.length - 1}` : cells[0]}</span>}
    </button>
  )
}

function AutoItem({ what }: { what: Auto }) {
  const { put } = useEditor()
  const part = autoPart(what)
  const { label, hint } = autoNames[what]
  const { ref, dragging } = useDrag<HTMLButtonElement>(label, { type: "part", part })
  return (
    <button ref={ref} type="button" onClick={() => put(part)} {...stylex.props(styles.item, dragging && styles.dragging)}>
      <Hash size={14} aria-hidden {...stylex.props(styles.faint)} />
      <span {...stylex.props(styles.text)}>
        <span {...stylex.props(styles.label)}>{label}</span>
        <span {...stylex.props(styles.sample)}>{hint}</span>
      </span>
    </button>
  )
}

const styles = stylex.create({
  top: { display: "flex", flexDirection: "column", gap: space[2], padding: space[3], paddingTop: 10, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  title: { fontSize: font.ui, fontWeight: 600, lineHeight: "28px" },
  hint: { marginTop: -6, fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  scroll: { flexGrow: 1, minHeight: 0, overflowY: "auto", paddingInline: space[2], paddingBlock: space[2] },
  group: {
    display: "flex",
    alignItems: "center",
    gap: space[1],
    width: "100%",
    minHeight: 28,
    paddingInline: space[1],
    fontSize: font.xs,
    fontWeight: 600,
    textAlign: "start",
    color: { default: colors.mutedForeground, ":hover": colors.foreground },
    cursor: "pointer",
    outline: "none",
  },
  chevron: { flexShrink: 0, transitionProperty: "transform", transitionDuration: "150ms", transform: { default: "none", [stylex.when.ancestor(":is([data-panel-open])")]: "rotate(90deg)" } },
  cut: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  item: {
    display: "flex",
    alignItems: "center",
    gap: space[2],
    width: "100%",
    minHeight: 32,
    paddingInline: space[2],
    paddingBlock: 3,
    borderRadius: radius.md,
    textAlign: "start",
    cursor: "grab",
    outline: "none",
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  dragging: { opacity: 0.4 },
  text: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, lineHeight: 1.35 },
  label: { fontSize: font.ui, overflow: "hidden", display: "-webkit-box", WebkitBoxOrient: "vertical", WebkitLineClamp: 2 },
  sample: { fontSize: font.xs, color: colors.mutedForeground, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  used: { flexShrink: 0, paddingInline: space[1.5], borderRadius: 5, fontSize: 11, fontWeight: 600, color: colors.primary, backgroundColor: `color-mix(in oklch, ${colors.primary} 13%, transparent)` },
  none: { padding: space[3], fontSize: font.ui, color: colors.mutedForeground },
})
