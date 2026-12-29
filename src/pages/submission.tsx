// One submission: its answers, what only the office knows about it, written once, and all of its documents.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { Ban, FileText, FolderOpen } from "lucide-react"
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react"

import { useClaude } from "@/components/claude"
import { fileKind } from "@/components/file-kind"
import { FilesTable } from "@/components/files-table"
import { FindingRow } from "@/components/finding-row"
import { useMake } from "@/components/run"
import { type Shown, SubmissionAnswers, SubmissionDialog } from "@/components/submission-dialog"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/controls"
import { Notice, Pill, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { Page, Panel, panelStyles } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { answersChanged, api, problemOf, queries, queryClient, readAfter } from "@/lib/api"
import type { DocumentTexts } from "@/lib/bindings/DocumentTexts"
import type { FileInfo } from "@/lib/bindings/FileInfo"
import type { Person } from "@/lib/bindings/Person"
import type { PersonAsk } from "@/lib/bindings/PersonAsk"
import type { PersonDocument } from "@/lib/bindings/PersonDocument"
import type { PersonTexts } from "@/lib/bindings/PersonTexts"
import { moment, plural } from "@/lib/format"
import { changeDocument, changeShared, documentTexts, sharedTexts } from "@/lib/person"
import { colors, font, space } from "@/styles/tokens.stylex"

import { kinds } from "./check"
import { DraftContext } from "./draft"
import { ReadPapers } from "./read-papers"
import { AskField, AskFields, type ChangeTexts, isOpen } from "./write-fields"

const route = getRouteApi("/forms/$uid/$id")

export function SubmissionPage() {
  const { uid, id } = route.useParams()
  const person = useQuery(queries.person(uid, id))
  // Stays open when it takes the submission out of the reports.
  const [shown, setShown] = useState<Shown | null>(null)
  const { error, data } = person
  const leftOut = problemOf(error).kind === "leftOut"
  const useAgain = useMutation({ mutationFn: () => api.leaveOut(uid, id, false), onSuccess: () => answersChanged(uid), onError: (e) => toast.problem(e) })
  return (
    <>
      {data && !error ? (
        <Loaded key={`${uid}-${id}`} uid={uid} id={id} person={data} onShow={setShown} />
      ) : (
        <Page title={!error ? "…" : leftOut ? "Not in your reports" : "This submission cannot be opened"}>
          {!error ? (
            <ProgressBar label="Reading the answers…" value={null} />
          ) : leftOut ? (
            <Notice
              action={
                <Button disabled={useAgain.isPending} onClick={() => useAgain.mutate()}>
                  Use it again
                </Button>
              }
            >
              {problemOf(error).message}
            </Notice>
          ) : (
            <ProblemNotice error={error} action={<Button onClick={() => void person.refetch()}>Try again</Button>} />
          )}
        </Page>
      )}
      <SubmissionDialog uid={uid} shown={shown} language={data?.language ?? 0} onClose={() => setShown(null)} />
    </>
  )
}

/** What is written, saved by itself a moment after the last change. */
function useTexts(uid: string, id: number, saved: PersonTexts) {
  const [texts, setTexts] = useState(saved)
  const written = useRef(saved)
  const latest = useRef(texts)
  latest.current = texts
  const waiting = useRef<Promise<void>>(Promise.resolve())
  const flush = useCallback(() => {
    const next = latest.current
    if (next === written.current) return waiting.current
    written.current = next
    waiting.current = waiting.current
      .then(() => api.savePerson(uid, id, next))
      // The reports show the same texts on their own pages.
      .then(() => queryClient.removeQueries({ queryKey: ["report"] }))
      .catch((error) => toast.problem(error, "Your last change was not saved"))
    readAfter(waiting.current)
    return waiting.current
  }, [uid, id])
  useEffect(() => {
    const timer = setTimeout(() => void flush(), 400)
    return () => clearTimeout(timer)
  }, [texts, flush])
  // Leaving the page within that moment.
  useEffect(() => () => void flush(), [flush])
  return { texts, setTexts, flush }
}

function Loaded({ uid, id, person, onShow }: { uid: string; id: number; person: Person; onShow: (shown: Shown) => void }) {
  const client = useQueryClient()
  const make = useMake()
  const { texts, setTexts, flush } = useTexts(uid, id, person.texts)
  // What is there already is made again only when someone says so.
  const [picked, setPicked] = useState<Record<number, boolean>>({})
  const isOn = (d: PersonDocument) => d.stage !== "notFor" && (picked[d.report] ?? d.stage === "toMake")
  const chosen = person.documents.filter(isOn)

  const accept = useMutation({
    mutationFn: ({ mark, on }: { mark: string; on: boolean }) => api.acceptFindings(person.documents[0]?.report ?? 0, [mark], on),
    onSuccess: (_, { mark, on }) => {
      void client.invalidateQueries({ queryKey: ["person"] })
      void client.invalidateQueries({ queryKey: ["check"] })
      if (on) toast.done("It is not shown again", { description: "Only when the answer changes.", action: { label: "Undo", onClick: () => accept.mutate({ mark, on: false }) } })
    },
    onError: (e) => toast.problem(e),
  })

  // What only one document needs is asked under that document.
  const { own, office, single } = useMemo(() => {
    const several = person.asks.filter((a) => a.documents.length > 1)
    return { own: several.filter((a) => !a.office), office: several.filter((a) => a.office), single: person.asks.filter((a) => a.documents.length === 1) }
  }, [person.asks])
  const open =
    person.asks.filter((a) => chosen.some((d) => a.documents.includes(d.report)) && isOpen(a.ask, sharedTexts(texts, a))).length +
    chosen.reduce((n, d) => n + d.asks.filter((a) => isOpen(a, documentTexts(texts, d.report))).length, 0)

  const words = person.documents.filter((d) => d.word && d.stage !== "notFor")
  const noteOf = (a: PersonAsk) =>
    a.documents.length === words.length
      ? "In all documents"
      : `In ${words
          .filter((d) => a.documents.includes(d.report))
          .map((d) => d.name)
          .join(", ")}`
  const field = (a: PersonAsk) => (
    <AskField
      key={a.ask.path}
      ask={a.ask}
      report={a.documents[0] ?? 0}
      word={sharedTexts(texts, a)}
      change={(change) => setTexts((t) => changeShared(t, a, change))}
      note={a.documents.length > 1 ? noteOf(a) : undefined}
    />
  )

  const claude = useClaude()
  // A draft is written from what is saved.
  const forDraft = claude ? () => flush().then(() => ({ design: null, person: id })) : null
  const create = async () => {
    // What was filled in from others belongs to this one from now on.
    await flush()
    make({
      name: person.who,
      noun: "document",
      make: (_, onProgress) => api.makeDocuments(uid, id, chosen.map((d) => d.report), onProgress),
    })
    setPicked({})
  }

  // The newest file of each document is opened from its own row.
  const latest = new Map<number, FileInfo>()
  for (const f of person.files) if (f.reportId && !f.missing && !latest.has(f.reportId)) latest.set(f.reportId, f)
  const earlier = person.files.filter((f) => latest.get(f.reportId ?? 0) !== f)
  const made = person.documents.filter((d) => d.stage === "made").length
  const all = person.documents.filter((d) => d.stage !== "notFor").length
  return (
    <Page
      title={person.who}
      state={all > 0 && <Pill tone={made === all ? "good" : "idle"}>{`${made} of ${plural(all, "document")} made`}</Pill>}
      description={[person.about, `sent ${moment(person.submitted)}`].filter(Boolean).join(" · ")}
      actions={claude && words.length > 0 && <ReadPapers person={person} texts={texts} onUse={setTexts} />}
    >
      {person.findings.length > 0 && (
        <Panel title="Look at this first" about="These answers may be mistakes.">
          <ul>
            {person.findings.map((f) => (
              <FindingRow
                key={f.mark}
                nameless
                finding={f}
                title={kinds[f.kind].title}
                busy={accept.isPending}
                onShow={() => onShow({ id, who: person.who, key: f.key || undefined, edit: f.correctable })}
                onFine={() => accept.mutate({ mark: f.mark, on: true })}
              />
            ))}
          </ul>
        </Panel>
      )}

      <DraftContext value={forDraft}>
        {own.length > 0 && (
          <Panel title="For several documents" about="Write it once, and it is in all of them.">
            <AskFields>{own.map(field)}</AskFields>
          </Panel>
        )}
        {office.length > 0 && (
          <Panel title="Mostly the same for every submission" about="Filled in as you wrote it the last time.">
            <AskFields>{office.map(field)}</AskFields>
          </Panel>
        )}

        <Panel title="Documents" about="Choose which ones to make now.">
          {person.documents.map((d) => (
            <Document
              key={d.report}
              document={d}
              file={latest.get(d.report)}
              on={isOn(d)}
              onPick={(on) => setPicked((p) => ({ ...p, [d.report]: on }))}
              texts={documentTexts(texts, d.report)}
              onChange={(change) => setTexts((t) => changeDocument(t, d.report, change))}
            >
              {single.filter((a) => a.documents[0] === d.report).map(field)}
            </Document>
          ))}
        </Panel>
      </DraftContext>

      <Panel title="Answers" about="Corrections count for your reports on this computer. KoboToolbox stays as it is.">
        <div {...stylex.props(panelStyles.body)}>
          <SubmissionAnswers uid={uid} id={id} language={person.language} short />
        </div>
      </Panel>

      {earlier.length > 0 && <FilesTable of="submission" title="Earlier files" files={earlier} />}

      <div {...stylex.props(styles.end)}>
        <p {...stylex.props(styles.quiet)}>
          {chosen.length === 0
            ? "All documents are made. Tick one to make it again."
            : open > 0
              ? `${plural(open, "field")} ${open === 1 ? "is" : "are"} empty. They stay marked in the file, so you can also finish it in Word.`
              : "Everything is written."}
        </p>
        <Button variant="primary" size="lg" icon={FileText} disabled={chosen.length === 0} onClick={() => void create()}>
          {chosen.length > 0 ? `Create ${plural(chosen.length, "document")}` : "Create documents"}
        </Button>
      </div>
    </Page>
  )
}

type DocumentProps = { document: PersonDocument; file?: FileInfo; on: boolean; onPick: (on: boolean) => void; texts: DocumentTexts; onChange: ChangeTexts; /** Fields that only this document needs, besides its own date and number. */ children: ReactNode[] }

function Document({ document: d, file, on, onPick, texts, onChange, children }: DocumentProps) {
  const { icon: Icon } = fileKind(d.word)
  if (d.stage === "notFor") {
    return (
      <div {...stylex.props(styles.document, styles.line)}>
        <Ban size={16} aria-hidden {...stylex.props(styles.none)} />
        <span {...stylex.props(styles.name, styles.quiet)}>{d.name}</span>
        <span {...stylex.props(styles.quiet)}>Not for this submission: the conditions of the report leave it out.</span>
      </div>
    )
  }
  return (
    <div {...stylex.props(styles.document)}>
      <div {...stylex.props(styles.line)}>
        <div {...stylex.props(styles.name)}>
          <Checkbox label={d.name} checked={on} onChange={onPick} />
        </div>
        {file && <span {...stylex.props(styles.quiet)}>Made {moment(file.createdAt)}</span>}
        {file ? (
          <>
            <Button size="sm" variant="ghost" icon={FolderOpen} aria-label={`Show “${d.name}” in its folder`} onClick={() => api.showFile(file.id).catch(toast.problem)}>
              Show in folder
            </Button>
            <Button size="sm" icon={Icon} aria-label={`Open “${d.name}”`} onClick={() => api.openFile(file.id).catch(toast.problem)}>
              Open
            </Button>
          </>
        ) : (
          <Pill>To make</Pill>
        )}
      </div>
      {on && d.asks.length + children.length > 0 && (
        <AskFields under>
          {d.asks.map((a) => (
            <AskField key={a.path} ask={a} report={d.report} word={texts} change={onChange} />
          ))}
          {children}
        </AskFields>
      )}
    </div>
  )
}

const styles = stylex.create({
  quiet: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  document: { borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  line: { display: "flex", flexWrap: "wrap", alignItems: "center", columnGap: space[3], rowGap: space[1.5], minHeight: 50, paddingBlock: space[2.5], paddingInline: space[4] },
  name: { flexGrow: 1, minWidth: 200, fontSize: font.sm, fontWeight: 500, overflowWrap: "anywhere" },
  none: { flexShrink: 0, color: colors.mutedForeground },
  end: {
    position: "sticky",
    bottom: 0,
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    justifyContent: "space-between",
    gap: space[3],
    marginTop: "auto",
    marginInline: -32,
    marginBottom: -40,
    paddingInline: space[8],
    paddingBlock: space[3.5],
    borderTopWidth: 1,
    borderTopStyle: "solid",
    borderTopColor: colors.border,
    backgroundColor: colors.background,
  },
})
