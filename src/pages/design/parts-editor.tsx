// The pieces a cell, a blank or a file name is made of, one after another.
import { attachClosestEdge } from "@atlaskit/pragmatic-drag-and-drop-hitbox/closest-edge/attach-closest-edge"
import { extractClosestEdge } from "@atlaskit/pragmatic-drag-and-drop-hitbox/closest-edge/extract-closest-edge"
import { reorderWithEdge } from "@atlaskit/pragmatic-drag-and-drop-hitbox/util/reorder-with-edge"
import { draggable, dropTargetForElements } from "@atlaskit/pragmatic-drag-and-drop/element/adapter"
import { combine } from "@atlaskit/pragmatic-drag-and-drop/utils/combine"
import * as stylex from "@stylexjs/stylex"
import { Calculator, ChevronDown, GripVertical, Hash, PencilLine, Plus, Sparkles, Trash2, Type } from "lucide-react"
import { type ReactNode, useEffect, useEffectEvent, useId, useRef, useState } from "react"

import { KindIcon } from "@/components/kind-icon"
import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Input, TextArea } from "@/components/ui/controls"
import { IconButton } from "@/components/ui/icon-button"
import { Menu } from "@/components/ui/menu"
import type { Auto } from "@/lib/bindings/Auto"
import type { Design } from "@/lib/bindings/Design"
import type { Format } from "@/lib/bindings/Format"
import type { Part } from "@/lib/bindings/Part"
import { autoNames, autoPart, fieldPart, leaveField, sheetFields, sumPart, textPart, writeField } from "@/lib/design"
import { FieldState, useLong } from "@/pages/sheet-field"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { partName } from "./chips"
import { useEditor } from "./context"
import { FormatOptions, SumOptions } from "./format-options"

/** For the fields among the pieces: what people write themselves into an Excel file. */
export type FieldTools = {
  onAdd: () => void
  onRename: (from: string, to: string) => void
  /** Makes a field of what is only marked in the file so far, before it is written. */
  use?: (design: Design, name: string) => Design
  /** Under the value of one of the pieces. */
  about?: (name: string, index: number) => ReactNode
  /** The pieces are only in the file so far: there is nothing to take out. */
  unused?: boolean
}

type Props = {
  parts: Part[]
  /** `tag`: see useDesignHistory. */
  onChange: (parts: Part[], tag?: string) => void
  many: boolean
  autos: readonly Auto[]
  /** Blanks a calculation can use. Without them there are no calculations here. */
  sums?: readonly string[]
  /** How a new piece is written at first. */
  usual?: (part: Part) => Part
  /** Only for an Excel file. */
  fields?: FieldTools
}

export function PartsEditor({ parts, onChange, many, autos, sums, usual, fields }: Props) {
  const { catalog } = useEditor()
  const list = useId()
  // A single answer shows its options until someone closes them, and so does a field that was just added.
  const [chosen, setOpen] = useState<number | null | "newField">()
  const open = chosen === "newField" ? parts.findLastIndex((p) => p.kind === "blank") : chosen === undefined ? (parts.length === 1 ? 0 : null) : chosen
  const set = (i: number, part: Part, tag?: string) => onChange(parts.map((p, n) => (n === i ? part : p)), tag)
  const add = (added: Part) => {
    const part = usual ? usual(added) : added
    // Two pieces side by side read better with a space between them.
    const before = parts.at(-1)
    const spaced = before && before.kind !== "text" && part.kind !== "text" ? [...parts, textPart(" "), part] : [...parts, part]
    onChange(spaced)
    setOpen(part.kind === "text" ? null : spaced.length - 1)
  }
  return (
    <div {...stylex.props(styles.editor)}>
      {parts.length > 0 && (
        <ul {...stylex.props(styles.parts)}>
          {parts.map((part, i) => (
            <PartRow
              // Pieces have no identity of their own; their place is the best there is.
              key={`${i}-${part.kind}`}
              index={i}
              list={list}
              part={part}
              many={many}
              sums={sums}
              fields={fields}
              alone={parts.length === 1}
              open={open === i}
              onOpen={() => setOpen(open === i ? null : i)}
              onChange={(p, tag) => set(i, p, tag)}
              onRemove={() => {
                onChange(parts.filter((_, n) => n !== i))
                setOpen(null)
              }}
              onMove={(from, to) => {
                onChange(to(parts))
                if (open === from) setOpen(null)
              }}
            />
          ))}
        </ul>
      )}
      <div {...stylex.props(styles.add)}>
        <QuestionPicker
          catalog={catalog}
          value={null}
          onChange={(key) => key && add(fieldPart(key))}
          trigger={
            <Button size="sm" icon={Plus}>
              Answer
            </Button>
          }
        />
        <Button size="sm" icon={Type} onClick={() => add(textPart(""))}>
          Text
        </Button>
        <Menu
          align="start"
          trigger={
            <Button size="sm" icon={Sparkles}>
              Automatic
            </Button>
          }
          items={autos.map((a) => ({ label: autoNames[a].label, onClick: () => add(autoPart(a)) }))}
        />
        {fields && (
          <Button
            size="sm"
            icon={PencilLine}
            title="Something you write yourself before the file is made"
            onClick={() => {
              fields.onAdd()
              setOpen("newField")
            }}
          >
            Field
          </Button>
        )}
        {sums && (
          <Button size="sm" icon={Calculator} onClick={() => add(sumPart(""))}>
            Calculation
          </Button>
        )}
      </div>
    </div>
  )
}

