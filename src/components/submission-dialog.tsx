// One submission to read through, and to correct for the reports. KoboToolbox is never changed.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery } from "@tanstack/react-query"
import { FileText, PencilLine, Undo2 } from "lucide-react"
import { useCallback, useMemo, useRef, useState } from "react"

import { KindIcon } from "@/components/kind-icon"
import { LinkButton } from "@/components/link-button"
import { Button } from "@/components/ui/button"
import { Checkbox, Input, SearchInput, Switch } from "@/components/ui/controls"
import { Dialog } from "@/components/ui/dialog"
import { ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api, answersChanged, problemOf, queries } from "@/lib/api"
import type { Choice } from "@/lib/bindings/Choice"
import type { Field } from "@/lib/bindings/Field"
import type { OneAnswer } from "@/lib/bindings/OneAnswer"
import type { Submission } from "@/lib/bindings/Submission"
import { moment } from "@/lib/format"
import { labelIn } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

export type Shown = { id: number; /** The question to start at. */ key?: string; /** Start with changing it. */ edit?: boolean; /** What it is called where it was opened. */ who?: string }

const FIXED: readonly Field["kind"][] = ["photo", "media", "location"]

/** `documents`: it has some, on a page of its own. */
export function SubmissionDialog({ uid, shown, language, documents, onClose }: { uid: string; shown: Shown | null; language: number; documents?: boolean; onClose: () => void }) {
  // Kept while the window fades out.
  const last = useRef(shown)
  if (shown) last.current = shown
  const id = last.current?.id ?? 0
  const { data } = useQuery({ ...queries.submission(uid, id, language), enabled: !!shown })
  return (
    <Dialog
      wide
      open={!!shown}
      onClose={onClose}
      title={last.current?.who ?? data?.who ?? "…"}
      description={data && `Sent ${moment(data.submitted)}. Corrections count for your reports on this computer. KoboToolbox stays as it is.`}
      footer={
        documents &&
        data &&
        !data.leftOut && (
          <LinkButton to="/forms/$uid/$id" params={{ uid, id }} icon={FileText}>
            Open its documents
          </LinkButton>
        )
      }
    >
      {last.current && <SubmissionAnswers key={`${id}-${last.current.key}`} uid={uid} id={id} language={language} start={last.current} />}
    </Dialog>
  )
}

/** All answers of a submission, to read and to correct. `short`: scrolls by itself between other things. */
export function SubmissionAnswers({ uid, id, language, start = null, short }: { uid: string; id: number; language: number; start?: Shown | null; short?: boolean }) {
  const submission = useQuery(queries.submission(uid, id, language))
  const form = useQuery(queries.form(uid))
  const leaveOut = useMutation({
    mutationFn: (on: boolean) => api.leaveOut(uid, id, on),
    onSuccess: () => answersChanged(uid),
    onError: (e) => toast.problem(e),
  })
  const { data } = submission
  const error = submission.error ?? form.error
  if (error) return <ProblemNotice error={error} />
  if (!data || !form.data) return <ProgressBar label="Reading the submission…" value={null} />
  return (
    <>
      <div {...stylex.props(styles.leave)}>
        <Switch label="Leave out of every report" help="For one that was sent twice, or only to try the form." checked={data.leftOut} onChange={(on) => leaveOut.mutate(on)} />
      </div>
      <AnswerList uid={uid} submission={data} fields={form.data.schema.fields} language={language} start={start} short={short} />
    </>
  )
}

