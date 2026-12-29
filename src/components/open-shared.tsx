import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { open } from "@tauri-apps/plugin-dialog"
import { FolderInput } from "lucide-react"
import { useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, Input, Select } from "@/components/ui/controls"
import { Dialog } from "@/components/ui/dialog"
import { Notice, ProblemNotice } from "@/components/ui/feedback"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import type { SharedReport } from "@/lib/bindings/SharedReport"
import { space } from "@/styles/tokens.stylex"

type Opened = { path: string; report: SharedReport }

/** Adds a report that a colleague shared (ShareDialog in report-parts.tsx). */
export function OpenShared({ size }: { size?: "lg" }) {
  const client = useQueryClient()
  const [opened, setOpened] = useState<Opened | null>(null)
  // Kept while its window fades out.
  const last = useRef(opened)
  if (opened) last.current = opened
  const choose = useMutation({
    mutationFn: async () => {
      const path = await open({ title: "Open a shared report", filters: [{ name: "Shared report", extensions: ["koboreport"] }] })
      return path ? { path, report: await api.openShared(path) } : null
    },
    onSuccess: (found) => {
      setOpened(found)
      // The forms were asked for again on the way.
      void client.invalidateQueries({ queryKey: queries.forms.queryKey })
    },
    onError: (e) => toast.problem(e),
  })
  return (
    <>
      <Button icon={FolderInput} size={size} pending={choose.isPending} onClick={() => choose.mutate()}>
        Open a shared report
      </Button>
      <Dialog open={!!opened} onClose={() => setOpened(null)} title="Add this report?" description={last.current && `It fills “${last.current.report.templateName}”.`}>
        {last.current && <AddShared key={last.current.path} {...last.current} />}
      </Dialog>
    </>
  )
}

function AddShared({ path, report }: Opened) {
  const client = useQueryClient()
  const navigate = useNavigate()
  const mine = useQuery(queries.forms)
  const [name, setName] = useState(report.name)
  const [forms, setForms] = useState<Record<string, string>>(() => Object.fromEntries(report.forms.flatMap((f) => (f.here ? [[f.uid, f.here]] : []))))
  const others = report.forms.filter((f) => f.here !== f.uid)
  const add = useMutation({
    mutationFn: () => api.addShared(path, name, forms),
    onSuccess: async (id) => {
      void client.invalidateQueries({ queryKey: queries.forms.queryKey })
      await client.invalidateQueries({ queryKey: queries.reports.queryKey })
      await navigate({ to: "/reports/$id", params: { id } })
      toast.done(`“${name.trim()}” was added`)
    },
  })
  return (
    <form
      {...stylex.props(styles.form)}
      onSubmit={(e) => {
        e.preventDefault()
        add.mutate()
      }}
    >
      <Field label="Name">
        <Input value={name} onValueChange={setName} />
      </Field>
      {others.length > 0 && (
        <Notice tone="warn">Your account does not have the same form. Choose the one with the same questions. If it is not in the list, ask your colleague to share the form with you in KoboToolbox.</Notice>
      )}
      {others.map((f) => (
        <Field key={f.uid} label={`Form to use for “${f.name}”`}>
          <Select
            aria-label={`Form to use for “${f.name}”`}
            value={forms[f.uid] ?? ""}
            onChange={(uid) => setForms({ ...forms, [f.uid]: uid })}
            options={[...(forms[f.uid] ? [] : [{ value: "", label: "Choose a form" }]), ...(mine.data ?? []).map((m) => ({ value: m.uid, label: m.name }))]}
          />
        </Field>
      ))}
      {add.error && <ProblemNotice error={add.error} />}
      <Button type="submit" variant="primary" pending={add.isPending} disabled={!name.trim() || report.forms.some((f) => !forms[f.uid])} style={styles.submit}>
        {add.isPending ? "Downloading the submissions…" : "Add report"}
      </Button>
    </form>
  )
}

const styles = stylex.create({
  form: { display: "flex", flexDirection: "column", gap: space[4] },
  submit: { alignSelf: "flex-end" },
})
