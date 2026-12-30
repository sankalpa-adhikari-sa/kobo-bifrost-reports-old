import { Radio } from "@base-ui/react/radio"
import { RadioGroup } from "@base-ui/react/radio-group"
import * as stylex from "@stylexjs/stylex"
import { useForm } from "@tanstack/react-form"
import { useQueryClient } from "@tanstack/react-query"
import { ExternalLink, Eye, EyeOff } from "lucide-react"
import { useState } from "react"

import { Logo } from "@/components/logo"
import { SamplePicture } from "@/components/sample-picture"
import { Button } from "@/components/ui/button"
import { Field, Input } from "@/components/ui/controls"
import { Notice } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { PageHeader, Step } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, problemOf } from "@/lib/api"
import { readAllAgain } from "@/lib/updates"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

const servers = [
  { value: "https://eu.kobotoolbox.org", label: "European Union server", hint: "eu.kobotoolbox.org" },
  { value: "https://kf.kobotoolbox.org", label: "Global server", hint: "kf.kobotoolbox.org" },
  { value: "other", label: "Another server", hint: "your organisation’s own address" },
]

/** The first screen: nothing works before the app may read the submissions. */
export function ConnectPage() {
  return (
    <div {...stylex.props(styles.screen)}>
      <div {...stylex.props(styles.about)}>
        <div {...stylex.props(styles.brand)}>
          <Logo size={26} />
          Kobo Bifrost Reports
        </div>
        <div {...stylex.props(styles.intro)}>
          <SamplePicture />
          <div {...stylex.props(styles.words)}>
            <p {...stylex.props(styles.lead)}>Your Kobo answers, in your own Excel files</p>
            <p {...stylex.props(styles.text)}>
              Show once where each answer goes. After that the app fills in the file for you, when you ask or by itself every day.
            </p>
          </div>
        </div>
      </div>
      <main {...stylex.props(styles.panel)}>
        <div {...stylex.props(styles.content)}>
          <PageHeader title="Connect to KoboToolbox" description="The app only reads your submissions. It never changes anything." />
          <ConnectForm />
        </div>
      </main>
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
        await readAllAgain(client)
        toast.done(`Connected as ${connection.username}`)
        onDone?.()
      } catch (error) {
        formApi.setErrorMap({ onSubmit: problemOf(error) as never })
      }
    },
  })
  const [seen, setSeen] = useState(false)
  const addressOf = (v: { server: string; address: string }) => (v.server === "other" ? v.address : v.server)

  return (
    <form
      {...stylex.props(styles.form)}
      onSubmit={(e) => {
        e.preventDefault()
        void form.handleSubmit()
      }}
    >
      <form.Subscribe selector={(s) => [s.values.server, !!addressOf(s.values).trim()] as const}>
        {([server, done]) => (
          <Step n={1} done={done} title="Which server do you use?">
            <p {...stylex.props(styles.text)}>It is the address your browser shows when you are in KoboToolbox.</p>
            <form.Field name="server">
              {(field) => (
                <RadioGroup aria-label="Server" value={server} onValueChange={(v) => field.handleChange(v as string)} {...stylex.props(styles.servers)}>
                  {servers.map((s) => (
                    <label key={s.value} {...stylex.props(styles.server, server === s.value && styles.serverOn)}>
                      <Radio.Root value={s.value} {...stylex.props(styles.radio)}>
                        <Radio.Indicator {...stylex.props(styles.dot)} />
                      </Radio.Root>
                      <span {...stylex.props(styles.serverName)}>{s.label}</span>
                      <span {...stylex.props(styles.hint)}>{s.hint}</span>
                    </label>
                  ))}
                </RadioGroup>
              )}
            </form.Field>
            {server === "other" && (
              <form.Field name="address">
                {(field) => (
                  <Field label="Server address">
                    <Input placeholder="https://kobo.example.org" value={field.state.value} onValueChange={(v) => field.handleChange(v)} />
                  </Field>
                )}
              </form.Field>
            )}
          </Step>
        )}
      </form.Subscribe>

      <form.Subscribe selector={(s) => [!!s.values.token.trim() && !s.errorMap.onSubmit, addressOf(s.values)] as const}>
        {([done, address]) => (
          <Step n={2} done={done} title="Paste your token">
            <p {...stylex.props(styles.text)}>
              Open your account page and sign in if it asks. Next to “API Key”, click <b {...stylex.props(styles.strong)}>Display</b> and copy the long code.
            </p>
            <div {...stylex.props(styles.tokenRow)}>
              <Button icon={ExternalLink} disabled={!address.trim()} onClick={() => api.openTokenPage(address).catch(toast.problem)}>
                Open my account page
              </Button>
              <div {...stylex.props(styles.token)}>
                <form.Field name="token">
                  {(field) => (
                    <Input
                      type={seen ? "text" : "password"}
                      aria-label="API token"
                      placeholder="Paste the token here"
                      value={field.state.value}
                      onValueChange={(v) => field.handleChange(v)}
                      style={styles.tokenInput}
                    />
                  )}
                </form.Field>
                <IconButton label={seen ? "Hide the token" : "Show the token"} icon={seen ? EyeOff : Eye} variant="ghost" onClick={() => setSeen(!seen)} style={styles.eye} />
              </div>
            </div>
            <p {...stylex.props(styles.hint)}>Keep it secret, like a password. The app sends it only to this server.</p>
          </Step>
        )}
      </form.Subscribe>

      <form.Subscribe selector={(s) => [s.errorMap.onSubmit, s.isSubmitting, s.values] as const}>
        {([error, submitting, values]) => (
          <>
            {!!error && !submitting && (
              <div ref={intoView} {...stylex.props(styles.problem)}>
                <Notice tone="problem">
                  {problemOf(error).message}
                  {problemOf(error).kind === "badToken" && " Also check that the server above is the one you use."}
                </Notice>
              </div>
            )}
            <Button type="submit" variant="primary" size="lg" pending={submitting} disabled={!values.token.trim() || !addressOf(values).trim()} style={styles.submit}>
              {submitting ? "Checking the token…" : "Connect"}
            </Button>
          </>
        )}
      </form.Subscribe>
    </form>
  )
}

