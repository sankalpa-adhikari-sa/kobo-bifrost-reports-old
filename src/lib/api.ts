// Every question the page asks the Rust side, and how long its answers are kept.
import { Channel, invoke } from "@tauri-apps/api/core"
import { QueryClient, queryOptions } from "@tanstack/react-query"

import type { Answers } from "./bindings/Answers"
import type { Asked } from "./bindings/Asked"
import type { BackupInfo } from "./bindings/BackupInfo"
import type { Checked } from "./bindings/Checked"
import type { ClaudeKey } from "./bindings/ClaudeKey"
import type { Connection } from "./bindings/Connection"
import type { Design } from "./bindings/Design"
import type { Drafted } from "./bindings/Drafted"
import type { DraftWish } from "./bindings/DraftWish"
import type { FileInfo } from "./bindings/FileInfo"
import type { FormDetail } from "./bindings/FormDetail"
import type { FormInfo } from "./bindings/FormInfo"
import type { Format } from "./bindings/Format"
import type { FoundField } from "./bindings/FoundField"
import type { NewBlank } from "./bindings/NewBlank"
import type { People } from "./bindings/People"
import type { Person } from "./bindings/Person"
import type { PersonTexts } from "./bindings/PersonTexts"
import type { Preview } from "./bindings/Preview"
import type { Progress } from "./bindings/Progress"
import type { Proposals } from "./bindings/Proposals"
import type { Report } from "./bindings/Report"
import type { ReportInfo } from "./bindings/ReportInfo"
import type { RunResult } from "./bindings/RunResult"
import type { Schedule } from "./bindings/Schedule"
import type { SharedReport } from "./bindings/SharedReport"
import type { SheetDesign } from "./bindings/SheetDesign"
import type { Sheets } from "./bindings/Sheets"
import type { Status } from "./bindings/Status"
import type { Submission } from "./bindings/Submission"
import type { TemplateSource } from "./bindings/TemplateSource"
import type { WantedField } from "./bindings/WantedField"
import { columnsKey } from "./design"

export type Problem = { kind: "notConnected" | "badToken" | "offline" | "template" | "leftOut" | "noKey" | "badKey" | "noBlanks" | "other"; message: string }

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

/** Saving that is still going on. What is read next must have it in it. */
let saving: Promise<unknown> = Promise.resolve()

/** Call it before the page is left, not when the saving starts. */
export function readAfter(save: Promise<unknown>) {
  saving = Promise.allSettled([saving, save])
}

const afterSaving = <T>(read: () => Promise<T>) => saving.then(read)

