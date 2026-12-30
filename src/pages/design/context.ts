import { createContext, useContext } from "react"

import type { Auto } from "@/lib/bindings/Auto"
import type { Design } from "@/lib/bindings/Design"
import type { Layout } from "@/lib/bindings/Layout"
import type { ListDesign } from "@/lib/bindings/ListDesign"
import type { Part } from "@/lib/bindings/Part"
import type { Report } from "@/lib/bindings/Report"
import type { SheetDesign } from "@/lib/bindings/SheetDesign"
import type { SheetView } from "@/lib/bindings/SheetView"
import type { WordDesign } from "@/lib/bindings/WordDesign"
import type { WordView } from "@/lib/bindings/WordView"
import type { Replaced } from "@/lib/design"
import type { Catalog } from "@/lib/questions"

/** What setting up an Excel file and a Word file have in common. */
export type Editor = {
  report: Report
  design: Design
  change: (change: (design: Design) => Design, tag?: string | null) => void
  catalog: Catalog
  languages: string[]
  /** Where each question goes already, in a word or two for the list of questions. */
  used: ReadonlyMap<string, string>
  /** What the app can fill in by itself here. */
  autos: readonly Auto[]
  /** Puts something into the selected cell or blank, or says that none is selected. */
  put: (part: Part) => void
}

/** The sheet on the screen: as it is in the file, the tables it seems to have, and its design. */
export type SheetEditor = {
  /** All that are not hidden, and the tables of each. */
  sheets: readonly SheetView[]
  layouts: readonly (readonly Layout[])[]
  /** The fields of all sheets that were given the text of another one. */
  replaced: readonly Replaced[]
  /** Selects a cell, also on another sheet, and stays with the settings that are open. */
  showCell: (place: { sheet: string; cell: string }) => void
  view: SheetView
  tables: readonly Layout[]
  sheet: SheetDesign
  /** The list that the selected cell is in or closest to, and the table it fills. */
  list: ListDesign | null
  table: Layout | null
  /** Goes to the list in a row. */
  goTo: (row: number) => void
  /** Makes a list and fills in the columns the app recognises. `instead`: the list it takes the place of. */
  startList: (row: number, lastRow: number, instead?: ListDesign) => Promise<void>
  /** The same for one that grows to the right and has this row. Without a column it starts beside the titles. */
  startAcross: (row: number, col: number | null, instead?: ListDesign) => Promise<void>
  /** The selected cell: `C7`. */
  cell: string | null
  /** Puts a new column beside the one of the selected cell. */
  addColumn: (side: "before" | "after", heading: string) => Promise<void>
  /** Takes the column of the selected cell out again. */
  removeColumn: () => Promise<void>
}

export type Selected = { blank: string } | { part: string }

export type WordEditor = {
  view: WordView
  word: WordDesign
  selected: Selected | null
  select: (what: Selected) => void
  clear: (blank: string) => void
}

export const EditorContext = createContext<Editor | null>(null)
export const SheetContext = createContext<SheetEditor | null>(null)
export const WordContext = createContext<WordEditor | null>(null)

function used<T>(value: T | null): T {
  if (!value) throw new Error("used outside of the designer")
  return value
}

export const useEditor = () => used(useContext(EditorContext))
export const useSheet = () => used(useContext(SheetContext))
export const useWord = () => used(useContext(WordContext))
