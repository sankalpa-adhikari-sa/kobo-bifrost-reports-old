// How the blanks and the repeated parts of a Word template show while it is set up.
import * as stylex from "@stylexjs/stylex"
import { Hand, Repeat } from "lucide-react"
import type { CSSProperties, KeyboardEvent, ReactNode } from "react"

import type { Marks } from "@/components/word-paper"
import type { BlankView } from "@/lib/bindings/BlankView"
import type { Part } from "@/lib/bindings/Part"
import type { PartDesign } from "@/lib/bindings/PartDesign"
import type { PartView } from "@/lib/bindings/PartView"
import { partDesign } from "@/lib/design"
import type { Catalog } from "@/lib/questions"
import { radius, space } from "@/styles/tokens.stylex"

import { partName } from "./chips"
import { useEditor, useWord } from "./context"
import { nameOf, where } from "./rules"

const LONGEST = 70
/** Of the same question, the first and the last day are two different things. */
function named(part: Part, catalog: Catalog): string {
  const name = cut(partName(part, catalog))
  if (part.kind !== "field" || (part.format.pick !== "smallest" && part.format.pick !== "largest")) return name
  const kind = catalog.byKey.get(part.key)?.field.kind
  const [small, large] = kind === "date" || kind === "dateTime" ? ["earliest", "latest"] : ["smallest", "largest"]
  return `${name}, ${part.format.pick === "smallest" ? small : large}`
}

const cut = (text: string) => (text.length > LONGEST ? `${text.slice(0, LONGEST).trimEnd()}…` : text)

function BlankMark({ blank, style, children }: { blank: BlankView; style: CSSProperties; children?: ReactNode }) {
  const { catalog } = useEditor()
  const { word, selected, select, clear } = useWord()
  const parts = word.blanks[blank.id]?.parts ?? []
  const on = !!selected && "blank" in selected && selected.blank === blank.id
  const names = parts.map((p) => named(p, catalog)).join("")
  // An emblem at the top is no question to anyone.
  const still = blank.picture && !blank.part && parts.length === 0
  const press = (e: KeyboardEvent) => {
    if (e.key === "Enter" || e.key === " ") select({ blank: blank.id })
    else if ((e.key === "Delete" || e.key === "Backspace") && parts.length > 0) clear(blank.id)
    else return
    e.preventDefault()
  }
  const about = parts.length > 0 ? `${blank.name}: ${names}` : blank.picture ? "A picture. It stays as it is until you choose a photo." : `${blank.name}: the app asks you for it every time`
  return (
    // An inline box that runs on over several lines, which a button cannot do.
    // biome-ignore lint/a11y/useSemanticElements: see above
    <span
      role="button"
      tabIndex={0}
      data-blank={blank.id}
      title={about}
      aria-label={about}
      aria-pressed={on}
      onClick={() => select({ blank: blank.id })}
      onKeyDown={press}
      style={style}
      {...stylex.props(styles.blank, children ? styles.picture : undefined, parts.length > 0 ? styles.filled : still ? styles.still : styles.asked, on && styles.on)}
    >
      {children}
      {still ? null : children ? (
        <span {...stylex.props(styles.caption)}>{parts.length > 0 ? cut(names) : "Picture"}</span>
      ) : parts.length > 0 ? (
        parts.map((p, i) => (
          <span key={`${i}-${p.kind}`} {...stylex.props(p.kind === "text" && styles.plain, p.kind === "field" && !catalog.byKey.has(p.key) && styles.missing)}>
            {p.kind === "text" ? p.text : named(p, catalog)}
          </span>
        ))
      ) : (
        `[${blank.name}]`
      )}
    </span>
  )
}

/** "This row is written for every submission where Decision is Suitable" */
export function repeatText(part: PartView, { each, filters }: PartDesign, catalog: Catalog, language: number): string {
  const what = part.rows ? "This row" : "This part"
  switch (each.kind) {
    case "submission":
      return `${what} is written for every submission${where(filters, catalog, language)}`
    case "entry":
      return `${what} is written for every entry of “${catalog.groups.find((g) => g.kind === "repeat" && g.questions[0]?.field.repeat === each.repeat)?.title ?? "a group that is gone"}”${where(filters, catalog, language)}`
    case "value":
      return `${what} is written for every different “${cut(nameOf(catalog, each.key))}”${where(filters, catalog, language)}`
    case "written":
      return part.rows ? "You write these rows yourself" : "You write these parts yourself"
    case "asIs":
      return `${what} stays as it is in the file`
  }
}

function PartMark({ part }: { part: PartView }) {
  const {
    catalog,
    design: { language },
  } = useEditor()
  const { view, word, selected, select } = useWord()
  const design = partDesign(view, word, part.id)
  const byApp = design.each.kind !== "written" && design.each.kind !== "asIs"
  const on = !!selected && "part" in selected && selected.part === part.id
  const Icon = byApp ? Repeat : Hand
  return (
    <button type="button" aria-pressed={on} onClick={() => select({ part: part.id })} {...stylex.props(styles.part, !byApp && styles.partAsked, on && styles.on)}>
      <Icon size={12} aria-hidden {...stylex.props(styles.icon)} />
      {repeatText(part, design, catalog, language)}
    </button>
  )
}

export const marks: Marks = { Blank: BlankMark, Part: PartMark }

const ring = "0 0 0 2px #1f7a45"

const styles = stylex.create({
  blank: {
    paddingInline: 4,
    paddingBlock: 1,
    borderRadius: 4,
    cursor: "pointer",
    outline: "none",
    boxDecorationBreak: "clone",
    WebkitBoxDecorationBreak: "clone",
    boxShadow: { default: null, ":focus-visible": ring, ":is([data-over])": ring },
  },
  asked: { color: "#7a4a00", backgroundColor: { default: "#fdf0cf", ":hover": "#fbe5ae", ":is([data-over])": "#cfe9d8" } },
  filled: { color: "#125a30", backgroundColor: { default: "#dff2e6", ":hover": "#cfe9d8", ":is([data-over])": "#b8dfc6" } },
  still: { backgroundColor: { default: "transparent", ":hover": "#fdf0cf", ":is([data-over])": "#cfe9d8" } },
  on: { boxShadow: ring },
  plain: { color: "#333" },
  missing: { color: "#b3261e", textDecorationLine: "line-through" },
  picture: { position: "relative", display: "inline-block", maxWidth: "100%", padding: 4 },
  caption: {
    position: "absolute",
    insetInline: 10,
    bottom: 10,
    overflow: "hidden",
    paddingInline: 8,
    paddingBlock: 2,
    borderRadius: radius.full,
    fontSize: 12,
    fontWeight: 600,
    lineHeight: 1.5,
    textAlign: "center",
    textIndent: 0,
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
    backgroundColor: "rgb(255 255 255 / 0.92)",
  },
  part: {
    display: "inline-flex",
    alignItems: "center",
    gap: space[1.5],
    maxWidth: "100%",
    marginBlock: 3,
    paddingInline: 9,
    paddingBlock: 2,
    borderRadius: radius.lg,
    fontSize: 12,
    fontWeight: 600,
    lineHeight: 1.45,
    textAlign: "start",
    cursor: "pointer",
    outline: "none",
    color: "white",
    backgroundColor: { default: "#1f7a45", ":hover": "#19663a" },
    boxShadow: { default: null, ":focus-visible": "0 0 0 2px white, 0 0 0 4px #1f7a45" },
  },
  partAsked: { color: "#7a4a00", backgroundColor: { default: "#fbe5ae", ":hover": "#f8d98c" } },
  icon: { flexShrink: 0 },
})