export const api = {
  connect: (server: string, token: string) => invoke<Connection>("connect", { server, token }),
  disconnect: () => invoke<void>("disconnect"),
  openTokenPage: (server: string) => invoke<void>("open_token_page", { server }),
  setOutputFolder: (folder: string) => invoke<void>("set_output_folder", { folder }),
  setNepal: (on: boolean) => invoke<void>("set_nepal", { on }),
  setBackground: (on: boolean) => invoke<void>("set_background", { on }),
  openOutputFolder: () => invoke<void>("open_output_folder"),
  refreshForms: () => invoke<FormInfo[]>("list_forms", { refresh: true }),
  refreshForm: (uid: string, onProgress?: OnProgress) =>
    invoke<FormDetail>("get_form", { uid, refresh: true, progress: channel(onProgress) }),
  /** Fails, with the reason, for a file that cannot be used. */
  inspectTemplate: (source: TemplateSource) => invoke<void>("inspect_template", { source }),
  createReport: (name: string, formUid: string, source: TemplateSource, onProgress?: OnProgress) =>
    invoke<number>("create_report", { name, formUid, source, progress: channel(onProgress) }),
  saveDesign: (id: number, design: Design) => invoke<void>("save_design", { id, design }),
  renameReport: (id: number, name: string) => invoke<void>("rename_report", { id, name }),
  setSchedule: (id: number, schedule: Schedule) => invoke<void>("set_schedule", { id, schedule }),
  /** The design it has then: the fields of an Excel file are those of the new one. */
  replaceTemplate: (id: number, source: TemplateSource) => invoke<Design>("replace_template", { id, source }),
  /** The design with the fields that an Excel file has in these marks. `cell`: only those of one cell, by its sheet and address. */
  findFields: (id: number, design: Design, marks: [string, string], cell: [string, string] | null = null) => invoke<Design>("find_fields", { id, design, marks, cell }),
  duplicateReport: (id: number) => invoke<number>("duplicate_report", { id }),
  shareReport: (id: number, path: string) => invoke<void>("share_report", { id, path }),
  openShared: (path: string) => invoke<SharedReport>("open_shared", { path }),
  addShared: (path: string, name: string, forms: Record<string, string>, onProgress?: OnProgress) =>
    invoke<number>("add_shared", { path, name, forms, progress: channel(onProgress) }),
  deleteReport: (id: number) => invoke<void>("delete_report", { id }),
  /** `row`: only the list that starts there. */
  suggestSheet: (id: number, sheet: string, row: number | null = null) => invoke<SheetDesign>("suggest_sheet", { id, sheet, row }),
  /** A list that grows to the right. `row`: any of its rows. `col`: where its entries start; else beside the titles. */
  suggestAcross: (id: number, sheet: string, row: number, col: number | null) => invoke<SheetDesign>("suggest_across", { id, sheet, row, col }),
  /** Going by the old entries in these rows and columns. */
  suggestFormat: (id: number, sheet: string, rows: [number, number], cols: [number, number], formUid: string, key: string) =>
    invoke<Format>("suggest_format", { id, sheet, rows, cols, formUid, key }),
  /** `checked`: go on although some answers look odd. */
  runReport: (id: number, how: { saved: boolean; checked: boolean }, onProgress?: OnProgress) =>
    invoke<RunResult>("run_report", { id, ...how, progress: channel(onProgress) }),
  savePerson: (uid: string, id: number, texts: PersonTexts) => invoke<void>("save_person", { uid, id, texts }),
  makeDocuments: (uid: string, id: number, reports: number[], onProgress?: OnProgress) =>
    invoke<RunResult>("make_documents", { uid, id, reports, progress: channel(onProgress) }),
  acceptFindings: (id: number, marks: string[], on: boolean) => invoke<void>("accept_findings", { id, marks, on }),
  /** Null takes a correction back. */
  correctAnswer: (uid: string, id: number, key: string, value: string | null) => invoke<void>("correct_answer", { uid, id, key, value }),
  leaveOut: (uid: string, id: number, on: boolean) => invoke<void>("leave_out", { uid, id, on }),
  saveBackup: (path: string) => invoke<BackupInfo>("save_backup", { path }),
  openBackup: (path: string) => invoke<BackupInfo>("open_backup", { path }),
  restoreBackup: (path: string) => invoke<BackupInfo>("restore_backup", { path }),
  stopRun: () => invoke<void>("stop_run"),
  // Help from Claude (src-tauri/src/core/help.rs). Each of these sends something to it.
  setKey: (key: string) => invoke<ClaudeKey>("set_key", { key }),
  forgetKey: () => invoke<void>("forget_key"),
  openKeyPage: () => invoke<void>("open_key_page"),
  /** Questions for what nothing is set up for yet: the blanks of a Word file, or the columns of a sheet. */
  propose: (id: number, design: Design, sheet: string | null) => invoke<Proposals>("propose", { id, design, sheet }),
  findBlanks: (source: TemplateSource, formUid: string, onProgress?: OnProgress) =>
    invoke<NewBlank[]>("find_blanks", { source, formUid, progress: channel(onProgress) }),
  /** Sends nothing: the file with names in brackets in place of the texts. */
  putBlanks: (source: TemplateSource, blanks: NewBlank[]) => invoke<TemplateSource>("put_blanks", { source, blanks }),
  draft: (wish: DraftWish) => invoke<Drafted>("draft", { wish }),
  readPapers: (files: string[], fields: WantedField[]) => invoke<FoundField[]>("read_papers", { files, fields }),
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
  submission: (uid: string, id: number, language: number) =>
    queryOptions({
      queryKey: ["form", uid, "submission", id, language],
      queryFn: () => invoke<Submission>("get_submission", { uid, id, language }),
    }),
  check: (id: number) => queryOptions({ queryKey: ["check", id], queryFn: () => invoke<Checked>("check_report", { id, progress: channel() }), staleTime: 0 }),
  reports: queryOptions({ queryKey: ["reports"], queryFn: () => invoke<ReportInfo[]>("list_reports") }),
  report: (id: number) => queryOptions({ queryKey: ["report", id], queryFn: () => afterSaving(() => invoke<Report>("get_report", { id })) }),
  /** The sheets of its file with the columns that a design adds to them. */
  sheets: (id: number, design: Design) =>
    queryOptions({ queryKey: ["report", id, "sheets", columnsKey(design)], queryFn: () => invoke<Sheets>("get_sheets", { id, design }), gcTime: 3_600_000 }),
  /** A design with all the fields that its Excel file has in marks, also those nothing was made of. */
  fields: (id: number, design: Design) => {
    const key = JSON.stringify([design.blanks.marks, design.sheets.map((s) => [s.name, s.added, s.lists, Object.keys(s.cells)])])
    return queryOptions({ queryKey: ["report", id, "fields", key], queryFn: () => api.findFields(id, design, design.blanks.marks) })
  },
  people: (uid: string) => queryOptions({ queryKey: ["people", uid], queryFn: () => afterSaving(() => invoke<People>("get_people", { uid, progress: channel() })) }),
  /** Never one from before: what is written elsewhere would be lost when it is saved again. */
  person: (uid: string, id: number) =>
    queryOptions({ queryKey: ["person", uid, id], queryFn: () => afterSaving(() => invoke<Person>("get_person", { uid, id, progress: channel() })), gcTime: 0 }),
  preview: (id: number, design: Design) =>
    queryOptions({
      queryKey: ["preview", id, design],
      queryFn: () => invoke<Preview>("preview_report", { id, design, progress: channel() }),
      gcTime: 60_000,
    }),
  /** What only a person can write into a Word file. `refresh`: get new submissions first. */
  asks: (id: number, design: Design, visit: number, refresh: () => boolean, onProgress: OnProgress) =>
    queryOptions({
      queryKey: ["asks", id, visit, design],
      queryFn: () => invoke<Asked>("get_asks", { id, design, refresh: refresh(), progress: channel(onProgress) }),
      gcTime: 60_000,
    }),
  /** A small copy of a photo, as an address; null when it is no longer there. */
  photo: (id: number, photo: string) => queryOptions({ queryKey: ["photo", photo], queryFn: () => invoke<string | null>("get_photo", { id, photo }), gcTime: 300_000 }),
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

/** After answers were corrected or downloaded: everything that shows them. */
export async function answersChanged(uid: string) {
  const all = [["form", uid], ["forms"], ["check"], ["preview"], ["asks"], ["people", uid], ["person", uid]].map((queryKey) => queryClient.invalidateQueries({ queryKey }))
  await Promise.all(all)
}

/** After files were made or a form was downloaded. */
export function refreshAfterRun() {
  for (const queryKey of [["files"], ["reports"], ["forms"], ["form"], ["report"], ["preview"], ["check"], ["asks"], ["people"], ["person"]]) {
    void queryClient.invalidateQueries({ queryKey })
  }
}
