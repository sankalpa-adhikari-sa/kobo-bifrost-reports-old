// Around the paper, for Excel and Word files alike: the tools at the top, the settings on the
// right, and the finished file.
import * as stylex from "@stylexjs/stylex"
import { useHotkey } from "@tanstack/react-hotkeys"
import { keepPreviousData, useQueries, useQuery } from "@tanstack/react-query"
import { getRouteApi } from "@tanstack/react-router"
import { Eye, Redo2, SlidersHorizontal, Undo2, ZoomIn, ZoomOut } from "lucide-react"
import { type ReactNode, useMemo, useState } from "react"

import { HeaderTools } from "@/components/app-header"
import { fileKind } from "@/components/file-kind"
import { useRun } from "@/components/run"
import { Button } from "@/components/ui/button"
import { Segmented } from "@/components/ui/controls"
import { Notice, ProblemNotice, ProgressBar } from "@/components/ui/feedback"
import { IconButton } from "@/components/ui/icon-button"
import { toast } from "@/components/ui/toast"
import { queries } from "@/lib/api"
import type { Design } from "@/lib/bindings/Design"
import type { FormDetail } from "@/lib/bindings/FormDetail"
import type { Preview } from "@/lib/bindings/Preview"
import type { Report } from "@/lib/bindings/Report"
import { sheetFields } from "@/lib/design"
import { catalogOf, groupsOf } from "@/lib/questions"
import { colors, font, space } from "@/styles/tokens.stylex"

import { useDesignHistory } from "./history"
import { SidePanel, StripButton } from "./side-panel"

const route = getRouteApi("/reports/$id/design")

export type Mode = "setup" | "result"

/** The questions of a report's form and of the forms linked to it. */
export function useCatalog(form: FormDetail, { language, links }: Pick<Design, "language" | "links">) {
  const linked = useQueries({ queries: links.map((l) => queries.form(l.formUid)) })
  return useMemo(() => catalogOf([...groupsOf(form, language), ...links.flatMap((l, i) => (linked[i]?.data ? groupsOf(linked[i].data, language, l) : []))]), [form, language, links, linked])
}

export function useSetup(report: Report, form: FormDetail) {
  const history = useDesignHistory(report.info.id, report.design)
  const [mode, setMode] = useState<Mode>(route.useSearch().view ?? "setup")
  const catalog = useCatalog(form, history.design)
  return { report, history, catalog, mode, setMode }
}

/** `ready`: a file can be made. */
export function Frame({ setup, ready, children }: { setup: ReturnType<typeof useSetup>; ready: boolean; children: ReactNode }) {
  const { report, history, mode, setMode } = setup
  const run = useRun()
  const { name: kind, icon } = fileKind(report.info.word)
  const start = async () => {
    await history.flush()
    // A field may have been added or taken out just now.
    run({ ...report.info, asks: report.info.word || sheetFields(history.design).length > 0 })
  }
  useHotkey("Mod+Z", () => history.undo?.(), { ignoreInputs: true })
  useHotkey("Mod+Shift+Z", () => history.redo?.(), { ignoreInputs: true })
  useHotkey("Mod+Y", () => history.redo?.(), { ignoreInputs: true })
  useHotkey("Mod+S", () => void history.flush().then(() => toast.done("Everything is saved")))
  return (
    <div {...stylex.props(styles.page)}>
      <HeaderTools>
        <span aria-live="polite" {...stylex.props(styles.saved)}>
          {history.saving ? "Saving…" : "Saved"}
        </span>
        <IconButton variant="ghost" icon={Undo2} label="Undo" shortcut="Mod+Z" disabled={!history.undo} onClick={() => history.undo?.()} />
        <IconButton variant="ghost" icon={Redo2} label="Redo" shortcut="Mod+Shift+Z" disabled={!history.redo} onClick={() => history.redo?.()} />
        <Segmented
          label="View"
          value={mode}
          onChange={setMode}
          options={[
            { value: "setup", label: "Set up", icon: SlidersHorizontal },
            { value: "result", label: "See the result", icon: Eye },
          ]}
        />
        <Button variant="primary" size="sm" icon={icon} disabled={!ready} onClick={() => void start()}>
          Create {kind} file
        </Button>
      </HeaderTools>
      {children}
    </div>
  )
}

