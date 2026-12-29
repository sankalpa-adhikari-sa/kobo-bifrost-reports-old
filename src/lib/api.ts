// Every question the page asks the Rust side, and how long its answers are kept.
import { Channel, invoke } from "@tauri-apps/api/core"
import { QueryClient, queryOptions } from "@tanstack/react-query"

import type { Answers } from "./bindings/Answers"
import type { Connection } from "./bindings/Connection"
import type { Design } from "./bindings/Design"
import type { FileInfo } from "./bindings/FileInfo"
import type { FormDetail } from "./bindings/FormDetail"
import type { FormInfo } from "./bindings/FormInfo"
import type { Format } from "./bindings/Format"
import type { Preview } from "./bindings/Preview"
import type { Progress } from "./bindings/Progress"
import type { Report } from "./bindings/Report"
import type { ReportInfo } from "./bindings/ReportInfo"
import type { RunResult } from "./bindings/RunResult"
import type { Schedule } from "./bindings/Schedule"
import type { SharedReport } from "./bindings/SharedReport"
import type { SheetDesign } from "./bindings/SheetDesign"
import type { SheetView } from "./bindings/SheetView"
import type { Status } from "./bindings/Status"
import type { TemplateSource } from "./bindings/TemplateSource"

export type Problem = { kind: "notConnected" | "badToken" | "offline" | "template" | "other"; message: string }

/** The error of a command, or anything else thrown, as something to show. */
export function problemOf(error: unknown): Problem {
  if (error && typeof error === "object" && "message" in error) {
    const { message } = error as { message: unknown }
    const kind = "kind" in error ? (error.kind as Problem["kind"]) : "other"
    return { kind, message: String(message) }
  }
  return { kind: "other", message: typeof error === "string" ? error : "Something went wrong. Try again." }
}

type OnProgress = (progress: Progress) => void

function channel(onProgress?: OnProgress) {
  const progress = new Channel<Progress>()
  progress.onmessage = (p) => onProgress?.(p)
  return progress
}

export const api = {
  connect: (server: string, token: string) => invoke<Connection>("connect", { server, token }),
  disconnect: () => invoke<void>("disconnect"),
  openTokenPage: (server: string) => invoke<void>("open_token_page", { server }),
  setOutputFolder: (folder: string) => invoke<void>("set_output_folder", { folder }),
  setBackground: (on: boolean) => invoke<void>("set_background", { on }),
  openOutputFolder: () => invoke<void>("open_output_folder"),
  refreshForms: () => invoke<FormInfo[]>("list_forms", { refresh: true }),
  refreshForm: (uid: string, onProgress?: OnProgress) =>
    invoke<FormDetail>("get_form", { uid, refresh: true, progress: channel(onProgress) }),
  inspectTemplate: (source: TemplateSource) => invoke<SheetView[]>("inspect_template", { source }),
  createReport: (name: string, formUid: string, source: TemplateSource, onProgress?: OnProgress) =>
    invoke<number>("create_report", { name, formUid, source, progress: channel(onProgress) }),
  saveDesign: (id: number, design: Design) => invoke<void>("save_design", { id, design }),
  renameReport: (id: number, name: string) => invoke<void>("rename_report", { id, name }),
  setSchedule: (id: number, schedule: Schedule) => invoke<void>("set_schedule", { id, schedule }),
  replaceTemplate: (id: number, source: TemplateSource) => invoke<void>("replace_template", { id, source }),
  duplicateReport: (id: number) => invoke<number>("duplicate_report", { id }),
  shareReport: (id: number, path: string) => invoke<void>("share_report", { id, path }),
  openShared: (path: string) => invoke<SharedReport>("open_shared", { path }),
  addShared: (path: string, name: string, forms: Record<string, string>, onProgress?: OnProgress) =>
    invoke<number>("add_shared", { path, name, forms, progress: channel(onProgress) }),
  deleteReport: (id: number) => invoke<void>("delete_report", { id }),
  suggestSheet: (id: number, sheet: string) => invoke<SheetDesign>("suggest_sheet", { id, sheet }),
  suggestFormat: (id: number, sheet: string, rows: [number, number], col: number, formUid: string, key: string) =>
    invoke<Format>("suggest_format", { id, sheet, rows, col, formUid, key }),
  runReport: (id: number, saved: boolean, onProgress?: OnProgress) =>
    invoke<RunResult>("run_report", { id, saved, progress: channel(onProgress) }),
  stopRun: () => invoke<void>("stop_run"),
  openFile: (id: number) => invoke<void>("open_file", { id }),
  showFile: (id: number) => invoke<void>("show_file", { id }),
  forgetFile: (id: number) => invoke<void>("forget_file", { id }),
}

export const queries = {
  status: queryOptions({ queryKey: ["status"], queryFn: () => invoke<Status>("status") }),
  /** The forms as last seen; `api.refreshForms` asks KoboToolbox. */
  forms: queryOptions({ queryKey: ["forms"], queryFn: () => invoke<FormInfo[]>("list_forms", { refresh: false }) }),
  form: (uid: string) =>
    queryOptions({
      queryKey: ["form", uid],
      queryFn: () => invoke<FormDetail>("get_form", { uid, refresh: false, progress: channel() }),
    }),
  answers: (uid: string, language: number) =>
    queryOptions({
      queryKey: ["form", uid, "answers", language],
      queryFn: () => invoke<Answers>("get_answers", { uid, language }),
    }),
  reports: queryOptions({ queryKey: ["reports"], queryFn: () => invoke<ReportInfo[]>("list_reports") }),
  report: (id: number) => queryOptions({ queryKey: ["report", id], queryFn: () => invoke<Report>("get_report", { id }) }),
  preview: (id: number, design: Design) =>
    queryOptions({
      queryKey: ["preview", id, design],
      queryFn: () => invoke<Preview>("preview_report", { id, design, progress: channel() }),
      gcTime: 60_000,
    }),
  files: (report: number | null) =>
    queryOptions({ queryKey: ["files", report], queryFn: () => invoke<FileInfo[]>("list_files", { report }) }),
}

export const queryClient = new QueryClient({
  defaultOptions: {
    // Everything comes from this computer and changes only through the app, which says when.
    queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false, networkMode: "always" },
    mutations: { networkMode: "always" },
  },
})

/** After files were made or a form was downloaded. */
export function refreshAfterRun() {
  for (const queryKey of [["files"], ["reports"], ["forms"], ["form"], ["report"], ["preview"]]) {
    void queryClient.invalidateQueries({ queryKey })
  }
}
