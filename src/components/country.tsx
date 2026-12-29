import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { CalendarDays } from "lucide-react"

import { Segmented } from "@/components/ui/controls"
import { PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"

/** Whether Nepali dates, amounts and units are offered. */
export const useNepal = () => useQuery(queries.status).data?.nepal ?? false

/** How new reports write dates and amounts. The clock of the computer makes the first guess. */
export function CountryRow() {
  const client = useQueryClient()
  const nepal = useNepal()
  const save = useMutation({
    mutationFn: api.setNepal,
    onMutate: (on) => client.setQueryData(queries.status.queryKey, (s) => s && { ...s, nepal: on }),
    onError: (e) => toast.problem(e),
    // Files that were opened before say how their blanks are written.
    onSettled: () => client.invalidateQueries(),
  })
  return (
    <PanelRow icon={CalendarDays} title="Dates and amounts" text={`New reports write ${nepal ? "Nepali dates in Nepali files, and amounts as 1,49,589.00" : "dates as 29/12/2026 and amounts as 149,589.00"}. You can change it in every report.`}>
      <Segmented
        label="Dates and amounts"
        value={nepal ? "nepal" : "other"}
        onChange={(v) => save.mutate(v === "nepal")}
        options={[
          { value: "nepal", label: "Nepal" },
          { value: "other", label: "Other countries" },
        ]}
      />
    </PanelRow>
  )
}
