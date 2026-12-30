// The settings of a Word file: a blank, a repeated part, and which submissions it is about.
import * as stylex from "@stylexjs/stylex"
import { MousePointerClick, PencilLine, SlidersHorizontal } from "lucide-react"

import { QuestionPicker } from "@/components/question-picker"
import { Button } from "@/components/ui/button"
import { Checkbox, Field, Select } from "@/components/ui/controls"
import { Notice } from "@/components/ui/feedback"
import type { Auto } from "@/lib/bindings/Auto"
import type { BlankView } from "@/lib/bindings/BlankView"
import type { Each } from "@/lib/bindings/Each"
import type { PartDesign } from "@/lib/bindings/PartDesign"
import type { PartView } from "@/lib/bindings/PartView"
import { blankFormat, fieldPart, isOne, isSimple, partDesign, setBlank, setPart, setWord, sumNames, usualFormat } from "@/lib/design"
import { plural } from "@/lib/format"
import type { Question } from "@/lib/questions"
import { colors, font, space } from "@/styles/tokens.stylex"

import { useEditor, useWord } from "./context"
import { PartsEditor } from "./parts-editor"
import { FilterOption, NumberInput, Options, RuleOptions } from "./rules"
import { repeatText } from "./word-marks"

export function BlankPanel() {
  const { view, selected } = useWord()
  if (selected && "part" in selected) {
    const part = view.parts.find((p) => p.id === selected.part)
    if (part) return <PartSettings key={part.id} part={part} />
  }
  const blank = selected && "blank" in selected ? view.blanks.find((b) => b.id === selected.blank) : undefined
  if (blank) return <BlankSettings key={blank.id} blank={blank} />
  return (
    <div {...stylex.props(styles.none)}>
      <MousePointerClick size={22} aria-hidden />
      <p>Click a blank to see or change what goes into it.</p>
      <p>What stays yellow is what only you know. The app asks you for it every time it makes the file.</p>
    </div>
  )
}

const onlyPhotos = (q: Question) => q.field.kind === "photo"
const hasOneAnswer = (q: Question) => !q.field.repeat

function BlankSettings({ blank }: { blank: BlankView }) {
  const { change, catalog, design } = useEditor()
  const { view, word, select } = useWord()
  const parts = word.blanks[blank.id]?.parts ?? []
  const around = view.parts.find((p) => p.id === blank.part)
  const one = isOne(view, word, blank)
  const autos: Auto[] = around ? ["rowNumber", "count", "inRows", "today"] : ["today", "count"]
  const set = (next: typeof parts, tag?: string) => change((d) => setBlank(d, blank.id, next), tag && `${blank.id}-${tag}`)
  const everyFile = word.perFile.includes(blank.id)
  return (
    <div {...stylex.props(styles.panel)}>
      <div>
        <h3 {...stylex.props(styles.title)}>{blank.picture ? "Picture" : blank.name}</h3>
        <p {...stylex.props(styles.text)}>
          {parts.length > 0 ? "The app fills it in." : blank.picture ? "It stays as it is in your file." : "The app asks you for it every time it makes the file."}
        </p>
      </div>
      {around && (
        <Notice
          action={
            <Button size="sm" variant="ghost" icon={SlidersHorizontal} aria-label="Change what it is repeated for" onClick={() => select({ part: around.id })}>
              Change
            </Button>
          }
        >
          {repeatText(around, partDesign(view, word, around.id), catalog, design.language)}.
        </Notice>
      )}
      {blank.picture ? (
        <Field label="Put in the photo of" help={around ? undefined : "One photo: that of the newest submission."}>
          <QuestionPicker
            catalog={catalog}
            only={onlyPhotos}
            none="No photo"
            value={parts[0]?.kind === "field" ? parts[0].key : null}
            onChange={(key) => set(key ? [fieldPart(key, { photo: true })] : [])}
          />
        </Field>
      ) : (
        <PartsEditor
          parts={parts}
          many={!one}
          autos={autos}
          sums={[...sumNames(view, blank), ...Object.keys(word.helpers)]}
          usual={(part) => {
            if (part.kind === "text" || part.kind === "blank") return part
            const question = part.kind === "field" ? catalog.byKey.get(part.key) : undefined
            const format = question ? blankFormat(view, blank, question, one) : usualFormat(view, part.kind)
            return { ...part, format: { ...part.format, ...format } }
          }}
          onChange={set}
        />
      )}
      {parts.length > 0 && !blank.picture && (
        <Button size="sm" variant="ghost" icon={PencilLine} onClick={() => set([])} style={styles.start}>
          Ask me every time instead
        </Button>
      )}
      {parts.length === 0 && !blank.picture && !around && design.split.kind !== "oneFile" && (
        <Checkbox
          label="Ask anew for every file"
          checked={everyFile}
          onChange={(on) => change((d) => setWord(d, { perFile: on ? [...word.perFile, blank.id] : word.perFile.filter((id) => id !== blank.id) }))}
        />
      )}
    </div>
  )
}