function AnswerList({ uid, submission, fields, language, start, short }: { uid: string; submission: Submission; fields: Field[]; language: number; start: Shown | null; short?: boolean }) {
  const byKey = useMemo(() => new Map(fields.map((f) => [f.key, f])), [fields])
  const [typed, setTyped] = useState("")
  const [empty, setEmpty] = useState(false)
  const [editing, setEditing] = useState(start?.edit ? (start.key ?? null) : null)
  const first = useCallback((row: HTMLLIElement | null) => row?.scrollIntoView({ block: "center" }), [])
  const words = typed.trim().toLocaleLowerCase()
  const rows = submission.answers.flatMap((answer) => {
    const field = byKey.get(answer.key)
    if (!field) return []
    const label = labelIn(field.labels, language, field.name)
    const seen = empty || answer.text || answer.before !== null || answer.key === start?.key || answer.key === editing
    if (words ? !`${label} ${answer.text}`.toLocaleLowerCase().includes(words) : !seen) return []
    return [{ answer, field, label }]
  })
  const unanswered = submission.answers.filter((a) => !a.text && a.before === null).length
  return (
    <>
      <SearchInput fill label="Find a question or an answer" value={typed} onChange={setTyped} />
      <ul {...stylex.props(styles.list, short && styles.short)}>
        {rows.map(({ answer, field, label }) => (
          <li key={answer.key} ref={answer.key === start?.key ? first : undefined} {...stylex.props(styles.row, answer.key === start?.key && styles.rowOn)}>
            <div {...stylex.props(styles.line)}>
              <KindIcon kind={field.kind} />
              <div {...stylex.props(styles.texts)}>
                <span {...stylex.props(styles.label)}>{label}</span>
                {editing !== answer.key && (
                  <span data-selectable {...stylex.props(styles.answer, !answer.text && styles.none)}>
                    {answer.text || "No answer"}
                  </span>
                )}
                {answer.before !== null && <span {...stylex.props(styles.before)}>Corrected here. KoboToolbox has {answer.before ? `“${answer.before}”` : "no answer"}.</span>}
              </div>
              {editing !== answer.key && !FIXED.includes(field.kind) && (
                <Button size="sm" variant="ghost" icon={PencilLine} aria-label={`Correct “${label}”`} onClick={() => setEditing(answer.key)}>
                  Correct
                </Button>
              )}
            </div>
            {editing === answer.key && <Editor uid={uid} id={submission.id} answer={answer} field={field} label={label} language={language} onDone={() => setEditing(null)} />}
          </li>
        ))}
        {rows.length === 0 && <li {...stylex.props(styles.nothing)}>No question or answer with these words.</li>}
      </ul>
      {!words && unanswered > 0 && <Checkbox label={unanswered === 1 ? "Show the question without an answer" : `Show the ${unanswered} questions without an answer`} checked={empty} onChange={setEmpty} />}
    </>
  )
}

type EditorProps = { uid: string; id: number; answer: OneAnswer; field: Field; label: string; language: number; onDone: () => void }

function Editor({ uid, id, answer, field, label, language, onDone }: EditorProps) {
  const [value, setValue] = useState(() => typedOf(field, answer.raw))
  const save = useMutation({
    mutationFn: (next: string | null) => api.correctAnswer(uid, id, field.key, next),
    onSuccess: async (_, next) => {
      await answersChanged(uid)
      toast.done(next === null ? "The answer of KoboToolbox is used again" : `“${label}” was corrected`)
      onDone()
    },
  })
  const choices = field.kind === "selectOne" || field.kind === "selectMany"
  const type = field.kind === "date" ? "date" : field.kind === "dateTime" ? "datetime-local" : field.kind === "time" ? "time" : "text"
  return (
    <form
      ref={intoSight}
      {...stylex.props(styles.editor)}
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate(value)
      }}
    >
      {choices && field.choices.length > 0 ? (
        <Choices choices={field.choices} many={field.kind === "selectMany"} value={value} onChange={setValue} language={language} />
      ) : (
        <Input aria-label={label} type={type} inputMode={field.kind === "number" ? "decimal" : undefined} value={value} onValueChange={setValue} autoFocus />
      )}
      {save.error && <p role="alert" {...stylex.props(styles.problem)}>{problemOf(save.error).message}</p>}
      <div {...stylex.props(styles.buttons)}>
        {answer.before !== null && (
          <Button size="sm" variant="ghost" icon={Undo2} disabled={save.isPending} onClick={() => save.mutate(null)} style={styles.back}>
            Use the answer of KoboToolbox
          </Button>
        )}
        <Button size="sm" onClick={onDone}>
          Cancel
        </Button>
        <Button type="submit" size="sm" variant="primary" pending={save.isPending}>
          Save
        </Button>
      </div>
    </form>
  )
}

