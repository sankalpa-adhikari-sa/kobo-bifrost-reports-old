// A first text for a blank people write themselves, from Claude. They read it and make it theirs.
import * as stylex from "@stylexjs/stylex"
import { type UseMutationResult, useMutation } from "@tanstack/react-query"
import { Sparkles } from "lucide-react"
import { createContext, useContext, useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, TextArea } from "@/components/ui/controls"
import { Popover } from "@/components/ui/popover"
import { toast } from "@/components/ui/toast"
import { api } from "@/lib/api"
import type { Ask } from "@/lib/bindings/Ask"
import type { Drafted } from "@/lib/bindings/Drafted"
import type { DraftWish } from "@/lib/bindings/DraftWish"
import { space } from "@/styles/tokens.stylex"

/** What the page knows and a field does not. Null while help from Claude is off. */
export const DraftContext = createContext<(() => Promise<Pick<DraftWish, "design" | "person">>) | null>(null)

export type Draft = UseMutationResult<Drafted, unknown, string>

export function useDraft(report: number, ask: Ask, value: string, write: (text: string) => void): Draft | null {
  const about = useContext(DraftContext)
  const draft = useMutation({
    mutationFn: async (note: string) => {
      if (!about) throw new Error("Turn on help from Claude in Settings first.")
      return api.draft({ ...(await about()), report, path: ask.path, soFar: value, note })
    },
    onSuccess: ({ text, read, all }) => {
      write(text)
      toast.done("Read the draft before you use it", {
        description: read < all ? `“${ask.name}” was written from the newest ${read} of ${all} long answers, and all of the others.` : `It is in “${ask.name}”.`,
        timeout: 9000,
        action: { label: "Undo", onClick: () => write(value) },
      })
    },
    onError: (e) => toast.problem(e, "There is no draft"),
  })
  return about && draft
}

export function DraftButton({ draft, name, written }: { draft: Draft; name: string; written: boolean }) {
  const [open, setOpen] = useState(false)
  const [note, setNote] = useState("")
  const label = written ? "Improve the text" : "Write a draft"
  return (
    <Popover
      align="start"
      label={label}
      open={open}
      onOpenChange={setOpen}
      trigger={
        <Button size="sm" variant="ghost" icon={Sparkles} pending={draft.isPending} aria-label={`${label}: ${name}`} style={styles.button}>
          {draft.isPending ? "Claude is writing…" : label}
        </Button>
      }
    >
      <form
        {...stylex.props(styles.form)}
        onSubmit={(e) => {
          e.preventDefault()
          e.stopPropagation()
          setOpen(false)
          draft.mutate(note.trim())
        }}
      >
        <Field label="Is there something it should say?" help="You can leave this empty. The answers this is about are sent to Claude.">
          <TextArea value={note} onValueChange={setNote} placeholder="For example: mention the damaged canal, and keep it short" />
        </Field>
        <Button type="submit" size="sm" variant="primary" style={styles.submit}>
          {written ? "Improve it" : "Write it"}
        </Button>
      </form>
    </Popover>
  )
}

const styles = stylex.create({
  // Its words line up with the field above.
  button: { marginTop: space[1], marginInlineStart: -10 },
  form: { display: "flex", flexDirection: "column", gap: space[3], padding: space[3] },
  submit: { alignSelf: "flex-end" },
})
