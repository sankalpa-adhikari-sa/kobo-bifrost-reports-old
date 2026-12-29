import { useSyncExternalStore } from "react"

export type Theme = "system" | "light" | "dark"

const system = matchMedia("(prefers-color-scheme: dark)")
const listeners = new Set<() => void>()

const read = (): Theme => {
  const saved = localStorage.getItem("theme")
  return saved === "light" || saved === "dark" ? saved : "system"
}

function apply() {
  const theme = read()
  document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && system.matches))
  for (const listener of listeners) listener()
}

system.addEventListener("change", apply)

export function setTheme(theme: Theme) {
  localStorage.setItem("theme", theme)
  apply()
}

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

export const useTheme = () => useSyncExternalStore(subscribe, read)

/** Whether the app is dark now, also when it follows the computer. */
export const useDark = () => useSyncExternalStore(subscribe, () => document.documentElement.classList.contains("dark"))
