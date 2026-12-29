import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { AppWindow } from "lucide-react"

import { Switch } from "@/components/ui/controls"
import { PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"

/** One setting for the whole app, shown in Settings and where it matters: beside a report's schedule. */
export function BackgroundSwitch({ ofReport }: { ofReport?: boolean }) {
  const client = useQueryClient()
  const { data } = useQuery(queries.status)
  const save = useMutation({
    mutationFn: api.setBackground,
    // Shown at once, taken back when it could not be saved.
    onMutate: (background) => client.setQueryData(queries.status.queryKey, (s) => s && { ...s, background }),
    onError: (e) => toast.problem(e),
    onSettled: () => client.invalidateQueries({ queryKey: queries.status.queryKey }),
  })
  const title = "Keep working when the window is closed"
  return (
    <PanelRow
      icon={AppWindow}
      tone={data?.background ? "good" : "idle"}
      title={title}
      text={`The app starts with the computer, makes automatic files and tells you when one is ready.${ofReport ? " This counts for all reports." : ""}`}
    >
      <Switch bare label={title} checked={!!data?.background} onChange={(on) => save.mutate(on)} />
    </PanelRow>
  )
}
