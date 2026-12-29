import { FileSpreadsheet, FileText, type LucideIcon } from "lucide-react"

/** What a report makes, in a word and a picture. */
export function fileKind(word: boolean): { name: string; icon: LucideIcon } {
  return word ? { name: "Word", icon: FileText } : { name: "Excel", icon: FileSpreadsheet }
}

export const isWordFile = (name: string) => /\.do[ct][xm]$/i.test(name)
