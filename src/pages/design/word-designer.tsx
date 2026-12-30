// Setting up a Word file: its blanks in the middle, what can go into them on the left.
import { autoScrollForElements } from "@atlaskit/pragmatic-drag-and-drop-auto-scroll/element"
import { dropTargetForElements } from "@atlaskit/pragmatic-drag-and-drop/element/adapter"
import { combine } from "@atlaskit/pragmatic-drag-and-drop/utils/combine"
import * as stylex from "@stylexjs/stylex"
import { getRouteApi } from "@tanstack/react-router"
import { type ReactNode, useEffect, useEffectEvent, useMemo, useRef, useState } from "react"

import { toast } from "@/components/ui/toast"
import { paperWidth, WordPaper } from "@/components/word-paper"
import type { Auto } from "@/lib/bindings/Auto"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Part } from "@/lib/bindings/Part"
import type { Report } from "@/lib/bindings/Report"
import type { WordView } from "@/lib/bindings/WordView"
import { dropInBlank, setBlank, whereInWord, wordOf } from "@/lib/design"
import { plural } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

import { AskClaude } from "./ask-claude"
import { type Editor, EditorContext, type Selected, WordContext, type WordEditor } from "./context"
import { isDragged } from "./drag"
import { FilePanel } from "./file-panel"
import { BottomBar, Frame, Result, Settings, useSetup, useZoom } from "./frame"
import { QuestionList } from "./question-list"
import { marks, repeatText } from "./word-marks"
import { BlankPanel, SubmissionsPanel } from "./word-panels"

const route = getRouteApi("/reports/$id/design")

type Tab = "blank" | "submissions" | "file"

const tabs: { value: Tab; label: string }[] = [
  { value: "blank", label: "Blank" },
  { value: "submissions", label: "Submissions" },
  { value: "file", label: "File" },
]

const autos: Auto[] = ["rowNumber", "count", "inRows", "today"]

export function WordDesigner({ report, form, view }: { report: Report; form: FormDetail; view: WordView }) {
  const setup = useSetup(report, form)
  const { history, catalog, mode, setMode } = setup
  const { design, change } = history
  const [tab, setTab] = useState<Tab>(route.useSearch().tab ?? "blank")
  const [selected, setSelected] = useState<Selected | null>(null)
  // As wide as there is room for, until someone chooses a size.
  const [room, setRoom] = useState(Number.POSITIVE_INFINITY)
  const [zoom, changeZoom] = useZoom("zoom.word", Math.max(0.5, Math.min(1, Math.floor((room / paperWidth(view)) * 100) / 100)))
  const word = wordOf(design)

  const used = useMemo(() => new Map([...whereInWord(word)].map(([key, n]) => [key, n > 1 ? `${n}×` : "✓"])), [word])
  const select = (what: Selected) => {
    setSelected(what)
    setTab("blank")
  }

  const place = (part: Part, id: string) => {
    const blank = view.blanks.find((b) => b.id === id)
    if (!blank) return
    const question = part.kind === "field" ? catalog.byKey.get(part.key) : undefined
    select({ blank: id })
    if (blank.picture && question?.field.kind !== "photo") return toast.problem(new Error("Here is a picture. Only a question with a photo can go into it."))
    const done = dropInBlank(design, view, blank, part, question)
    change(() => done.design)
    const around = done.repeated && view.parts.find((p) => p.id === blank.part)
    if (around && done.repeated) toast.done(repeatText(around, done.repeated, catalog, design.language))
  }
  const put = (part: Part) => {
    if (mode === "result") setMode("setup")
    if (selected && "blank" in selected) place(structuredClone(part), selected.blank)
    else toast.done("Click a blank first", { description: "Then click the question again, or drag it onto the blank." })
  }

  const editor: Editor = { report, design, change, catalog, languages: form.schema.languages, used, autos, put }
  const inWord: WordEditor = { view, word, selected, select, clear: (id) => change((d) => setBlank(d, id, [])) }
  // The same name in several places is one blank to fill.
  const texts = [...new Map(view.blanks.filter((b) => !b.picture).map((b) => [b.id, b])).keys()]
  const filled = texts.filter((id) => word.blanks[id]).length
  return (
    <EditorContext value={editor}>
      <WordContext value={inWord}>
        <Frame setup={setup} ready>
          {mode === "result" ? (
            <Result report={report} design={design}>
              {(preview) =>
                preview.word && (
                  <>
                    <Desk onRoom={setRoom}>
                      <WordPaper view={preview.word} zoom={zoom} />
                    </Desk>
                    <BottomBar zoom={zoom} onZoom={changeZoom}>
                      <span {...stylex.props(styles.count)}>Close to how Word shows it, without the breaks between its pages.</span>
                    </BottomBar>
                  </>
                )
              }
            </Result>
          ) : (
            <div {...stylex.props(styles.body)}>
              <QuestionList />
              <div {...stylex.props(styles.center)}>
                <Desk onPlace={place} onRoom={setRoom}>
                  <WordPaper view={view} marks={marks} zoom={zoom} />
                </Desk>
                <BottomBar zoom={zoom} onZoom={changeZoom}>
                  <span {...stylex.props(styles.count)}>
                    <i {...stylex.props(styles.sample, styles.byApp)} /> {plural(filled, "blank")} filled by the app
                    <i {...stylex.props(styles.sample, styles.byYou)} /> {texts.length - filled} you write each time
                  </span>
                  {filled < texts.length && <AskClaude />}
                </BottomBar>
              </div>
              <Settings tabs={tabs} tab={tab} onTab={setTab}>
                {tab === "blank" && <BlankPanel />}
                {tab === "submissions" && <SubmissionsPanel />}
                {tab === "file" && <FilePanel />}
              </Settings>
            </div>
          )}
        </Frame>
      </WordContext>
    </EditorContext>
  )
}