/** An editor opened at the end of the list would be out of sight. */
const intoSight = (editor: HTMLFormElement | null) => editor?.scrollIntoView({ block: "nearest" })

/** More than this and people look for theirs by typing. */
const FEW = 12
const SHOWN = 40

function Choices({ choices, many, value, onChange, language }: { choices: Choice[]; many: boolean; value: string; onChange: (value: string) => void; language: number }) {
  const [typed, setTyped] = useState("")
  const picked = value.split(/\s+/).filter(Boolean)
  const words = typed.trim().toLocaleLowerCase()
  const named = choices.map((c) => ({ code: c.name, label: labelIn(c.labels, language, c.name) }))
  const found = named.filter((c) => !words || `${c.label} ${c.code}`.toLocaleLowerCase().includes(words))
  // The picked ones first, so they are in sight.
  const sorted = choices.length > FEW ? [...found.filter((c) => picked.includes(c.code)), ...found.filter((c) => !picked.includes(c.code))] : found
  const toggle = (code: string, on: boolean) => {
    if (!many) return onChange(on ? code : "")
    // In the order of the form, as KoboToolbox keeps them.
    onChange(choices.flatMap((c) => ((c.name === code ? on : picked.includes(c.name)) ? [c.name] : [])).join(" "))
  }
  return (
    <div {...stylex.props(styles.choices)}>
      {choices.length > FEW && <SearchInput fill label="Find an answer" value={typed} onChange={setTyped} />}
      <div {...stylex.props(styles.choiceList)}>
        {sorted.slice(0, SHOWN).map((c) => (
          <Checkbox key={c.code} label={c.label} checked={picked.includes(c.code)} onChange={(on) => toggle(c.code, on)} />
        ))}
      </div>
      {sorted.length > SHOWN && <span {...stylex.props(styles.before)}>{sorted.length - SHOWN} more. Type a few letters to find one.</span>}
    </div>
  )
}

/** An answer as its field on the page wants it: `2026-12-29T10:30:00.000+05:45` is too much for one. */
function typedOf(field: Field, raw: string): string {
  if (field.kind === "date") return raw.slice(0, 10)
  if (field.kind === "dateTime") return raw.slice(0, 16)
  if (field.kind === "time") return raw.slice(0, 5)
  return raw
}

const styles = stylex.create({
  leave: { paddingBlock: space[2.5], paddingInline: space[3], borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg },
  list: { flexShrink: 1, minHeight: 160, overflowY: "auto", borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg },
  short: { maxHeight: 420 },
  row: { paddingBlock: space[2], paddingInline: space[3], borderTopWidth: { default: 1, ":first-child": 0 }, borderTopStyle: "solid", borderTopColor: colors.border },
  rowOn: { backgroundColor: `color-mix(in oklch, ${colors.primary} 7%, transparent)` },
  line: { display: "flex", alignItems: "center", gap: space[3] },
  texts: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0 },
  label: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  answer: { fontSize: font.ui, lineHeight: 1.5, overflowWrap: "anywhere", whiteSpace: "pre-wrap" },
  none: { color: colors.mutedForeground },
  before: { fontSize: font.xs, lineHeight: 1.5, color: colors.warnForeground, overflowWrap: "anywhere" },
  nothing: { padding: space[4], textAlign: "center", fontSize: font.ui, color: colors.mutedForeground },
  editor: { display: "flex", flexDirection: "column", gap: space[2], scrollMarginBlock: 9, paddingTop: space[2], paddingInlineStart: 26 },
  buttons: { display: "flex", flexWrap: "wrap", justifyContent: "flex-end", gap: space[2] },
  back: { marginInlineEnd: "auto" },
  problem: { fontSize: font.xs, color: colors.destructive },
  choices: { display: "flex", flexDirection: "column", gap: space[2] },
  choiceList: { display: "flex", flexDirection: "column", gap: space[2], maxHeight: 190, overflowY: "auto", padding: space[1] },
})
