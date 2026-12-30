// "Create file", from anywhere: what is happening, then the files.
import * as stylex from "@stylexjs/stylex"
import { listen } from "@tauri-apps/api/event"
import { useNavigate } from "@tanstack/react-router"
import { FolderOpen, ListChecks } from "lucide-react"
import type { ReactNode } from "react"
import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react"

import { fileKind, isWordFile } from "@/components/file-kind"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api, problemOf, refreshAfterRun } from "@/lib/api"
import type { FileInfo } from "@/lib/bindings/FileInfo"
import type { Progress } from "@/lib/bindings/Progress"
import type { RunResult } from "@/lib/bindings/RunResult"
import type { Scheduled } from "@/lib/bindings/Scheduled"
import { plural } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

type Report = { id: number; name: string; word: boolean; /** People write something into its files themselves. */ asks: boolean }
/** `saved`: from the answers downloaded last time. `checked`: the same, and someone saw what looks odd. */
type How = "saved" | "checked"
/** Something that makes files. */
export type Job = {
  name: string
  /** What one of its files is called: "Excel file". */
  noun: string
  make: (how: How | undefined, onProgress: (progress: Progress) => void) => Promise<RunResult>
  /** The report whose answers can be looked at, when some look odd. */
  report?: number
}
type State = { job: Job; how?: How; progress?: Progress; result?: RunResult; error?: unknown }

const RunContext = createContext<(job: Job, how?: How) => void>(() => {})

/** Starts a job and shows how it goes. */
export const useMake = () => useContext(RunContext)

/** Starts making a report's files. It first asks what only people know; `written`: they were asked. */
export function useRun() {
  const make = useMake()
  const navigate = useNavigate()
  return useCallback(
    (report: Report, how?: How | "written") => {
      if (report.asks && !how) return void navigate({ to: "/reports/$id/write", params: { id: report.id } })
      const { id, name, word } = report
      make({ name, noun: `${fileKind(word).name} file`, report: id, make: (how, onProgress) => api.runReport(id, { saved: !!how, checked: how === "checked" }, onProgress) }, how === "written" ? undefined : how)
    },
    [make, navigate],
  )
}

export function RunProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<State | null>(null)
  const turn = useRef(0)

  const start = useCallback((job: Job, how?: How) => {
    const mine = ++turn.current
    const update = (next: Omit<State, "job" | "how">) => mine === turn.current && setState({ job, how, ...next })
    update({})
    job
      .make(how, (progress) => update({ progress }))
      .then((result) => update({ result }))
      .catch((error: unknown) => update({ error }))
      .finally(refreshAfterRun)
  }, [])

  useEffect(() => {
    const stop = listen<Scheduled>("scheduled", ({ payload: { reportName, files, problem } }) => {
      refreshAfterRun()
      const [file] = files
      if (problem) toast.problem(problem, `“${reportName}” was not created`)
      else if (file) {
        toast.done(`“${reportName}” is ready`, {
          description: files.length === 1 ? file.name : plural(files.length, "file"),
          action: { label: files.length === 1 ? "Open" : "Show files", onClick: () => (files.length === 1 ? open(file.id) : reveal(file.id)) },
          timeout: 20_000,
        })
      }
    })
    return () => void stop.then((f) => f())
  }, [])

  const running = !!state && !state.result && !state.error
  return (
    <RunContext value={start}>
      {children}
      <RunDialog state={state} running={running} onClose={() => setState(null)} onStart={start} />
    </RunContext>
  )
}

const open = (id: number) => api.openFile(id).catch(toast.problem)
const iconOf = (file: FileInfo) => fileKind(isWordFile(file.name)).icon
const reveal = (id: number) => api.showFile(id).catch(toast.problem)