type RowProps = {
  index: number
  list: string
  part: Part
  many: boolean
  sums?: readonly string[]
  fields?: FieldTools
  /** Nothing else is in the cell. */
  alone: boolean
  open: boolean
  onOpen: () => void
  onChange: (part: Part, tag?: string) => void
  onRemove: () => void
  onMove: (from: number, to: (parts: Part[]) => Part[]) => void
}

function PartRow({ index, list, part, many, sums, fields, alone, open, onOpen, onChange, onRemove, onMove }: RowProps) {
  const { catalog, design } = useEditor()
  const row = useRef<HTMLLIElement>(null)
  const grip = useRef<HTMLSpanElement>(null)
  const [edge, setEdge] = useState<"top" | "bottom" | null>(null)
  const move = useEffectEvent(onMove)

  useEffect(() => {
    if (!row.current || !grip.current) return
    const mine = { list, index }
    return combine(
      draggable({ element: row.current, dragHandle: grip.current, getInitialData: () => mine }),
      dropTargetForElements({
        element: row.current,
        canDrop: ({ source }) => source.data.list === list && source.data.index !== index,
        getData: ({ input, element }) => attachClosestEdge(mine, { input, element, allowedEdges: ["top", "bottom"] }),
        onDrag: ({ self }) => setEdge(extractClosestEdge(self.data) as "top" | "bottom" | null),
        onDragLeave: () => setEdge(null),
        onDrop: ({ self, source }) => {
          setEdge(null)
          const from = source.data.index as number
          move(from, (parts) =>
            reorderWithEdge({ list: parts, startIndex: from, indexOfTarget: index, closestEdgeOfTarget: extractClosestEdge(self.data), axis: "vertical" }),
          )
        },
      }),
    )
  }, [list, index])

  const question = part.kind === "field" ? catalog.byKey.get(part.key) : undefined
  const missing = part.kind === "field" && !question
  const formatted = part.kind === "field" || part.kind === "sum" || part.kind === "blank" || (part.kind === "auto" && part.what === "today")
  const setFormat = (change: Partial<Format>) => {
    if (part.kind !== "text" && part.kind !== "blank") onChange({ ...part, format: { ...part.format, ...change } }, `format-${list}-${index}-${Object.keys(change).join()}`)
  }
  return (
    <li ref={row} {...stylex.props(styles.part, edge === "top" && styles.edgeTop, edge === "bottom" && styles.edgeBottom)}>
      <div {...stylex.props(styles.row)}>
        <span ref={grip} aria-hidden {...stylex.props(styles.grip)}>
          <GripVertical size={14} />
        </span>
        {part.kind === "text" ? (
          <Input aria-label="Text" value={part.text} placeholder="Type some text" onValueChange={(text) => onChange({ ...part, text }, `text-${list}-${index}`)} style={styles.textInput} />
        ) : (
          <button type="button" aria-expanded={formatted ? open : undefined} disabled={!formatted} onClick={onOpen} {...stylex.props(styles.name)}>
            {question ? <KindIcon kind={question.field.kind} /> : part.kind === "sum" ? <Calculator size={14} aria-hidden {...stylex.props(styles.faint)} /> : part.kind === "blank" ? <FieldState design={design} name={part.name} /> : <Hash size={14} aria-hidden {...stylex.props(styles.faint)} />}
            <span {...stylex.props(styles.label, missing && styles.missing)}>
              {partName(part, catalog)}
              {missing && " (no longer in the form)"}
            </span>
            {formatted && <ChevronDown size={14} aria-hidden {...stylex.props(styles.faint, open && styles.turned)} />}
          </button>
        )}
        {!fields?.unused && <Button variant="ghost" size="iconSm" icon={Trash2} aria-label="Remove" onClick={onRemove} />}
      </div>
      {open && part.kind === "sum" && (
        <div {...stylex.props(styles.options)}>
          <SumOptions formula={part.formula} names={sums ?? []} onFormula={(formula) => onChange({ ...part, formula }, `sum-${list}-${index}`)} format={part.format} onChange={setFormat} />
        </div>
      )}
      {part.kind === "blank" && <FieldBoxes name={part.name} index={index} open={open} fields={fields} />}
      {open && part.kind !== "text" && part.kind !== "sum" && part.kind !== "blank" && formatted && (
        <div {...stylex.props(styles.options)}>
          <FormatOptions
            format={part.format}
            onChange={setFormat}
            question={question}
            alone={alone}
            kind={question?.field.kind ?? (part.kind === "auto" ? "date" : "text")}
            many={
              many &&
              part.kind === "field" &&
              design.split.kind !== "perSubmission" &&
              // All submissions of such a file have the same answer to it.
              !(design.split.kind === "perValue" && design.split.key === part.key)
            }
          />
        </div>
      )}
    </li>
  )
}

