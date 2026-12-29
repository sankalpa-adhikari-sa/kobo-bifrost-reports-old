import { Radio } from "@base-ui/react/radio"
import { RadioGroup } from "@base-ui/react/radio-group"
import * as stylex from "@stylexjs/stylex"
import { useForm } from "@tanstack/react-form"
import { useQueryClient } from "@tanstack/react-query"
import { ExternalLink } from "lucide-react"

import { Logo } from "@/components/logo"
import { Button } from "@/components/ui/button"
import { Field, Input } from "@/components/ui/controls"
import { ProblemNotice } from "@/components/ui/feedback"
import { panelStyles } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, problemOf } from "@/lib/api"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

const servers = [
  { value: "https://eu.kobotoolbox.org", label: "European Union server", hint: "eu.kobotoolbox.org" },
  { value: "https://kf.kobotoolbox.org", label: "Global server", hint: "kf.kobotoolbox.org" },
  { value: "other", label: "Another server", hint: "Your organisation has its own address" },
]

/** The first screen: nothing works before the app may read the submissions. */
export function ConnectPage() {
  return (
    <div {...stylex.props(styles.screen)}>
      <div {...stylex.props(styles.column)}>
        <Logo size={52} />
        <div {...stylex.props(styles.intro)}>
          <h1 {...stylex.props(styles.title)}>Connect to KoboToolbox</h1>
          <p {...stylex.props(styles.text)}>
            The app reads your submissions and writes them into your own Excel files. It never changes anything in KoboToolbox.
          </p>
        </div>
        <div {...stylex.props(panelStyles.panel, styles.card)}>
          <ConnectForm />
        </div>
      </div>
    </div>
  )
}

export function ConnectForm({ server: before, onDone }: { server?: string; onDone?: () => void }) {
  const client = useQueryClient()
  const known = !before || servers.some((s) => s.value === before)
  const form = useForm({
    defaultValues: { server: known ? (before ?? servers[0]?.value ?? "") : "other", address: known ? "" : (before ?? ""), token: "" },
    onSubmit: async ({ value, formApi }) => {
      try {
        const connection = await api.connect(value.server === "other" ? value.address : value.server, value.token)
        await client.resetQueries()
        toast.done(`Connected as ${connection.username}`)
        onDone?.()
      } catch (error) {
        formApi.setErrorMap({ onSubmit: problemOf(error) as never })
      }
    },
  })
  const addressOf = (v: { server: string; address: string }) => (v.server === "other" ? v.address : v.server)

  return (
    <form
      {...stylex.props(styles.form)}
      onSubmit={(e) => {
        e.preventDefault()
        void form.handleSubmit()
      }}
    >
      <form.Field name="server">
        {(field) => (
          <fieldset {...stylex.props(styles.fieldset)}>
            <legend {...stylex.props(styles.legend)}>1. Where do you sign in to KoboToolbox?</legend>
            <RadioGroup value={field.state.value} onValueChange={(v) => field.handleChange(v as string)} {...stylex.props(styles.servers)}>
              {servers.map((s) => (
                <label key={s.value} {...stylex.props(styles.server, field.state.value === s.value && styles.serverOn)}>
                  <Radio.Root value={s.value} {...stylex.props(styles.radio)}>
                    <Radio.Indicator {...stylex.props(styles.dot)} />
                  </Radio.Root>
                  <span {...stylex.props(styles.serverText)}>
                    {s.label}
                    <span {...stylex.props(styles.hint)}>{s.hint}</span>
                  </span>
                </label>
              ))}
            </RadioGroup>
          </fieldset>
        )}
      </form.Field>

      <form.Subscribe selector={(s) => s.values.server === "other"}>
        {(other) =>
          other && (
            <form.Field name="address">
              {(field) => (
                <Field label="Server address">
                  <Input placeholder="https://kobo.example.org" value={field.state.value} onValueChange={(v) => field.handleChange(v)} />
                </Field>
              )}
            </form.Field>
          )
        }
      </form.Subscribe>

      <fieldset {...stylex.props(styles.fieldset)}>
        <legend {...stylex.props(styles.legend)}>2. Paste your API token</legend>
        <p {...stylex.props(styles.text, styles.small)}>
          Open your account page, sign in if it asks, and copy the token shown under “API Key”. It works like a password, so do not share it.
        </p>
        <form.Subscribe selector={(s) => addressOf(s.values)}>
          {(address) => (
            <Button icon={ExternalLink} disabled={!address} onClick={() => api.openTokenPage(address).catch(toast.problem)}>
              Open my account page
            </Button>
          )}
        </form.Subscribe>
        <form.Field name="token">
          {(field) => (
            <Input
              type="password"
              aria-label="API token"
              placeholder="Paste the token here"
              value={field.state.value}
              onValueChange={(v) => field.handleChange(v)}
            />
          )}
        </form.Field>
      </fieldset>

      <form.Subscribe selector={(s) => [s.errorMap.onSubmit, s.isSubmitting, s.values] as const}>
        {([error, submitting, values]) => (
          <>
            {!!error && !submitting && <ProblemNotice error={error} />}
            <Button type="submit" variant="primary" size="lg" pending={submitting} disabled={!values.token.trim() || !addressOf(values).trim()}>
              {submitting ? "Checking the token…" : "Connect"}
            </Button>
          </>
        )}
      </form.Subscribe>
    </form>
  )
}

const styles = stylex.create({
  screen: { display: "flex", height: "100dvh", overflowY: "auto", backgroundColor: colors.sidebar },
  column: { display: "flex", flexDirection: "column", gap: space[5], width: "calc(100% - 48px)", maxWidth: 500, margin: "auto", paddingBlock: space[8] },
  card: { padding: space[5] },
  intro: { display: "flex", flexDirection: "column", gap: space[2] },
  title: { fontSize: font.xl, fontWeight: 600, letterSpacing: "-0.01em" },
  text: { fontSize: font.sm, lineHeight: 1.6, color: colors.mutedForeground },
  small: { fontSize: font.ui },
  form: { display: "flex", flexDirection: "column", gap: space[5] },
  fieldset: { display: "flex", flexDirection: "column", alignItems: "flex-start", gap: space[2.5], minWidth: 0 },
  legend: { marginBottom: space[2], fontSize: font.sm, fontWeight: 600 },
  servers: { display: "flex", flexDirection: "column", gap: space[2], width: "100%" },
  server: {
    display: "flex",
    alignItems: "center",
    gap: space[3],
    paddingInline: space[3],
    paddingBlock: space[2],
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, ":hover": colors.ring },
    borderRadius: radius.lg,
    backgroundColor: colors.card,
    cursor: "pointer",
  },
  serverOn: { borderColor: colors.primary },
  serverText: { display: "flex", flexDirection: "column", fontSize: font.sm, fontWeight: 500, lineHeight: 1.4 },
  hint: { fontSize: font.xs, fontWeight: 400, color: colors.mutedForeground },
  radio: {
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    flexShrink: 0,
    width: 18,
    height: 18,
    borderWidth: 1.5,
    borderStyle: "solid",
    borderColor: { default: colors.mutedForeground, ":is([data-checked])": colors.primary },
    borderRadius: radius.full,
    outline: "none",
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px color-mix(in oklch, ${colors.ring} 35%, transparent)` },
  },
  dot: { width: 9, height: 9, borderRadius: radius.full, backgroundColor: colors.primary },
})