function RunDialog({
  state,
  running,
  onClose,
  onStart,
}: {
  state: State | null
  running: boolean
  onClose: () => void
  onStart: (job: Job, how?: How) => void
}) {
  const navigate = useNavigate()
  // Kept while the dialog fades out.
  const last = useRef(state)
  if (state) last.current = state
  const shown = last.current
  if (!shown) return null
  const { job, how, progress, result, error } = shown
  const files = result?.files ?? []
  const [first] = files
  const toCheck = result?.toCheck ?? 0
  const { report } = job

  const title = running
    ? `Creating “${job.name}”`
    : error
      ? `The ${job.noun} was not created`
      : toCheck > 0
        ? "Some answers look odd"
        : files.length === 0
        ? "There is nothing to write"
        : files.length === 1
          ? `The ${job.noun} is ready`
          : `${plural(files.length, job.noun)} are ready`

  return (
    <Dialog
      open={!!state}
      onClose={onClose}
      busy={running}
      title={title}
      footer={
        error ? (
          <>
            {problemOf(error).kind === "offline" && <Button onClick={() => onStart(job, "saved")}>Use saved answers</Button>}
            <Button variant="primary" onClick={() => onStart(job, how)}>
              Try again
            </Button>
          </>
        ) : toCheck > 0 && report !== undefined ? (
          <>
            <Button onClick={() => onStart(job, "checked")}>Create anyway</Button>
            <Button
              variant="primary"
              icon={ListChecks}
              onClick={() => {
                onClose()
                void navigate({ to: "/reports/$id/check", params: { id: report } })
              }}
            >
              Look at them
            </Button>
          </>
        ) : first ? (
          <>
            <Button icon={FolderOpen} onClick={() => reveal(first.id)}>
              Show in folder
            </Button>
            {files.length === 1 && (
              <Button variant="primary" icon={iconOf(first)} onClick={() => open(first.id)}>
                Open
              </Button>
            )}
          </>
        ) : running ? (
          (progress?.writing || progress?.photos) && progress.total > 1 && <StopButton key={job.name} />
        ) : (
          <Button onClick={onClose}>Close</Button>
        )
      }
    >
      {running && <ProgressBar label={!progress && how ? "Reading the saved answers…" : doing(progress)} value={share(progress)} />}
      {!!error && <ProblemNotice error={error} />}
      {problemOf(error).kind === "offline" && (
        <p {...stylex.props(styles.text)}>You can also make the file from the answers that were downloaded last time.</p>
      )}
      {toCheck > 0 && (
        <p {...stylex.props(styles.text)}>
          {toCheck === 1 ? "There is 1 thing" : `There are ${toCheck.toLocaleString("en")} things`} you may want to look at first, such as a missing answer or a number much larger than the others. No file was made yet.
        </p>
      )}
      {result && toCheck === 0 && files.length === 0 && (
        <p {...stylex.props(styles.text)}>
          {result.outcome.total === 0
            ? "This form has no submissions yet."
            : `None of the ${plural(result.outcome.total, "submission")} matches the conditions of this report.`}
        </p>
      )}
      {files.length > 0 && result && (
        <>
          <ul {...stylex.props(styles.files)}>
            {files.slice(0, 100).map((f) => {
              const Icon = iconOf(f)
              return (
              <li key={f.id} {...stylex.props(styles.file)}>
                <Icon size={18} aria-hidden {...stylex.props(styles.icon)} />
                <span {...stylex.props(styles.name)}>
                  {f.name}
                  {report !== undefined && <span {...stylex.props(styles.count)}>{plural(f.submissions, "submission")}</span>}
                </span>
                {files.length > 1 && (
                  <Button size="sm" variant="ghost" onClick={() => open(f.id)}>
                    Open
                  </Button>
                )}
              </li>
              )
            })}
          </ul>
          <p {...stylex.props(styles.path)}>Saved in {first?.folder}</p>
        </>
      )}
      {result && result.outcome.warnings.length > 0 && (
        <Notice tone="warn">
          {result.outcome.warnings.map((w) => (
            <p key={w}>{w}</p>
          ))}
        </Notice>
      )}
    </Dialog>
  )
}

function StopButton() {
  const [stopping, setStopping] = useState(false)
  return (
    <Button
      pending={stopping}
      onClick={() => {
        setStopping(true)
        void api.stopRun()
      }}
    >
      Stop
    </Button>
  )
}

export function doing(progress: Progress | undefined): string {
  if (!progress) return "Connecting to KoboToolbox…"
  const { writing, photos, formName, done, total } = progress
  const count = (n: number) => n.toLocaleString("en")
  if (writing) return total > 1 ? `Writing the files: ${count(done)} of ${count(total)}` : "Writing the file…"
  if (photos) return total > 0 ? `Downloading the photos: ${count(done)} of ${count(total)}` : "Downloading the photos…"
  if (total === 0) return `Reading “${formName}”…`
  return `Downloading “${formName}”: ${count(done)} of ${count(total)}`
}

/** How far it is, in percent; null while that is not known. */
export const share = (progress: Progress | undefined) => (progress && progress.total > 1 ? (progress.done / progress.total) * 100 : null)

const styles = stylex.create({
  text: { fontSize: font.ui, lineHeight: 1.6, color: colors.mutedForeground },
  files: {
    display: "flex",
    flexDirection: "column",
    maxHeight: 280,
    overflowY: "auto",
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: colors.border,
    borderRadius: radius.lg,
  },
  file: { display: "flex", alignItems: "center", gap: space[3], paddingInline: space[3], paddingBlock: space[2] },
  icon: { flexShrink: 0, color: colors.primary },
  name: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, fontSize: font.ui, fontWeight: 500, overflowWrap: "anywhere" },
  count: { fontSize: font.xs, fontWeight: 400, color: colors.mutedForeground },
  path: { fontSize: font.xs, color: colors.mutedForeground, overflowWrap: "anywhere" },
})