function PartSettings({ part }: { part: PartView }) {
  const { change, catalog } = useEditor()
  const { view, word } = useWord()
  const design = partDesign(view, word, part.id)
  const { each } = design
  const set = (next: Partial<PartDesign>, tag?: string) => change((d) => setPart(d, part.id, { ...design, ...next }), tag && `${part.id}-${tag}`)
  const repeats = catalog.groups.filter((g) => g.kind === "repeat").flatMap((g) => (g.questions[0]?.field.repeat ? [{ value: `entry:${g.questions[0].field.repeat}`, label: `Every entry of “${g.title}”` }] : []))
  const photos = !part.rows && view.blanks.some((b) => b.part === part.id && b.picture)
  const what = part.rows ? "rows" : "parts"
  const choose = (value: string): Each => {
    if (value.startsWith("entry:")) return { kind: "entry", repeat: value.slice(6) }
    if (value === "value") return { kind: "value", key: "" }
    return { kind: value as "submission" | "written" | "asIs" }
  }
  return (
    <div {...stylex.props(styles.panel)}>
      <div>
        <h3 {...stylex.props(styles.title)}>{part.rows ? "Repeated row" : "Repeated part"}</h3>
        <p {...stylex.props(styles.text)}>
          Your file has it {plural(part.copies, "time")}. The app writes as many as there are, all like the first one, and numbers them.
        </p>
      </div>
      <Field label="Write it again for">
        <Select
          value={each.kind === "entry" ? `entry:${each.repeat}` : each.kind}
          onChange={(value) => set({ each: choose(value), mostFirst: value === "value" })}
          options={[
            { value: "submission", label: "Every submission" },
            { value: "value", label: "Every different answer to…", hint: "For example every project or district" },
            ...repeats,
            ...(isSimple(view, part.id) ? [{ value: "written", label: "As often as I say", hint: `You write the ${what} yourself` }] : []),
            { value: "asIs", label: "Leave it as it is", hint: "To finish in Word" },
          ]}
        />
      </Field>
      {each.kind === "value" && (
        <>
          <QuestionPicker aria-label="Every different answer to" catalog={catalog} only={hasOneAnswer} value={each.key || null} onChange={(key) => key && set({ each: { kind: "value", key } })} />
          <Checkbox label="Start with the one that most submissions have" checked={design.mostFirst} onChange={(mostFirst) => set({ mostFirst })} />
        </>
      )}
      {each.kind !== "written" && each.kind !== "asIs" && (
        <Options>
          <FilterOption filters={design.filters} all="All submissions of the file are in it." onChange={(filters, tag) => set({ filters }, tag)} />
        </Options>
      )}
      {photos && each.kind !== "asIs" && (
        <Field label="Photos to begin with" help="Before the file is made you see all photos and choose which ones go into it.">
          <NumberInput value={design.atMost} empty="All of them" onChange={(atMost) => set({ atMost })} />
        </Field>
      )}
    </div>
  )
}

export function SubmissionsPanel() {
  const { change } = useEditor()
  const { word } = useWord()
  return (
    <div {...stylex.props(styles.panel)}>
      <div>
        <h3 {...stylex.props(styles.title)}>Which submissions</h3>
        <p {...stylex.props(styles.text)}>A condition without a value lets everything through. You can fill it in each time, just before the file is made.</p>
      </div>
      <Options>
        <RuleOptions rules={word} onChange={(rules, tag) => change((d) => setWord(d, rules), tag)} />
      </Options>
    </div>
  )
}

const styles = stylex.create({
  none: { display: "flex", flexDirection: "column", alignItems: "center", gap: space[3], paddingBlock: space[8], paddingInline: space[4], textAlign: "center", fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground },
  panel: { display: "flex", flexDirection: "column", gap: space[4] },
  title: { fontSize: font.sm, fontWeight: 600, overflowWrap: "anywhere" },
  text: { fontSize: font.ui, lineHeight: 1.5, color: colors.mutedForeground, overflowWrap: "anywhere" },
  start: { alignSelf: "flex-start" },
})
