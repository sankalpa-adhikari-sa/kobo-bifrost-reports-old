// The files a report makes when it is not one for all: which of them, and what is different in each.
import * as stylex from "@stylexjs/stylex"
import { ArrowDownToLine } from "lucide-react"
import { type ClipboardEvent, type KeyboardEvent, memo, useMemo, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Checkbox, Input, SearchInput, Select } from "@/components/ui/controls"
import { IconButton } from "@/components/ui/icon-button"
import { Panel } from "@/components/ui/page"
import type { Ask } from "@/lib/bindings/Ask"
import type { AskFile } from "@/lib/bindings/AskFile"
import type { WordDesign } from "@/lib/bindings/WordDesign"
import { type FileColumn, fileColumns, pasteRows } from "@/lib/design"
import { plural } from "@/lib/format"
import { colors, font, space } from "@/styles/tokens.stylex"

/** With fewer, everything is on the screen anyway. */
const MANY = 10

type Change = (change: (word: WordDesign) => Partial<WordDesign>, tag?: string) => void

export function Files({ files, asks, word, change }: { files: readonly AskFile[]; asks: readonly Ask[]; word: WordDesign; change: Change }) {
  const [search, setSearch] = useState("")
  const table = useRef<HTMLTableElement>(null)
  const columns = useMemo(() => fileColumns(asks), [asks])
  const wanted = search.trim().toLocaleLowerCase()
  const shown = wanted ? files.filter((f) => `${f.name} ${f.about}`.toLocaleLowerCase().includes(wanted)) : files
  const on = (file: AskFile) => !word.without.includes(file.path)
  const count = files.filter(on).length

  const choose = (paths: readonly string[], make: boolean) =>
    change((w) => {
      const others = w.without.filter((p) => !paths.includes(p))
      return { without: make ? others : [...others, ...paths] }
    })
  const write = (path: string, text: string) => change((w) => ({ written: { ...w.written, [path]: text } }), `write-${path}`)
  const paste = (e: ClipboardEvent, row: number, column: number) => {
    const text = e.clipboardData.getData("text/plain")
    if (!/[\t\n]./.test(text)) return
    e.preventDefault()
    change((w) => {
      const now = shown.map((f) => columns.map((c) => w.written[f.path + c.name] ?? ""))
      const next = pasteRows(now, text, row, column, columns.length)
      return { written: { ...w.written, ...Object.fromEntries(shown.flatMap((f, r) => columns.map((c, i) => [f.path + c.name, next[r]?.[i] ?? ""]))) } }
    })
  }
  const first = (column: string) => shown.filter(on).map((f) => word.written[f.path + column]?.trim()).find(Boolean)
  const sameForAll = (column: string, text: string) => change((w) => ({ written: { ...w.written, ...Object.fromEntries(shown.filter(on).map((f) => [f.path + column, text])) } }))
  // As in Excel: down the column.
  const move = (e: KeyboardEvent, row: number, column: number) => {
    const by = e.key === "ArrowUp" ? -1 : e.key === "ArrowDown" || (e.key === "Enter" && !e.nativeEvent.isComposing) ? 1 : 0
    const next = by && table.current?.querySelector<HTMLInputElement>(`[data-at="${row + by}-${column}"]`)
    if (!next) return
    e.preventDefault()
    next.focus()
    next.select()
  }
  // The rows are drawn again only when something of their own changed.
  const act = useRef({ choose, write, paste, move })
  act.current = { choose, write, paste, move }

  return (
    <Panel
      title="Files"
      about={`${count.toLocaleString("en")} of ${plural(files.length, "file")} will be made`}
      tools={
        <>
          {files.length > MANY && <SearchInput label="Search names" value={search} onChange={setSearch} />}
          <Button size="sm" variant="ghost" disabled={shown.every(on)} onClick={() => choose(shown.map((f) => f.path), true)}>
            Choose all
          </Button>
          <Button size="sm" variant="ghost" disabled={!shown.some(on)} onClick={() => choose(shown.map((f) => f.path), false)}>
            Choose none
          </Button>
        </>
      }
    >
      {shown.length === 0 ? (
        <p {...stylex.props(styles.none)}>No name matches “{search.trim()}”.</p>
      ) : columns.length === 0 ? (
        <div {...stylex.props(styles.list, styles.scroll)}>
          {shown.map((f) => (
            <Checkbox key={f.path} label={<Name file={f} />} checked={on(f)} onChange={(make) => choose([f.path], make)} />
          ))}
        </div>
      ) : (
        <>
          <div {...stylex.props(styles.scroll)}>
            <table ref={table} {...stylex.props(styles.table)}>
              <thead>
                <tr>
                  <th {...stylex.props(styles.head)}>For</th>
                  {columns.map((c) => {
                    const text = first(c.name)
                    return (
                      <th key={c.name} {...stylex.props(styles.head)}>
                        <span {...stylex.props(styles.column)}>
                          {c.label}
                          {text && shown.length > 1 && (
                            <IconButton variant="ghost" icon={ArrowDownToLine} label={`Write “${text.length > 24 ? `${text.slice(0, 24)}…` : text}” in all rows`} onClick={() => sameForAll(c.name, text)} />
                          )}
                        </span>
                      </th>
                    )
                  })}
                </tr>
              </thead>
              <tbody>
                {shown.map((f, n) => (
                  <Row key={f.path} file={f} n={n} on={on(f)} columns={columns} values={columns.map((c) => word.written[f.path + c.name] ?? "").join("\n")} act={act} />
                ))}
              </tbody>
            </table>
          </div>
          <p {...stylex.props(styles.hint)}>You can also paste a column from Excel. The rows must be in the same order.</p>
        </>
      )}
    </Panel>
  )
}

