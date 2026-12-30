import { useCallback, useEffect, useReducer, useRef, useState } from "react"

import { toast } from "@/components/ui/toast"
import { api, queries, queryClient, readAfter } from "@/lib/api"
import type { Design } from "@/lib/bindings/Design"
import { columnsKey } from "@/lib/design"

type State = { past: Design[]; now: Design; future: Design[]; tag: string | null }
type Change = (design: Design) => Design
type Action =
  /** `tag`: changes of one kind in a row, such as typing in a field, are one step back. */
  | { do: "change"; change: Change; tag: string | null }
  /** Completes the last step instead of making a new one. */
  | { do: "amend"; change: Change }
  | { do: "undo" }
  | { do: "redo" }

const STEPS = 200

export function historyReducer(state: State, action: Action): State {
  switch (action.do) {
    case "change": {
      const now = action.change(state.now)
      if (now === state.now) return state
      const same = action.tag !== null && action.tag === state.tag
      return { past: same ? state.past : [...state.past, state.now].slice(-STEPS), now, future: [], tag: action.tag }
    }
    case "amend":
      return { ...state, now: action.change(state.now) }
    case "undo": {
      const before = state.past.at(-1)
      return before ? { past: state.past.slice(0, -1), now: before, future: [state.now, ...state.future], tag: null } : state
    }
    case "redo": {
      const [next, ...future] = state.future
      return next ? { past: [...state.past, state.now], now: next, future, tag: null } : state
    }
  }
}

/** The design being edited: every change can be undone and is saved by itself. */
export function useDesignHistory(id: number, saved: Design) {
  const [state, dispatch] = useReducer(historyReducer, { past: [], now: saved, future: [], tag: null })
  const [saving, setSaving] = useState(false)
  const written = useRef(saved)
  const waiting = useRef<Promise<void>>(Promise.resolve())
  const latest = useRef(state.now)
  latest.current = state.now

  /** Saves what is not saved yet; resolves when it is. */
  const flush = useCallback(() => {
    const design = latest.current
    if (design === written.current) return waiting.current
    written.current = design
    setSaving(true)
    waiting.current = waiting.current
      .then(() => api.saveDesign(id, design))
      .then(() => {
        const { queryKey } = queries.report(id)
        const before = queryClient.getQueryData(queryKey)
        queryClient.setQueryData(queryKey, (r) => r && { ...r, design })
        // Its sheets are drawn with the added columns.
        if (before && columnsKey(before.design) !== columnsKey(design)) void queryClient.invalidateQueries({ queryKey, exact: true })
        void queryClient.invalidateQueries({ queryKey: queries.reports.queryKey })
        void queryClient.invalidateQueries({ queryKey: ["people"] })
      })
      .catch((error) => toast.problem(error, "Your last change was not saved"))
      .finally(() => setSaving(false))
    readAfter(waiting.current)
    return waiting.current
  }, [id])

  useEffect(() => {
    if (state.now === written.current) return
    const timer = setTimeout(flush, 400)
    return () => clearTimeout(timer)
  }, [state.now, flush])
  // Leaving the page within that moment.
  useEffect(() => () => void flush(), [flush])

  return {
    design: state.now,
    change: useCallback((change: Change, tag: string | null = null) => dispatch({ do: "change", change, tag }), []),
    amend: useCallback((change: Change) => dispatch({ do: "amend", change }), []),
    undo: state.past.length > 0 ? () => dispatch({ do: "undo" }) : null,
    redo: state.future.length > 0 ? () => dispatch({ do: "redo" }) : null,
    flush,
    saving: saving || state.now !== written.current,
  }
}
