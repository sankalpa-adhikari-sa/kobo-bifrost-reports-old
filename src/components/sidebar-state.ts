// Whether the sidebar is there, and how wide it is. Setting up a report needs the room for the
// sheet, so there it is away until asked for, and each place remembers its own choice.
import { useSyncExternalStore } from "react"

export const MIN_WIDTH = 200
export const MAX_WIDTH = 340

export type Place = "pages" | "design"

const keys: Record<Place, string> = { pages: "sidebar", design: "sidebar.design" }
const saved = (place: Place) => (localStorage.getItem(keys[place]) ?? (place === "pages" ? "open" : "closed")) === "open"
const clamp = (width: number) => Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, width)))

type State = {
  place: Place
  /** Part of the window; otherwise it floats over the page while the pointer is on its button. */
  pinned: boolean
  peek: boolean
  /** Drawn as a card. Kept while it slides away, so that it leaves in the shape it came in. */
  floating: boolean
  width: number
  resizing: boolean
}

let state: State = { place: "pages", pinned: saved("pages"), peek: false, floating: false, width: clamp(Number(localStorage.getItem("sidebar.width")) || 232), resizing: false }
const listeners = new Set<() => void>()

function set(patch: Partial<State>) {
  state = { ...state, ...patch }
  for (const listener of listeners) listener()
}

export function setPlace(place: Place) {
  if (place !== state.place) set({ place, pinned: saved(place), peek: false, floating: false })
}

export function setPinned(pinned: boolean) {
  localStorage.setItem(keys[state.place], pinned ? "open" : "closed")
  set({ pinned, peek: false, floating: false })
}

export const toggleSidebar = () => setPinned(!state.pinned)
export const setResizing = (resizing: boolean) => set({ resizing })

export function setWidth(width: number) {
  localStorage.setItem("sidebar.width", String(clamp(width)))
  set({ width: clamp(width) })
}

// The pointer may cross a gap between the button and the card, so closing waits a moment.
let closing: ReturnType<typeof setTimeout> | undefined

export function peekEnter() {
  clearTimeout(closing)
  if (!state.pinned && !state.peek) set({ peek: true, floating: true })
}

export function peekLeave() {
  clearTimeout(closing)
  closing = setTimeout(closePeek, 80)
}

export function closePeek() {
  clearTimeout(closing)
  if (state.peek) set({ peek: false })
}

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

export const useSidebar = () => useSyncExternalStore(subscribe, () => state)
