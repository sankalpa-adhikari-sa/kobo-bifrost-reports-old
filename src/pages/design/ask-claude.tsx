import { useMutation } from "@tanstack/react-query"
import { Sparkles } from "lucide-react"

import { useClaude } from "@/components/claude"
import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import { api } from "@/lib/api"
import { applyProposals, dropProposals } from "@/lib/claude"
import { plural } from "@/lib/format"

import { useEditor } from "./context"

/** Looks for questions for what is still open: the blanks of a Word file, or the columns of a sheet. `rows`: its list has them next to each other. */
export function AskClaude({ sheet = null, rows }: { sheet?: string | null; rows?: boolean }) {
  const { report, design, change } = useEditor()
  const place = sheet === null ? "blank" : rows ? "row" : "column"
  const ask = useMutation({
    mutationFn: () => api.propose(report.info.id, design, sheet),
    onSuccess: ({ found, open }) => {
      if (open === 0) return toast.done(`Every ${place} has something already`)
      if (found.length === 0) {
        const description = sheet === null ? "They may be things only you know. The app asks you for them when it makes the file." : "They stay empty, or as the file has them."
        return toast.done("Claude found no question that fits", { description })
      }
      change((d) => applyProposals(d, sheet, found))
      const names = found.slice(0, 5).map((p) => `“${p.name}”`)
      toast.done(`Claude filled ${plural(found.length, place)}`, {
        description: `See if they are right: ${names.join(", ")}${found.length > names.length ? " and others" : ""}.`,
        timeout: 12_000,
        action: { label: "Undo", onClick: () => change((d) => dropProposals(d, sheet, found)) },
      })
    },
    onError: (e) => toast.problem(e, "Claude could not help"),
  })
  if (!useClaude()) return null
  return (
    <Button size="sm" variant="ghost" icon={Sparkles} pending={ask.isPending} onClick={() => ask.mutate()}>
      Find questions for open {place}s
    </Button>
  )
}