type Act = {
  choose: (paths: readonly string[], make: boolean) => void
  write: (path: string, text: string) => void
  paste: (e: ClipboardEvent, row: number, column: number) => void
  move: (e: KeyboardEvent, row: number, column: number) => void
}

function Name({ file }: { file: AskFile }) {
  return (
    <>
      {file.name}
      {file.about && <span {...stylex.props(styles.about)}>{file.about}</span>}
    </>
  )
}

/** `values`: joined by line ends, which these fields cannot have, so that equal ones are equal. */
const Row = memo(function Row({ file, n, on, columns, values, act }: { file: AskFile; n: number; on: boolean; columns: readonly FileColumn[]; values: string; act: { current: Act } }) {
  const texts = values.split("\n")
  return (
    <tr>
      <td {...stylex.props(styles.cell, styles.name)}>
        <Checkbox label={<Name file={file} />} checked={on} onChange={(make) => act.current.choose([file.path], make)} />
      </td>
      {columns.map((c, i) => {
        const path = file.path + c.name
        const label = `${c.label}, ${file.name}`
        const value = texts[i] ?? ""
        return (
          <td key={c.name} {...stylex.props(styles.cell)}>
            {c.choices.length > 0 ? (
              <Select aria-label={label} disabled={!on} value={value} onChange={(text) => act.current.write(path, text)} options={[{ value: "", label: "Choose…" }, ...c.choices.map((x) => ({ value: x, label: x }))]} />
            ) : (
              <Input
                aria-label={label}
                data-at={`${n}-${i}`}
                disabled={!on}
                value={value}
                onValueChange={(text) => act.current.write(path, text)}
                onPaste={(e) => act.current.paste(e, n, i)}
                onKeyDown={(e) => act.current.move(e, n, i)}
              />
            )}
          </td>
        )
      })}
    </tr>
  )
})

const styles = stylex.create({
  scroll: { maxHeight: 460, overflow: "auto" },
  list: { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(240px, 1fr))", columnGap: space[4], rowGap: space[2.5], padding: space[4] },
  table: { width: "100%", borderCollapse: "separate", borderSpacing: 0, paddingInline: space[3], paddingBottom: space[2] },
  head: { position: "sticky", top: 0, zIndex: 1, paddingInline: space[1], paddingTop: space[3], paddingBottom: space[1.5], fontSize: font.ui, fontWeight: 500, textAlign: "start", backgroundColor: colors.card },
  column: { display: "flex", alignItems: "center", gap: space[1], minHeight: 28 },
  cell: { minWidth: 130, padding: space[1] },
  name: { minWidth: 200 },
  about: { display: "block", fontSize: font.xs, color: colors.mutedForeground },
  none: { padding: space[4], fontSize: font.ui, color: colors.mutedForeground },
  hint: { paddingInline: space[4], paddingBottom: space[3], fontSize: font.xs, color: colors.mutedForeground },
})
