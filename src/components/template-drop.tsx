import { dropTargetForExternal } from "@atlaskit/pragmatic-drag-and-drop/external/adapter"
import { containsFiles, getFiles } from "@atlaskit/pragmatic-drag-and-drop/external/file"
import * as stylex from "@stylexjs/stylex"
import { open } from "@tauri-apps/plugin-dialog"
import { FileSpreadsheet, Upload } from "lucide-react"
import { useEffect, useEffectEvent, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import type { TemplateSource } from "@/lib/bindings/TemplateSource"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

export type Template = { name: string; source: TemplateSource }

const ENDINGS = /\.(xlsx|xlsm|xltx|xltm)$/i

export async function chooseTemplate(): Promise<Template | null> {
  const path = await open({ title: "Choose your Excel file", filters: [{ name: "Excel files", extensions: ["xlsx", "xlsm", "xltx", "xltm"] }] })
  return path ? { name: path.split(/[\\/]/).at(-1) ?? path, source: { kind: "path", path } } : null
}

function readDropped(file: File): Promise<Template> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onerror = () => reject(new Error("The file could not be read. Choose it with the button instead."))
    reader.onload = () => resolve({ name: file.name, source: { kind: "data", name: file.name, data: String(reader.result).split(",")[1] ?? "" } })
    reader.readAsDataURL(file)
  })
}

/** Takes an Excel file, dropped on it or chosen in a window. */
export function TemplateDrop({ value, onChange }: { value: Template | null; onChange: (template: Template) => void }) {
  const area = useRef<HTMLDivElement>(null)
  const [over, setOver] = useState(false)
  const take = useEffectEvent(onChange)

  useEffect(() => {
    if (!area.current) return
    return dropTargetForExternal({
      element: area.current,
      canDrop: containsFiles,
      onDragEnter: () => setOver(true),
      onDragLeave: () => setOver(false),
      onDrop: ({ source }) => {
        setOver(false)
        const file = getFiles({ source }).find((f) => ENDINGS.test(f.name))
        if (!file) return toast.problem(new Error("Drop an Excel file, ending in .xlsx. An older .xls file has to be saved as .xlsx in Excel first."))
        readDropped(file).then(take, toast.problem)
      },
    })
  }, [])

  return (
    <div ref={area} {...stylex.props(styles.area, over && styles.over, !!value && styles.filled)}>
      {value ? <FileSpreadsheet size={22} aria-hidden {...stylex.props(styles.chosen)} /> : <Upload size={22} aria-hidden {...stylex.props(styles.faint)} />}
      <div {...stylex.props(styles.text)}>
        <span {...stylex.props(styles.name)}>{value ? value.name : "Drop your Excel file here"}</span>
        {!value && <span {...stylex.props(styles.faint)}>The file you fill in by hand today. It is copied; the original never changes.</span>}
      </div>
      <Button onClick={() => chooseTemplate().then((t) => t && onChange(t), toast.problem)}>{value ? "Choose another" : "Choose file"}</Button>
    </div>
  )
}

const styles = stylex.create({
  area: {
    display: "flex",
    alignItems: "center",
    gap: space[4],
    minHeight: 84,
    paddingInline: space[5],
    paddingBlock: space[4],
    borderWidth: 1.5,
    borderStyle: "dashed",
    borderColor: colors.input,
    borderRadius: radius.lg,
    transitionProperty: "background-color, border-color",
    transitionDuration: "150ms",
  },
  filled: { borderStyle: "solid", borderWidth: 1 },
  over: { borderColor: colors.primary, backgroundColor: `color-mix(in oklch, ${colors.primary} 8%, transparent)` },
  text: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, fontSize: font.ui },
  name: { fontSize: font.sm, fontWeight: 500, overflowWrap: "anywhere" },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  chosen: { flexShrink: 0, color: colors.primary },
})