/** In a small window the problem would show under the edge, and nothing seem to happen. */
const intoView = (problem: HTMLElement | null) => problem?.scrollIntoView({ block: "nearest" })

const styles = stylex.create({
  screen: { display: "flex", height: "100dvh", padding: 8, overflow: "hidden", backgroundColor: colors.sidebar },
  about: { display: "flex", flexDirection: "column", flexGrow: 1, flexBasis: 0, minWidth: 0 },
  // Where the sidebar has it later.
  brand: { display: "flex", alignItems: "center", gap: space[2], height: 40, paddingInline: space[2], fontSize: font.ui, fontWeight: 600 },
  intro: { display: "flex", flexDirection: "column", gap: space[8], width: "100%", maxWidth: 540, margin: "auto", paddingInline: 40, paddingBottom: 40 },
  words: { display: "flex", flexDirection: "column", gap: space[1.5] },
  lead: { fontSize: font.base, fontWeight: 600, lineHeight: 1.4, letterSpacing: "-0.01em" },
  panel: {
    display: "flex",
    flexShrink: 0,
    width: "clamp(520px, 47%, 660px)",
    overflowY: "auto",
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: colors.border,
    borderRadius: radius.lg,
    backgroundColor: colors.background,
  },
  content: { display: "flex", flexDirection: "column", gap: space[5], width: "100%", marginBlock: "auto", paddingInline: space[8], paddingBlock: space[6] },
  text: { fontSize: font.ui, lineHeight: 1.55, color: colors.mutedForeground, textWrap: "pretty" },
  strong: { fontWeight: 600, color: colors.foreground },
  hint: { fontSize: font.xs, lineHeight: 1.5, color: colors.mutedForeground },
  form: { display: "flex", flexDirection: "column", gap: space[4] },
  // The rows line up with everything else; their colour reaches a little over it.
  servers: { display: "flex", flexDirection: "column", gap: 2, marginInline: -8, marginBlock: -6 },
  server: {
    display: "flex",
    alignItems: "center",
    gap: space[3],
    minHeight: 36,
    paddingInline: space[2],
    borderRadius: radius.md,
    backgroundColor: { default: "transparent", ":hover": colors.muted },
    cursor: "pointer",
  },
  serverOn: { backgroundColor: { default: `color-mix(in oklch, ${colors.primary} 12%, transparent)`, ":hover": `color-mix(in oklch, ${colors.primary} 16%, transparent)` } },
  serverName: { flexGrow: 1, fontSize: font.sm, fontWeight: 500 },
  radio: {
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    flexShrink: 0,
    width: 16,
    height: 16,
    borderWidth: 1.5,
    borderStyle: "solid",
    borderColor: { default: colors.mutedForeground, ":is([data-checked])": colors.primary },
    borderRadius: radius.full,
    outline: "none",
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px color-mix(in oklch, ${colors.ring} 35%, transparent)` },
  },
  dot: { width: 8, height: 8, borderRadius: radius.full, backgroundColor: colors.primary },
  tokenRow: { display: "flex", flexWrap: "wrap", gap: space[2] },
  token: { position: "relative", flexGrow: 1, flexBasis: 220 },
  tokenInput: { paddingInlineEnd: 34 },
  eye: { position: "absolute", top: 3, insetInlineEnd: 3, width: 26, height: 26 },
  // With the button that follows.
  problem: { scrollMarginBottom: 72 },
  submit: { alignSelf: "flex-end" },
})
