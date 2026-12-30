// What concerns the whole file: how many are made, their names, and other forms.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { PencilLine, Plus, Search, Trash2 } from "lucide-react"
import type { ReactNode } from "react"
import { useCallback, useState } from "react"

import { fileKind } from "@/components/file-kind"
import { useForms } from "@/components/form-list"
import { LinkButton } from "@/components/link-button"
import { QuestionPicker } from "@/components/question-picker"
import { doing } from "@/components/run"
import { chooseTemplate, type Template } from "@/components/template-drop"
import { Button } from "@/components/ui/button"
import { Field, Input, Select } from "@/components/ui/controls"
import { Dialog } from "@/components/ui/dialog"
import { ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { Link } from "@/lib/bindings/Link"
import type { Progress } from "@/lib/bindings/Progress"
import type { Split } from "@/lib/bindings/Split"
import { blankPart, freeName, nextLinkId, removeLink, renameField, sheetFields, splitAs, splitBy, textPart } from "@/lib/design"
import { plural } from "@/lib/format"
import { catalogOf, groupsOf, type Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { useEditor } from "./context"
import { PartsEditor } from "./parts-editor"

export function FilePanel() {
  const { design, change, catalog, languages, report } = useEditor()
  const client = useQueryClient()
  const [linking, setLinking] = useState(false)
  const own = useCallback((q: Question) => !q.field.repeat, [])
  const { split } = design
  const { word } = report.info
  const { name: kind, icon } = fileKind(word)
  const setSplit = (kind: Split["kind"]) => {
    const names = [...catalog.byKey.values()].filter((q) => q.field.kind === "text" && !q.field.repeat && !q.field.name.startsWith("_")).map((q) => q.key)
    change((d) => splitAs(d, kind, new Set(names)))
  }
  const replace = useMutation({
    mutationFn: async (template: Template) => {
      const design = await api.replaceTemplate(report.info.id, template.source)
      return { name: template.name, design }
    },
    onSuccess: async ({ name, design }) => {
      // The fields of an Excel file are those of the new one.
      if (!word) change(() => design)
      await client.invalidateQueries({ queryKey: ["report", report.info.id] })
      void client.invalidateQueries({ queryKey: ["preview", report.info.id] })
      void client.invalidateQueries({ queryKey: ["reports"] })
      toast.done(`Now using ${name}`, { description: `Check that the answers are still in the right ${word ? "blanks" : "cells"}.` })
    },
    onError: (e) => toast.problem(e, `The ${kind} file was not replaced`),
  })
  return (
    <div {...stylex.props(styles.panel)}>
      <Part title="How many files">
        <Select
          aria-label="How many files"
          value={split.kind}
          onChange={setSplit}
          options={[
            { value: "oneFile", label: "One file with all submissions" },
            { value: "perSubmission", label: "One file for every submission" },
            { value: "perValue", label: "One file for every…", hint: "For example for every district or project" },
          ]}
        />
        {split.kind === "perValue" && (
          <QuestionPicker aria-label="One file for every" catalog={catalog} only={own} value={split.key || null} onChange={(key) => key && change((d) => splitBy(d, key))} />
        )}
      </Part>

      <Part title="File name" note={split.kind !== "perSubmission" ? undefined : "Add an answer, so the files can be told apart."}>
        <PartsEditor
          parts={design.fileName}
          many={split.kind !== "perSubmission"}
          autos={["today", "count"]}
          onChange={(fileName, tag) => change((d) => ({ ...d, fileName }), tag)}
          fields={
            word
              ? undefined
              : {
                  onAdd: () => change((d) => ({ ...d, fileName: [...d.fileName, ...(d.fileName.length > 0 ? [textPart(" ")] : []), blankPart(freeName(d, "Field"))] })),
                  onRename: (from, to) => change((d) => renameField(d, from, to, "fileName")),
                }
          }
        />
      </Part>

      {!word && <Fields />}

      {languages.length > 1 && (
        <Part title="Language of the answers" note="For answers that are chosen from a list.">
          <Select
            aria-label="Language"
            value={String(design.language)}
            onChange={(l) => change((d) => ({ ...d, language: Number(l) }))}
            options={languages.map((l, i) => ({ value: String(i), label: l || "Default language" }))}
          />
        </Part>
      )}

      <Part title="Answers from another form" note={design.links.length === 0 ? "When two forms are about the same person, for example an application and a field visit." : undefined}>
        {design.links.map((l) => (
          <div key={l.id} {...stylex.props(styles.link)}>
            <span {...stylex.props(styles.linkText)}>
              {l.formName}
              <span {...stylex.props(styles.note)}>Found by “{catalog.byKey.get(l.thisKey)?.label ?? l.thisKey}”</span>
            </span>
            <Button variant="ghost" size="iconSm" icon={Trash2} aria-label={`Remove ${l.formName}`} onClick={() => change((d) => removeLink(d, l.id))} />
          </div>
        ))}
        <Button size="sm" icon={Plus} onClick={() => setLinking(true)} style={styles.start}>
          Add another form
        </Button>
        <LinkDialog open={linking} onClose={() => setLinking(false)} />
      </Part>

      <Part title={`${kind} file`} note={report.info.templateName}>
        <Button size="sm" icon={icon} pending={replace.isPending} style={styles.start} onClick={() => chooseTemplate(word ? "word" : "excel").then((t) => t && replace.mutate(t), toast.problem)}>
          Use a newer version of the file
        </Button>
      </Part>
    </div>
  )
}

const usualMarks: [string, string][] = [
  ["[", "]"],
  ["{", "}"],
  ["{{", "}}"],
  ["«", "»"],
  ["<", ">"],
]

/** What people write into the file themselves, and how the file marks it. */
function Fields() {
  const { design, change, report } = useEditor()
  const { marks } = design.blanks
  const [other, setOther] = useState<[string, string] | null>(null)
  const names = sheetFields(design).map((f) => f.name)
  const find = useMutation({
    mutationFn: (marks: [string, string]) => api.findFields(report.info.id, design, marks),
    onSuccess: (found, [open, close]) => {
      change(() => found)
      setOther(null)
      const count = sheetFields(found).length
      toast.done(count > 0 ? `This report has ${plural(count, "field")} to write` : `Nothing is marked with ${open} ${close} in this file`)
    },
    onError: (e) => toast.problem(e),
  })
  const known = usualMarks.some(([open, close]) => open === marks[0] && close === marks[1])
  const options = [...usualMarks, ...(known ? [] : [marks])]
  const text = ([open, close]: readonly [string, string]) => `${open}Name${close}`
  return (
    <Part title="Fields you write yourself" note="Such as a place or a date in the heading. The app asks for them before it makes a file, and those with the same name have the same text.">
      <Field label="In the file they look like">
        <Select
          value={other ? "other" : text(marks)}
          onChange={(value) => {
            const chosen = options.find((m) => text(m) === value)
            if (chosen) find.mutate(chosen)
            else setOther(["", ""])
          }}
          options={[...options.map((m) => ({ value: text(m), label: text(m) })), { value: "other", label: "Something else…" }]}
        />
      </Field>
      {other && (
        <div {...stylex.props(styles.marks)}>
          <Input aria-label="Before the name" placeholder="Before" value={other[0]} onValueChange={(open) => setOther([open, other[1]])} />
          <span {...stylex.props(styles.name)}>Name</span>
          <Input aria-label="After the name" placeholder="After" value={other[1]} onValueChange={(close) => setOther([other[0], close])} />
        </div>
      )}
      <p {...stylex.props(styles.note)}>{names.length > 0 ? names.join(" · ") : "There are none yet. You can also click any cell and add a “Field” to it."}</p>
      <div {...stylex.props(styles.buttons)}>
        <Button size="sm" icon={Search} pending={find.isPending} disabled={!!other && (!other[0].trim() || !other[1].trim())} onClick={() => find.mutate(other ?? marks)}>
          Find them in the file
        </Button>
        {names.length > 0 && (
          <LinkButton size="sm" icon={PencilLine} to="/reports/$id/write" params={{ id: report.info.id }}>
            Write them
          </LinkButton>
        )}
      </div>
    </Part>
  )
}

function LinkDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  return (
    <Dialog open={open} onClose={onClose} title="Add answers from another form" description="Both forms need one answer that is the same, such as a name or a registration number.">
      {open && <LinkForm onClose={onClose} />}
    </Dialog>
  )
}

function LinkForm({ onClose }: { onClose: () => void }) {
  const { design, change, catalog, report } = useEditor()
  const client = useQueryClient()
  const forms = useForms()
  const [uid, setUid] = useState("")
  const [thisKey, setThisKey] = useState<string | null>(null)
  const [otherKey, setOtherKey] = useState<string | null>(null)
  const [progress, setProgress] = useState<Progress>()
  const own = useCallback((q: Question) => !q.field.repeat && !q.key.includes(":"), [])
  const other = useQuery({ ...queries.form(uid), enabled: false })
  const load = useMutation({
    mutationFn: (uid: string) => api.refreshForm(uid, setProgress),
    onSuccess: (detail, uid) => client.setQueryData(queries.form(uid).queryKey, detail),
  })
  const list = forms.list ?? []
  const choices = list.filter((f) => f.uid !== report.info.formUid && !design.links.some((l) => l.formUid === f.uid))
  const name = list.find((f) => f.uid === uid)?.name ?? ""
  return (
    <>
      <Field label="Form">
        <Select
          value={uid}
          onChange={(next) => {
            setUid(next)
            setOtherKey(null)
            setProgress(undefined)
            if (next) load.mutate(next)
          }}
          options={[...(uid ? [] : [{ value: "", label: !forms.list && !forms.error ? "Loading…" : choices.length ? "Choose a form" : "There is no other form" }]), ...choices.map((f) => ({ value: f.uid, label: f.name }))]}
        />
      </Field>
      {load.isPending && <ProgressBar label={doing(progress)} value={null} />}
      {load.error && <ProblemNotice error={load.error} />}
      {other.data && (
        <>
          <Field label="The answer in this form">
            <QuestionPicker catalog={catalog} only={own} value={thisKey} onChange={setThisKey} />
          </Field>
          <Field label={`The same answer in “${name}”`}>
            <QuestionPicker catalog={catalogOf(groupsOf(other.data, design.language))} only={own} value={otherKey} onChange={setOtherKey} />
          </Field>
        </>
      )}
      <Button
        variant="primary"
        disabled={!other.data || !thisKey || !otherKey}
        style={styles.end}
        onClick={() => {
          if (!thisKey || !otherKey) return
          change((d) => {
            const link: Link = { id: nextLinkId(d), formUid: uid, formName: name, thisKey, otherKey }
            return { ...d, links: [...d.links, link] }
          })
          toast.done(`Questions of “${name}” are in the list on the left`)
          onClose()
        }}
      >
        Add form
      </Button>
    </>
  )
}

function Part({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  return (
    <section {...stylex.props(styles.part)}>
      <h3 {...stylex.props(styles.title)}>{title}</h3>
      {note && <p {...stylex.props(styles.note)}>{note}</p>}
      {children}
    </section>
  )
}

const styles = stylex.create({
  panel: { display: "flex", flexDirection: "column", gap: space[5] },
  part: { display: "flex", flexDirection: "column", gap: space[2.5] },
  title: { fontSize: font.ui, fontWeight: 600 },
  note: { fontSize: font.xs, lineHeight: 1.55, color: colors.mutedForeground, overflowWrap: "anywhere" },
  start: { alignSelf: "flex-start" },
  marks: { display: "flex", alignItems: "center", gap: space[2] },
  name: { flexShrink: 0, fontSize: font.ui, color: colors.mutedForeground },
  buttons: { display: "flex", flexWrap: "wrap", gap: space[1.5] },
  end: { alignSelf: "flex-end" },
  link: { display: "flex", alignItems: "center", gap: space[2], paddingInline: space[2.5], paddingBlock: space[1.5], borderWidth: 1, borderStyle: "solid", borderColor: colors.border, borderRadius: radius.lg },
  linkText: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, fontSize: font.ui, fontWeight: 500, overflowWrap: "anywhere" },
})
