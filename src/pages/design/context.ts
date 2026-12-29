import { createContext, useContext } from "react"

import type { Design } from "@/lib/bindings/Design"
import type { Layout } from "@/lib/bindings/Layout"
import type { Part } from "@/lib/bindings/Part"
import type { Report } from "@/lib/bindings/Report"
import type { SheetDesign } from "@/lib/bindings/SheetDesign"
import type { SheetView } from "@/lib/bindings/SheetView"
import type { Catalog } from "@/lib/questions"

export type Editor = {
  report: Report
  design: Design
  change: (change: (design: Design) => Design, tag?: string | null) => void
  catalog: Catalog
  /** The sheet on the screen: as it is in the file, where its list seems to be, and its design. */
  view: SheetView
  layout: Layout | null
  sheet: SheetDesign
  /** The selected cell: `C7`. */
  cell: string | null
  /** Puts something into the selected cell, or says that none is selected. */
  put: (part: Part) => void
  languages: string[]
}

export const EditorContext = createContext<Editor | null>(null)

export function useEditor(): Editor {
  const editor = useContext(EditorContext)
  if (!editor) throw new Error("useEditor outside of the designer")
  return editor
}
