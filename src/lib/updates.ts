// New versions of the app itself. Tauri checks each download against the key the app was built with.
import { type QueryClient, queryOptions } from "@tanstack/react-query"
import { invoke } from "@tauri-apps/api/core"
import { relaunch } from "@tauri-apps/plugin-process"
import { check, type Update } from "@tauri-apps/plugin-updater"
import { useEffect, useState, useSyncExternalStore } from "react"

const HOURS = 3_600_000

export const updateQuery = queryOptions({
  queryKey: ["update"],
  queryFn: () => check({ timeout: 20_000 }),
  staleTime: 6 * HOURS,
  refetchInterval: 6 * HOURS,
  // It is a handle to the Rust side, not plain data.
  structuralSharing: false,
})

/** False on Arch Linux, where pacman looks after the app. A new version is then a new package. */
export const updatesItselfQuery = queryOptions({
  queryKey: ["updatesItself"],
  queryFn: () => invoke<boolean>("updates_itself"),
  staleTime: Number.POSITIVE_INFINITY,
})

export const openDownloads = () => invoke<void>("open_downloads")

/** Everything read again, for another account. Not the check for updates: it is slow and the same for all. */
export function readAllAgain(client: QueryClient) {
  return client.resetQueries({ predicate: (query) => query.queryKey[0] !== updateQuery.queryKey[0] })
}

/** Share downloaded so far; null while its size is unknown. */
export type Installing = { value: number | null } | null

let installing: Installing = null
const listeners = new Set<() => void>()

function set(next: Installing) {
  installing = next
  for (const listener of listeners) listener()
}

export function useInstalling(): Installing {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => installing,
  )
}

const LATER = "update.later"

/** When to speak of this version again. A newer one does not wait. */
function laterUntil(version: string) {
  const [saved, until] = (localStorage.getItem(LATER) ?? "").split(" ")
  return saved === version ? Number(until) || 0 : 0
}

/** Whether the reminder is put off, and how to put it off for a day. Settings offers the version all the same. */
export function useRemindLater(version: string): [boolean, () => void] {
  const [, again] = useState(0)
  const until = laterUntil(version)
  const later = until > Date.now()
  useEffect(() => {
    if (!later) return
    const timer = setTimeout(() => again((n) => n + 1), until - Date.now() + 1000)
    return () => clearTimeout(timer)
  }, [later, until])
  const remindLater = () => {
    localStorage.setItem(LATER, `${version} ${Date.now() + 24 * HOURS}`)
    again((n) => n + 1)
  }
  return [later, remindLater]
}

/** Downloads the update, then starts the app again as the new version. */
export async function install(update: Update) {
  if (installing) return
  set({ value: null })
  let done = 0
  let total = 0
  try {
    await update.downloadAndInstall((event) => {
      if (event.event === "Started") total = event.data.contentLength ?? 0
      if (event.event === "Progress") done += event.data.chunkLength
      set({ value: total ? Math.min(100, Math.round((done / total) * 100)) : null })
    })
    await relaunch()
  } finally {
    set(null)
  }
}
