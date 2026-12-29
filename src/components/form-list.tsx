import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { useEffect } from "react"

import { api, queries } from "@/lib/api"

/** The forms seen last time, at once; and KoboToolbox is asked for new ones on the way. */
export function useForms() {
  const client = useQueryClient()
  const forms = useQuery(queries.forms)
  const refresh = useMutation({
    mutationKey: ["refresh-forms"],
    mutationFn: api.refreshForms,
    onSuccess: (list) => client.setQueryData(queries.forms.queryKey, list),
  })
  const { mutate } = refresh
  useEffect(() => mutate(), [mutate])
  const waiting = forms.isPending || (forms.data?.length === 0 && (refresh.isPending || refresh.isIdle))
  return {
    /** Undefined while there is nothing to show yet, but it may still come. */
    list: waiting ? undefined : forms.data,
    refreshing: refresh.isPending,
    refresh: () => mutate(),
    error: forms.error ?? refresh.error,
  }
}