/** A field of the cell: what is written into it, and what it is called when it is open. */
function FieldBoxes({ name, index, open, fields }: { name: string; index: number; open: boolean; fields?: FieldTools }) {
  const { design, change } = useEditor()
  const id = useId()
  const [typed, setTyped] = useState<string | null>(null)
  const value = design.blanks.written[name] ?? ""
  const { long, onBlur } = useLong(value, 30)
  const box = {
    id: `${id}-value`,
    "aria-label": `Value of ${name}`,
    value,
    placeholder: design.blanks.without.includes(name) ? "Left empty" : "Not written yet",
    onValueChange: (text: string) => change((d) => writeField(leaveField(fields?.use?.(d, name) ?? d, name, false), name, text), `write-${name}`),
    onBlur,
  }
  // Taken when the person is done typing: half a name could be the one of another field.
  const rename = () => {
    const next = (typed ?? "").trim().replace(/\s+/g, " ")
    if (next && next !== name) fields?.onRename(name, next)
    setTyped(null)
  }
  const others = sheetFields(design).filter((f) => f.name !== name)
  const about = fields?.about?.(name, index)
  return (
    <div {...stylex.props(styles.boxes)}>
      <label htmlFor={box.id} {...stylex.props(styles.boxLabel)}>
        Value
      </label>
      {long ? <TextArea {...box} /> : <Input {...box} style={styles.box} />}
      {about && <div {...stylex.props(styles.about)}>{about}</div>}
      {open && (
        <>
          <label htmlFor={`${id}-name`} {...stylex.props(styles.boxLabel)}>
            Name
          </label>
          <div {...stylex.props(styles.nameBox)}>
            <Input id={`${id}-name`} value={typed ?? name} onValueChange={setTyped} onBlur={rename} onKeyDown={(e) => e.key === "Enter" && rename()} style={[styles.box, others.length > 0 && styles.boxWithMenu]} />
            {others.length > 0 && (
              <div {...stylex.props(styles.names)}>
                <Menu
                  search="Search fields"
                  trigger={<IconButton variant="ghost" icon={ChevronDown} label="Choose another field" style={styles.namesButton} />}
                  items={others.map((f) => ({ label: f.name, hint: design.blanks.written[f.name]?.trim(), onClick: () => fields?.onRename(name, f.name) }))}
                />
              </div>
            )}
          </div>
          <p {...stylex.props(styles.about)}>Same name, same value.</p>
        </>
      )}
    </div>
  )
}

const styles = stylex.create({
  editor: { display: "flex", flexDirection: "column", gap: space[2] },
  parts: { display: "flex", flexDirection: "column", gap: space[1.5] },
  part: { position: "relative", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg, backgroundColor: colors.card },
  edgeTop: { boxShadow: `0 -3px 0 -1px ${colors.primary}` },
  edgeBottom: { boxShadow: `0 3px 0 -1px ${colors.primary}` },
  row: { display: "flex", alignItems: "center", gap: 2, minHeight: 36, paddingInlineEnd: space[1] },
  grip: { display: "flex", alignItems: "center", alignSelf: "stretch", paddingInline: space[1], color: colors.mutedForeground, cursor: "grab" },
  name: { display: "flex", alignItems: "center", gap: space[2], flexGrow: 1, minWidth: 0, minHeight: 34, fontSize: font.ui, fontWeight: 500, textAlign: "start", outline: "none", cursor: { default: "pointer", ":disabled": "default" }, textDecoration: { default: "none", ":focus-visible": "underline" } },
  label: { flexGrow: 1, minWidth: 0, overflowWrap: "anywhere", lineHeight: 1.35 },
  missing: { color: colors.destructive },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  turned: { transform: "rotate(180deg)" },
  textInput: { flexGrow: 1, height: 28, marginBlock: 3 },
  options: { padding: space[3], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
  boxes: { display: "grid", gridTemplateColumns: "38px minmax(0, 1fr)", columnGap: space[2], rowGap: space[1.5], paddingInline: space[2], paddingBottom: space[2] },
  boxLabel: { fontSize: font.xs, lineHeight: "28px", color: colors.mutedForeground },
  box: { height: 28 },
  boxWithMenu: { paddingInlineEnd: 30 },
  nameBox: { position: "relative" },
  names: { position: "absolute", insetInlineEnd: 2, top: 2 },
  namesButton: { width: 24, height: 24 },
  about: { gridColumn: 2, fontSize: font.xs, lineHeight: 1.45, color: colors.mutedForeground },
  add: { display: "flex", flexWrap: "wrap", gap: space[1.5] },
})
