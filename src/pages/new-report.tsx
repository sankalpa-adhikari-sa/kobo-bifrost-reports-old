import * as stylex from "@stylexjs/stylex"
import { useForm } from "@tanstack/react-form"
import { useQueryClient } from "@tanstack/react-query"
import { getRouteApi, useNavigate } from "@tanstack/react-router"
import { Archive, Check, ClipboardList } from "lucide-react"
import { type ReactNode, useState } from "react"

import { NameCell } from "@/components/data-table"
import { useForms } from "@/components/form-list"
import { type Template, TemplateDrop } from "@/components/template-drop"
import { Button } from "@/components/ui/button"
import { Input, SearchInput } from "@/components/ui/controls"
import { Notice, ProblemNotice, ProgressBar, Skeleton, Tile } from "@/components/ui/feedback"
import { Page, Panel, panelStyles } from "@/components/ui/page"
import { api, problemOf } from "@/lib/api"
import type { Progress } from "@/lib/bindings/Progress"
import { moment, plural } from "@/lib/format"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

const route = getRouteApi("/new")

export function NewReportPage() {
  const forms = useForms()
  const chosen = route.useSearch().form
  const client = useQueryClient()
  const navigate = useNavigate()
  const [typed, setTyped] = useState("")
  const [progress, setProgress] = useState<Progress>()

  const form = useForm({
    defaultValues: { formUid: chosen ?? "", template: null as Template | null, name: "" },
    onSubmit: async ({ value, formApi }) => {
      if (!value.template) return
      try {
        const id = await api.createReport(value.name, value.formUid, value.template.source, setProgress)
        await client.invalidateQueries({ queryKey: ["reports"] })
        void client.invalidateQueries({ queryKey: ["forms"] })
        await navigate({ to: "/reports/$id/design", params: { id }, replace: true })
      } catch (error) {
        formApi.setErrorMap({ onSubmit: problemOf(error) as never })
      }
    },
  })

  const list = forms.list ?? []
  const shown = list.filter((f) => f.name.toLocaleLowerCase().includes(typed.trim().toLocaleLowerCase()))
  return (
    <Page narrow title="New report" description="Three things, and then you show where each answer goes.">
      <form
        {...stylex.props(styles.form)}
        onSubmit={(e) => {
          e.preventDefault()
          void form.handleSubmit()
        }}
      >
        <form.Subscribe selector={(s) => !!s.values.formUid}>
          {(done) => (
            <Step n={1} done={done} title="Which form has the answers?" tools={list.length > 8 && <SearchInput compact label="Search forms" value={typed} onChange={setTyped} />}>
              {forms.error && <ProblemNotice error={forms.error} action={<Button onClick={forms.refresh}>Try again</Button>} />}
              {!forms.list && !forms.error && <Skeleton rows={3} height={52} />}
              {forms.list?.length === 0 && !forms.error && (
                <Notice>Your KoboToolbox account has no deployed forms yet. A form shows here once it is deployed.</Notice>
              )}
              {list.length > 0 && (
                <form.Field name="formUid">
                  {(field) => (
                    <div role="listbox" aria-label="Forms" {...stylex.props(styles.list)}>
                      {shown.map((f) => {
                        const on = f.uid === field.state.value
                        return (
                          <button
                            key={f.uid}
                            type="button"
                            role="option"
                            aria-selected={on}
                            onClick={() => field.handleChange(f.uid)}
                            {...stylex.props(styles.option, on && styles.optionOn)}
                          >
                            <NameCell
                              tile={<Tile icon={on ? Check : f.active ? ClipboardList : Archive} tone={on ? "good" : "idle"} />}
                              name={f.name}
                              about={[plural(f.submissions, "submission"), f.lastSubmission && `last one ${moment(f.lastSubmission)}`, !f.active && "archived"].filter(Boolean).join(" · ")}
                            />
                          </button>
                        )
                      })}
                      {shown.length === 0 && <p {...stylex.props(styles.none)}>No form has “{typed}” in its name.</p>}
                    </div>
                  )}
                </form.Field>
              )}
            </Step>
          )}
        </form.Subscribe>

        <form.Subscribe selector={(s) => !!s.values.template}>
          {(done) => (
            <Step n={2} done={done} title="Which Excel file should be filled?">
              <form.Field name="template">
                {(field) => (
                  <TemplateDrop
                    value={field.state.value}
                    onChange={(t) => {
                      field.handleChange(t)
                      if (!form.getFieldMeta("name")?.isDirty) form.setFieldValue("name", t.name.replace(/\.\w+$/, ""), { dontUpdateMeta: true })
                    }}
                  />
                )}
              </form.Field>
            </Step>
          )}
        </form.Subscribe>

        <form.Subscribe selector={(s) => !!s.values.name.trim()}>
          {(done) => (
            <Step n={3} done={done} title="What do you want to call it?">
              <form.Field name="name">
                {(field) => (
                  <Input aria-label="Name" placeholder="For example: Monthly farmer list" value={field.state.value} onValueChange={(v) => field.handleChange(v)} />
                )}
              </form.Field>
            </Step>
          )}
        </form.Subscribe>

        <form.Subscribe selector={(s) => [s.values, s.isSubmitting, s.errorMap.onSubmit] as const}>
          {([values, submitting, error]) => (
            <div {...stylex.props(styles.end)}>
              {!!error && !submitting && <ProblemNotice error={error} />}
              {submitting && progress && (
                <ProgressBar
                  label={progress.total > 0 ? `Downloading the submissions: ${progress.done.toLocaleString("en")} of ${progress.total.toLocaleString("en")}` : "Reading the form…"}
                  value={progress.total > 0 ? (progress.done / progress.total) * 100 : null}
                />
              )}
              <Button type="submit" variant="primary" size="lg" pending={submitting} disabled={!values.formUid || !values.template || !values.name.trim()} style={styles.submit}>
                {submitting ? "Getting ready…" : "Continue"}
              </Button>
            </div>
          )}
        </form.Subscribe>
      </form>
    </Page>
  )
}

