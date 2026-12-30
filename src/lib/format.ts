const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" })
/** 17:00 or 5:00 PM, the way this computer shows the time in its own fields. */
const hour12 = new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions().hour12 ?? false
const time = new Intl.DateTimeFormat(hour12 ? "en-US" : "en-GB", { hour: hour12 ? "numeric" : "2-digit", minute: "2-digit" })

/** `17:00`, as stored, for reading. */
export const clock = (hhmm: string) => time.format(new Date(`2000-01-01T${hhmm}`))

/** Kobo leaves the time zone out of times that are in UTC. */
function parse(iso: string) {
  return new Date(/([zZ]|[+-]\d\d:?\d\d)$/.test(iso) ? iso : `${iso}Z`)
}

const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
const daysAgo = (date: Date, now: Date) => Math.round((midnight(now) - midnight(date)) / 86_400_000)

/** "today 14:05", "yesterday 09:30", "12 Dec 2026" */
export function moment(iso: string | null | undefined, now = new Date()): string {
  if (!iso) return ""
  const date = parse(iso)
  if (Number.isNaN(date.getTime())) return iso
  const days = daysAgo(date, now)
  if (days === 0) return `today ${time.format(date)}`
  if (days === 1) return `yesterday ${time.format(date)}`
  return day.format(date)
}

export const periods = ["Today", "Yesterday", "Last 7 days", "Last 30 days", "Older"]

/** Which of `periods` a time is in. */
export function periodOf(iso: string, now = new Date()): string {
  const days = daysAgo(parse(iso), now)
  return days <= 0 ? "Today" : days === 1 ? "Yesterday" : days < 7 ? "Last 7 days" : days < 30 ? "Last 30 days" : "Older"
}

export const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)

/** "1 submission", "24 submissions" */
export function plural(n: number, one: string, many = `${one}s`) {
  return `${n.toLocaleString("en")} ${n === 1 ? one : many}`
}

/** 1 → A, 27 → AA */
export function columnName(col: number): string {
  let name = ""
  for (let n = col; n > 0; n = Math.floor((n - 1) / 26)) name = String.fromCharCode(65 + ((n - 1) % 26)) + name
  return name
}

/** A → 1, aa → 27. Not a number for anything else. */
export const columnNumber = (name: string): number => (/^[a-z]{1,3}$/i.test(name) ? [...name.toUpperCase()].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0) : Number.NaN)

export const cellName = (row: number, col: number) => `${columnName(col)}${row}`

export function parseCell(name: string): { row: number; col: number } {
  const match = /^([A-Z]+)(\d+)$/.exec(name)
  if (!match?.[1]) return { row: 1, col: 1 }
  return { row: Number(match[2]), col: columnNumber(match[1]) }
}