/** So that a question does not have to hit a short blank exactly. */
const NEAR = 26

/** Where the paper lies. With `onPlace`, questions can be dropped onto its blanks. */
function Desk({ onPlace, onRoom, children }: { onPlace?: (part: Part, blank: string) => void; onRoom: (width: number) => void; children: ReactNode }) {
  const desk = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!desk.current) return
    const watch = new ResizeObserver(([e]) => e && onRoom(e.contentRect.width))
    watch.observe(desk.current)
    return () => watch.disconnect()
  }, [onRoom])
  const over = useRef<string | null>(null)
  // On the blanks themselves: drawing the paper again while the pointer moves would be slow.
  const mark = useEffectEvent((blank: string | null) => {
    if (blank === over.current) return
    over.current = blank
    for (const e of desk.current?.querySelectorAll<HTMLElement>("[data-blank]") ?? []) e.toggleAttribute("data-over", e.dataset.blank === blank)
  })
  const at = useEffectEvent((x: number, y: number): string | null => {
    let [best, near]: [string | null, number] = [null, NEAR]
    for (const e of desk.current?.querySelectorAll<HTMLElement>("[data-blank]") ?? []) {
      for (const r of e.getClientRects()) {
        const away = Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom))
        if (away < near) [best, near] = [e.dataset.blank ?? null, away]
      }
    }
    return best
  })
  const dropped = useEffectEvent((data: Record<string | symbol, unknown>, blank: string | null) => {
    if (blank && isDragged(data) && data.type === "part") onPlace?.(structuredClone(data.part), blank)
  })
  const takes = !!onPlace
  useEffect(() => {
    const element = desk.current
    if (!element || !takes) return
    const canDrop = ({ source }: { source: { data: Record<string | symbol, unknown> } }) => isDragged(source.data) && source.data.type === "part"
    return combine(
      dropTargetForElements({
        element,
        canDrop,
        onDrag: ({ location }) => mark(at(location.current.input.clientX, location.current.input.clientY)),
        onDragLeave: () => mark(null),
        onDrop: ({ source, location }) => {
          mark(null)
          dropped(source.data, at(location.current.input.clientX, location.current.input.clientY))
        },
      }),
      autoScrollForElements({ element, canScroll: canDrop }),
    )
  }, [takes])
  return (
    <div ref={desk} {...stylex.props(styles.desk)}>
      {children}
    </div>
  )
}

const styles = stylex.create({
  body: { display: "flex", flexGrow: 1, minHeight: 0 },
  center: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, minHeight: 0 },
  desk: { display: "flex", flexGrow: 1, alignItems: "flex-start", minHeight: 0, overflow: "auto", padding: space[4], outline: "none", backgroundColor: `color-mix(in oklch, ${colors.muted} 70%, ${colors.background})` },
  count: { display: "flex", flexGrow: 1, alignItems: "center", gap: space[1.5], minWidth: 0, overflow: "hidden", paddingInlineStart: space[2], fontSize: font.xs, whiteSpace: "nowrap", color: colors.mutedForeground },
  sample: { flexShrink: 0, width: 12, height: 12, borderRadius: 3 },
  byApp: { backgroundColor: "#bfe3cc" },
  byYou: { marginInlineStart: space[3], backgroundColor: "#fbe0a0" },
})