/** One of the things to decide, ticked off once it is. */
function Step({ n, done, title, tools, children }: { n: number; done: boolean; title: string; tools?: ReactNode; children: ReactNode }) {
  return (
    <Panel
      title={
        <span {...stylex.props(styles.step)}>
          <span {...stylex.props(styles.badge, done && styles.badgeDone)}>{done ? <Check size={12} strokeWidth={3} aria-label="Done" /> : n}</span>
          {title}
        </span>
      }
      tools={tools}
    >
      <div {...stylex.props(panelStyles.body)}>{children}</div>
    </Panel>
  )
}

const styles = stylex.create({
  form: { display: "flex", flexDirection: "column", gap: space[4] },
  step: { display: "flex", alignItems: "center", gap: space[2.5] },
  badge: { display: "grid", placeItems: "center", flexShrink: 0, width: 20, height: 20, borderRadius: radius.full, fontSize: font.xxs, fontWeight: 600, color: colors.mutedForeground, backgroundColor: `color-mix(in oklch, ${colors.foreground} 8%, transparent)` },
  badgeDone: { color: colors.primaryForeground, backgroundColor: colors.primary },
  list: {
    display: "flex",
    flexDirection: "column",
    gap: 2,
    maxHeight: 316,
    overflowY: "auto",
    // The rows line up with everything else; their colour reaches a little over it.
    margin: -8,
  },
  option: {
    display: "flex",
    alignItems: "center",
    flexShrink: 0,
    gap: space[3],
    paddingInline: space[2],
    paddingBlock: space[1.5],
    borderRadius: radius.md,
    textAlign: "start",
    cursor: "pointer",
    outline: "none",
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    boxShadow: { default: null, ":focus-visible": `inset 0 0 0 2px ${colors.ring}` },
  },
  optionOn: { backgroundColor: { default: `color-mix(in oklch, ${colors.primary} 12%, transparent)`, ":hover": `color-mix(in oklch, ${colors.primary} 16%, transparent)` } },
  none: { padding: space[3], fontSize: font.ui, color: colors.mutedForeground },
  end: { display: "flex", flexDirection: "column", gap: space[4] },
  submit: { alignSelf: "flex-start" },
})