/** The panel on the right, with a tab for each kind of setting. */
export function Settings<T extends string>({ tabs, tab, onTab, children }: { tabs: readonly { value: T; label: string }[]; tab: T; onTab: (tab: T) => void; children: ReactNode }) {
  return (
    <SidePanel
      side="right"
      label="Settings"
      shortcut="]"
      width={312}
      strip={tabs.map((t) => (
        <StripButton key={t.value} side="right" onClick={() => onTab(t.value)}>
          {t.label}
        </StripButton>
      ))}
    >
      <div {...stylex.props(styles.tabs)}>
        <Segmented full label="Settings of" value={tab} onChange={onTab} options={tabs} />
      </div>
      <div {...stylex.props(styles.panelBody)}>{children}</div>
    </SidePanel>
  )
}

/** The first file as it would be made now, from the answers downloaded last. */
export function Result({ report, design, children }: { report: Report; design: Design; children: (preview: Preview) => ReactNode }) {
  const preview = useQuery({ ...queries.preview(report.info.id, design), placeholderData: keepPreviousData })
  const { data } = preview
  const made = data && (data.sheets.length > 0 || data.word)
  return (
    <div {...stylex.props(styles.center)}>
      {preview.isPending && (
        <div {...stylex.props(styles.pad)}>
          <ProgressBar label="Making the file…" value={null} />
        </div>
      )}
      {preview.error && (
        <div {...stylex.props(styles.pad)}>
          <ProblemNotice error={preview.error} action={<Button onClick={() => void preview.refetch()}>Try again</Button>} />
        </div>
      )}
      {data && !preview.error && (
        <>
          <p {...stylex.props(styles.note)}>
            {made ? (
              <>
                <b {...stylex.props(styles.fileName)}>{data.fileName}</b>
                {data.outcome.used} of {data.outcome.total} submissions{data.moreFiles && ", in several files. This is the first one"}. Made from the answers downloaded last time.
              </>
            ) : data.outcome.total === 0 ? (
              "This form has no submissions yet."
            ) : (
              "No submission matches the conditions of this report."
            )}
          </p>
          {data.outcome.warnings.length > 0 && (
            <div {...stylex.props(styles.pad)}>
              <Notice tone="warn">
                {data.outcome.warnings.map((w) => (
                  <p key={w}>{w}</p>
                ))}
              </Notice>
            </div>
          )}
          {children(data)}
        </>
      )}
    </div>
  )
}

const ZOOMS = [0.5, 0.65, 0.8, 1, 1.25, 1.5]

/** Excel and Word files keep a size each. */
export function useZoom(key: string, usual: number) {
  const [chosen, setChosen] = useState(() => Number(localStorage.getItem(key)) || null)
  const zoom = chosen ?? usual
  const change = (step: number) => {
    const next = step === 0 ? null : (step > 0 ? ZOOMS.find((z) => z > zoom + 0.01) : ZOOMS.findLast((z) => z < zoom - 0.01)) ?? zoom
    setChosen(next)
    if (next) localStorage.setItem(key, String(next))
    else localStorage.removeItem(key)
  }
  return [zoom, change] as const
}

/** The line under the paper, with the size at its end. */
export function BottomBar({ zoom, onZoom, children }: { zoom: number; onZoom: (step: number) => void; children: ReactNode }) {
  return (
    <div {...stylex.props(styles.bottom)}>
      {children}
      <IconButton variant="ghost" icon={ZoomOut} label="Smaller" side="top" onClick={() => onZoom(-1)} />
      <button type="button" title="Back to the usual size" onClick={() => onZoom(0)} {...stylex.props(styles.zoom)}>
        {Math.round(zoom * 100)}%
      </button>
      <IconButton variant="ghost" icon={ZoomIn} label="Larger" side="top" onClick={() => onZoom(1)} />
    </div>
  )
}

const styles = stylex.create({
  page: { display: "flex", flexDirection: "column", height: "100%" },
  saved: { marginInlineEnd: space[1], fontSize: font.xs, color: colors.mutedForeground },
  tabs: { paddingTop: 8, paddingInlineStart: 38, paddingInlineEnd: space[3] },
  panelBody: { flexGrow: 1, minHeight: 0, overflowY: "auto", padding: space[3], paddingTop: space[4] },
  center: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, minHeight: 0 },
  note: { display: "flex", flexWrap: "wrap", alignItems: "center", gap: space[2], minHeight: 38, flexShrink: 0, paddingInline: space[3], paddingBlock: space[1], fontSize: font.ui, color: colors.mutedForeground, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: colors.border },
  fileName: { fontWeight: 600, color: colors.foreground },
  pad: { padding: space[3] },
  bottom: { display: "flex", alignItems: "center", gap: space[1], flexShrink: 0, height: 38, paddingInline: space[2], borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: colors.border },
  zoom: { width: 40, textAlign: "center", fontSize: font.xs, cursor: "pointer", color: { default: colors.mutedForeground, ":hover": colors.foreground }, fontVariantNumeric: "tabular-nums" },
})
