import * as stylex from "@stylexjs/stylex"
import { Check, PencilLine } from "lucide-react"

import { Button } from "@/components/ui/button"
import type { Finding } from "@/lib/bindings/Finding"
import { colors, font, space } from "@/styles/tokens.stylex"

type Props = {
  finding: Finding
  /** What it is about when no question is: "Maybe sent twice". */
  title: string
  /** The name is over it already. */
  nameless?: boolean
  busy: boolean
  onShow: () => void
  onFine: () => void
  onLeaveOut?: () => void
}

/** An answer that looks like a mistake, and what can be done about it. */
export function FindingRow({ finding: f, title, nameless, busy, onShow, onFine, onLeaveOut }: Props) {
  const label = f.label || title
  return (
    <li {...stylex.props(styles.row)}>
      <div {...stylex.props(styles.texts)}>
        <span {...stylex.props(styles.who)}>{nameless ? label : f.who}</span>
        <span {...stylex.props(styles.about)}>
          {f.label && (
            <>
              {!nameless && f.label}
              {f.answer && (
                <>
                  {!nameless && ": "}
                  <b {...stylex.props(styles.answer)}>{f.answer}</b>
                </>
              )}
              {(!nameless || f.answer) && " · "}
            </>
          )}
          {f.why}
        </span>
      </div>
      <div {...stylex.props(styles.buttons)}>
        <Button size="sm" icon={f.correctable ? PencilLine : undefined} aria-label={f.correctable ? `Correct “${f.label}” of ${f.who}` : `Look at ${label} of ${f.who}`} onClick={onShow}>
          {f.correctable ? "Correct" : "Look at it"}
        </Button>
        {onLeaveOut && (
          <Button size="sm" aria-label={`Leave out ${f.who}`} onClick={onLeaveOut}>
            Leave out
          </Button>
        )}
        <Button size="sm" variant="ghost" icon={Check} disabled={busy} aria-label={`It is fine: ${label} of ${f.who}`} onClick={onFine}>
          It is fine
        </Button>
      </div>
    </li>
  )
}

const styles = stylex.create({
  row: {
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    columnGap: space[4],
    rowGap: space[2],
    paddingBlock: space[2.5],
    paddingInline: space[4],
    borderTopWidth: { default: 1, ":first-child": 0 },
    borderTopStyle: "solid",
    borderTopColor: colors.border,
  },
  texts: { display: "flex", flexDirection: "column", flexGrow: 1, flexBasis: 320, minWidth: 0 },
  who: { fontSize: font.sm, fontWeight: 500, overflowWrap: "anywhere" },
  about: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  answer: { fontWeight: 600, color: colors.foreground },
  buttons: { display: "flex", alignItems: "center", gap: space[1.5] },
})
