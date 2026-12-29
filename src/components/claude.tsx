// Help from Claude, an online service of Anthropic: turning it on with a key of one's own, and
// what everybody should know before that.
import * as stylex from "@stylexjs/stylex"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { ExternalLink, Eye, EyeOff, KeyRound, LockOpen, PowerOff, Sparkles } from "lucide-react"
import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/controls"
import { Confirm, Dialog } from "@/components/ui/dialog"
import { ProblemNotice } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { PanelRow } from "@/components/ui/page"
import { toast } from "@/components/ui/toast"
import { api, queries } from "@/lib/api"
import { colors, font, space } from "@/styles/tokens.stylex"

/** Whether its buttons are shown. */
export const useClaude = () => !!useQuery(queries.status).data?.claude

/** What goes to Anthropic, by what somebody clicks. */
const sent = [
  { what: "Questions for a file", text: "the words of your file and the questions of the form, but no answers." },
  { what: "A template from a finished letter", text: "all of the text in that letter." },
  { what: "A draft", text: "the answers it is about, with names, and what is already written in the file. Answers about phone, ID and account numbers, photos and places on the map stay here." },
  { what: "Reading papers", text: "the pages you choose, as they are." },
]

export function ClaudeRows() {
  const client = useQueryClient()
  const { data } = useQuery(queries.status)
  const [asking, setAsking] = useState<"key" | "off" | null>(null)
  const forget = useMutation({
    mutationFn: api.forgetKey,
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: queries.status.queryKey })
      setAsking(null)
    },
    onError: (e) => toast.problem(e),
  })
  const on = data?.claude
  return (
    <>
      <PanelRow
        icon={Sparkles}
        tone={on ? "good" : "idle"}
        title={on ? "Help from Claude is on" : "Let Claude help with the writing"}
        text={
          on
            ? "It works only when you click a button with this sign. Anthropic bills your account there for it."
            : "It finds the right questions for your file, makes templates from finished letters, writes first drafts and reads scanned papers."
        }
      >
        {on ? (
          <>
            <Button size="sm" icon={KeyRound} onClick={() => setAsking("key")}>
              Change the key
            </Button>
            <Button size="sm" icon={PowerOff} onClick={() => setAsking("off")}>
              Turn off
            </Button>
          </>
        ) : (
          <Button size="sm" icon={Sparkles} onClick={() => setAsking("key")}>
            Turn on
          </Button>
        )}
      </PanelRow>
      {on && !on.inPasswordStore && (
        <PanelRow icon={LockOpen} tone="warn" title="Your key for Claude is kept in a file" text="This computer has no password store the app can use. Only your user account can read the file." />
      )}
      <KeyDialog open={asking === "key"} onClose={() => setAsking(null)} />
      <Confirm
        open={asking === "off"}
        onClose={() => setAsking(null)}
        title="Turn off help from Claude?"
        description="The key is removed from this computer. It still works elsewhere until you delete it in your Anthropic account."
        action="Turn off"
        pending={forget.isPending}
        onConfirm={() => forget.mutate()}
      />
    </>
  )
}

function KeyDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  return (
    <Dialog
      wide
      open={open}
      onClose={onClose}
      title="Help from Claude"
      description="Claude is an online service of Anthropic that reads and writes text. You need an account there, and Anthropic bills it for what you use."
    >
      <KeyForm onDone={onClose} />
    </Dialog>
  )
}

function KeyForm({ onDone }: { onDone: () => void }) {
  const client = useQueryClient()
  const [key, setKey] = useState("")
  const [seen, setSeen] = useState(false)
  const save = useMutation({
    mutationFn: () => api.setKey(key),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: queries.status.queryKey })
      toast.done("Help from Claude is on")
      onDone()
    },
  })
  return (
    <form
      {...stylex.props(styles.form)}
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate()
      }}
    >
      <section {...stylex.props(styles.section)}>
        <h3 {...stylex.props(styles.title)}>What is sent there, and only when you click</h3>
        <ul {...stylex.props(styles.list)}>
          {sent.map((s) => (
            <li key={s.what}>
              <b {...stylex.props(styles.strong)}>{s.what}:</b> {s.text}
            </li>
          ))}
        </ul>
        <p {...stylex.props(styles.text)}>
          Anthropic keeps it for up to 30 days, and by default does not train its models with it. Turn this on only if your office may send people’s details to such a service.
        </p>
      </section>
      <section {...stylex.props(styles.section)}>
        <h3 {...stylex.props(styles.title)}>Paste your key</h3>
        <p {...stylex.props(styles.text)}>
          Open the page with your keys and click <b {...stylex.props(styles.strong)}>Create key</b>. Where it asks for a scope, choose one workspace. Then copy the key: it is shown only once.
        </p>
        <div {...stylex.props(styles.row)}>
          <Button icon={ExternalLink} onClick={() => api.openKeyPage().catch(toast.problem)}>
            Open the page with my keys
          </Button>
          <div {...stylex.props(styles.key)}>
            <Input
              type={seen ? "text" : "password"}
              aria-label="Key for Claude"
              placeholder="Paste the key here"
              value={key}
              onValueChange={(v) => {
                setKey(v)
                save.reset()
              }}
              style={styles.keyInput}
            />
            <IconButton label={seen ? "Hide the key" : "Show the key"} icon={seen ? EyeOff : Eye} variant="ghost" onClick={() => setSeen(!seen)} style={styles.eye} />
          </div>
        </div>
      </section>
      {save.error && <ProblemNotice error={save.error} />}
      <Button type="submit" variant="primary" pending={save.isPending} disabled={!key.trim()} style={styles.submit}>
        {save.isPending ? "Checking the key…" : "Turn on"}
      </Button>
    </form>
  )
}

const styles = stylex.create({
  form: { display: "flex", flexDirection: "column", gap: space[4] },
  section: { display: "flex", flexDirection: "column", gap: space[2] },
  title: { fontSize: font.sm, fontWeight: 600 },
  text: { fontSize: font.ui, lineHeight: 1.55, color: colors.mutedForeground, textWrap: "pretty" },
  strong: { fontWeight: 500, color: colors.foreground },
  list: { display: "flex", flexDirection: "column", gap: space[1], paddingInlineStart: 18, listStyleType: "disc", fontSize: font.ui, lineHeight: 1.55, color: colors.mutedForeground },
  row: { display: "flex", flexWrap: "wrap", gap: space[2] },
  key: { position: "relative", flexGrow: 1, flexBasis: 220 },
  keyInput: { paddingInlineEnd: 34 },
  eye: { position: "absolute", top: 3, insetInlineEnd: 3, width: 26, height: 26 },
  submit: { alignSelf: "flex-end" },
})
