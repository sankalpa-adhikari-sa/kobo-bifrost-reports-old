// One field of an Excel file with its text, where files are made and where they are set up.
import * as stylex from "@stylexjs/stylex"
import { Ban, CircleCheck, CircleDashed, Copy, CopyX, Ellipsis, Eye, EyeOff } from "lucide-react"
import { type ReactNode, useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, Input, TextArea } from "@/components/ui/controls"
import { IconButton } from "@/components/ui/icon-button"
import { Menu, type MenuEntry } from "@/components/ui/menu"
import { toast } from "@/components/ui/toast"
import type { Design } from "@/lib/bindings/Design"
import type { SheetView } from "@/lib/bindings/SheetView"
import { isUnwritten, leaveField, noField, renameField, type SheetField, splitField, writeField } from "@/lib/design"
import { colors } from "@/styles/tokens.stylex"

import { writeStyles } from "./write-fields"

/** Whether a field is written, for before its name. */
export function FieldState({ design, name }: { design: Design; name: string }) {
  if (design.blanks.without.includes(name)) return <EyeOff size={15} aria-label="Left empty" {...stylex.props(styles.state)} />
  if (isUnwritten(design, name)) return <CircleDashed size={15} aria-label="Not written yet" {...stylex.props(styles.state, styles.unwritten)} />
  return <CircleCheck size={15} aria-label="Written" {...stylex.props(styles.state, styles.written)} />
}

/**
 * Whether a text needs a larger box, from so many letters on. Another box in the middle of a word would lose
 * the cursor, so it changes when the person is done.
 */
export function useLong(value: string, wide: number) {
  const isLong = value.includes("\n") || value.length > wide
  const [long, setLong] = useState(isLong)
  return { long, onBlur: () => setLong(isLong) }
}

type Props = {
  field: SheetField
  /** All of the file: this one can take the text of another. */
  fields: readonly SheetField[]
  views: readonly SheetView[]
  design: Design
  change: (change: (design: Design) => Design, tag?: string | null) => void
  /** Before its name. */
  icon?: ReactNode
  /** At the end of the line with its name. */
  corner?: ReactNode
  /** Under its text. */
  about?: ReactNode
  /** From this many letters on there is a larger box for the text. */
  wide: number
  /** Marked in the file, but nothing is made of it yet. */
  unused?: boolean
}

export function SheetFieldInput({ field, fields, views, design, change, icon, corner, about, wide, unused }: Props) {
  const { name, places } = field
  const value = design.blanks.written[name] ?? ""
  const out = design.blanks.without.includes(name)
  const { long, onBlur } = useLong(value, wide)
  const box = { value, onValueChange: (text: string) => change((d) => writeField(d, name, text), `write-${name}`), onBlur }
  const others = fields.filter((f) => f.name !== name)
  // For what takes the field away.
  const changeAndSay = (next: (design: Design) => Design, title: string, description: string) => {
    const before = design
    change(next)
    toast.done(title, { description, action: { label: "Undo", onClick: () => change(() => before) } })
  }

  const items: MenuEntry[] = [
    { label: "Leave it empty in the file", icon: EyeOff, onClick: () => change((d) => leaveField(d, name, true)) },
    ...(others.length > 0 ? [{ label: "Same text as", icon: Copy, search: "Search fields", items: others.map((f) => ({ label: f.name, hint: design.blanks.written[f.name]?.trim(), onClick: () => changeAndSay((d) => renameField(d, name, f.name), `“${name}” now has the text of “${f.name}”`, "You write it once for both.") })) }] : []),
    ...(places.length > 1 ? [{ label: "Write each cell on its own", icon: CopyX, onClick: () => change((d) => splitField(d, views, name)) }] : []),
    ...(unused
      ? []
      : ([
          "separator",
          { label: "This is no field", icon: Ban, onClick: () => changeAndSay((d) => noField(d, name), `“${name}” is not asked for any more`, "The text stays as it is in the file.") },
        ] as const)),
  ]
  return (
    <div {...stylex.props(writeStyles.one, long && writeStyles.wide)}>
      <Field
        label={
          <span {...stylex.props(writeStyles.label, styles.label, !!corner && styles.labelCorner, out && styles.labelOut)}>
            {icon}
            <span {...stylex.props(styles.name, out && writeStyles.out)}>{name}</span>
          </span>
        }
        help={out ? "It is left empty in the file." : about}
      >
        {!out && (long ? <TextArea {...box} /> : <Input {...box} />)}
      </Field>
      {out ? (
        <Button size="sm" variant="ghost" icon={Eye} aria-label={`Write something: ${name}`} onClick={() => change((d) => leaveField(d, name, false))} style={writeStyles.leave}>
          Write something
        </Button>
      ) : (
        <div {...stylex.props(styles.more)}>
          {corner}
          <Menu trigger={<IconButton variant="ghost" size="iconSm" icon={Ellipsis} label={`More for ${name}`} />} items={items} />
        </div>
      )}
    </div>
  )
}

const styles = stylex.create({
  state: { flexShrink: 0, color: colors.mutedForeground },
  written: { color: colors.primary },
  unwritten: { color: colors.warnIcon },
  label: { display: "flex", alignItems: "flex-start", gap: 6, paddingInlineEnd: 32 },
  labelCorner: { paddingInlineEnd: 76 },
  labelOut: { paddingInlineEnd: 132 },
  name: { minWidth: 0, overflowWrap: "anywhere" },
  more: { position: "absolute", insetInlineEnd: 0, top: -4, display: "flex", alignItems: "center", gap: 2 },
})
