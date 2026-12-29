// Draws a Word file closely enough to recognise it and to find a place in it, as one long page.
// The paper stays white in dark mode: the colours in the file were chosen for it.
import * as stylex from "@stylexjs/stylex"
import { Image } from "lucide-react"
import { type ComponentType, type CSSProperties, memo, type ReactNode } from "react"

import type { BlankView } from "@/lib/bindings/BlankView"
import type { Block } from "@/lib/bindings/Block"
import type { Look } from "@/lib/bindings/Look"
import type { PartView } from "@/lib/bindings/PartView"
import type { TableBlock } from "@/lib/bindings/TableBlock"
import type { TextBlock } from "@/lib/bindings/TextBlock"
import type { WordView } from "@/lib/bindings/WordView"
import { radius } from "@/styles/tokens.stylex"

/** What takes the place of a template's blanks, and stands above its parts. */
export type Marks = {
  Blank: ComponentType<{ blank: BlankView; style: CSSProperties; children?: ReactNode }>
  Part: ComponentType<{ part: PartView }>
}

export const paperWidth = (view: WordView) => view.width + 2 * MARGIN

type Drawn = { view: WordView; marks?: Marks }

/** Drawn again only for another file or size: the marks look after themselves. */
export const WordPaper = memo(function WordPaper({ view, marks, zoom }: Drawn & { zoom: number }) {
  const drawn = { view, marks }
  return (
    <div {...stylex.props(styles.paper)} style={{ width: paperWidth(view), zoom }}>
      {view.header.length > 0 && (
        <div {...stylex.props(styles.header)}>
          <Blocks blocks={view.header} {...drawn} />
        </div>
      )}
      <Blocks blocks={view.body} {...drawn} />
      {view.footer.length > 0 && (
        <div {...stylex.props(styles.footer)}>
          <Blocks blocks={view.footer} {...drawn} />
        </div>
      )}
    </div>
  )
})

function Blocks({ blocks, ...drawn }: Drawn & { blocks: readonly Block[] }) {
  return blocks.map((b, i) => {
    if (b.kind === "text") return <Text key={i} block={b} {...drawn} />
    if (b.kind === "table") return <Table key={i} table={b} {...drawn} />
    return (
      <div key={i} {...stylex.props(drawn.marks && styles.part)}>
        <PartMark id={b.id} {...drawn} />
        <Blocks blocks={b.blocks} {...drawn} />
      </div>
    )
  })
}

function PartMark({ id, view, marks }: Drawn & { id: string }) {
  const part = view.parts.find((p) => p.id === id)
  return marks && part ? <marks.Part part={part} /> : null
}

const lookOf = (look: Look): CSSProperties => ({
  fontSize: look.size,
  fontWeight: look.bold ? 700 : undefined,
  fontStyle: look.italic ? "italic" : undefined,
  textDecorationLine: look.underline ? "underline" : undefined,
  color: look.color ?? undefined,
  backgroundColor: look.marked ? "#fff2a8" : undefined,
})

function Text({ block, view, marks }: Drawn & { block: TextBlock }) {
  const { align, space, indent, pieces, newPage } = block
  return (
    <p
      {...stylex.props(styles.text, newPage && styles.newPage)}
      style={{ textAlign: align, marginTop: newPage ? undefined : space[0], marginBottom: space[1], paddingInlineStart: indent[0], textIndent: indent[1] }}
    >
      {pieces.map((p, i) => {
        if (p.kind === "text") {
          return (
            <span key={i} style={lookOf(p.look)}>
              {p.text}
            </span>
          )
        }
        if (p.kind === "blank") {
          const blank = view.blanks[p.blank]
          return blank && marks ? <marks.Blank key={i} blank={blank} style={{ ...lookOf(p.look), color: undefined, backgroundColor: undefined }} /> : null
        }
        const blank = p.blank === null ? undefined : view.blanks[p.blank]
        const address = p.picture === null ? undefined : view.pictures[p.picture]
        const size = { width: p.width || undefined, aspectRatio: p.width && p.height ? `${p.width} / ${p.height}` : undefined }
        const picture = address ? (
          <img src={address} alt="" {...stylex.props(styles.picture)} style={size} />
        ) : (
          <span {...stylex.props(styles.picture, styles.noPicture)} style={size}>
            <Image size={20} aria-hidden />
          </span>
        )
        return blank && marks ? (
          <marks.Blank key={i} blank={blank} style={{}}>
            {picture}
          </marks.Blank>
        ) : (
          <span key={i}>{picture}</span>
        )
      })}
      {pieces.length === 0 && <br />}
    </p>
  )
}

function Table({ table, ...drawn }: Drawn & { table: TableBlock }) {
  const { columns, lines, rows } = table
  return (
    <table {...stylex.props(styles.table)}>
      <colgroup>
        {columns.map((c, i) => (
          <col key={i} style={{ width: `${c * 100}%` }} />
        ))}
      </colgroup>
      <tbody>
        {rows.map((r, i) => {
          const starts = !!drawn.marks && !!r.part && rows[i - 1]?.part !== r.part
          return [
            starts && r.part && (
              <tr key={`${i}-mark`}>
                <td colSpan={Math.max(1, columns.length)}>
                  <PartMark id={r.part} {...drawn} />
                </td>
              </tr>
            ),
            <tr key={i}>
              {r.cells.map((c, n) => (
                <td
                  key={n}
                  colSpan={c.columns}
                  rowSpan={c.rows}
                  {...stylex.props(styles.cell, lines && styles.lines, c.middle && styles.middle, !!drawn.marks && !!r.part && styles.repeated)}
                  style={c.color ? { backgroundColor: c.color } : undefined}
                >
                  <Blocks blocks={c.blocks} {...drawn} />
                </td>
              ))}
            </tr>,
          ]
        })}
      </tbody>
    </table>
  )
}

const MARGIN = 40

const styles = stylex.create({
  paper: {
    flexShrink: 0,
    marginInline: "auto",
    paddingBlock: 48,
    paddingInline: MARGIN,
    borderRadius: 4,
    backgroundColor: "white",
    color: "#111",
    boxShadow: "0 0 0 1px rgb(0 0 0 / 0.08), 0 2px 10px rgb(0 0 0 / 0.08)",
    colorScheme: "light",
  },
  header: { marginBottom: 24, opacity: 0.75 },
  footer: { marginTop: 32, paddingTop: 8, borderTopWidth: 1, borderTopStyle: "solid", borderTopColor: "#ddd", opacity: 0.75 },
  text: { fontSize: 15, lineHeight: 1.5, whiteSpace: "pre-wrap", overflowWrap: "anywhere", tabSize: 6 },
  newPage: { marginTop: 40, paddingTop: 40, borderTopWidth: 1, borderTopStyle: "dashed", borderTopColor: "#bbb" },
  table: { width: "100%", marginBlock: 6, borderCollapse: "collapse", tableLayout: "fixed" },
  cell: { paddingInline: 6, paddingBlock: 3, verticalAlign: "top" },
  middle: { verticalAlign: "middle" },
  lines: { borderWidth: 1, borderStyle: "solid", borderColor: "#444" },
  repeated: { backgroundColor: "#f3faf5" },
  part: { marginInline: -18, paddingInline: 16, marginBlock: 10, paddingBlock: 6, borderWidth: 2, borderStyle: "dashed", borderColor: "#b9dcc6", borderRadius: radius.lg },
  picture: { display: "inline-block", maxWidth: "100%", verticalAlign: "bottom" },
  noPicture: { display: "inline-flex", alignItems: "center", justifyContent: "center", minWidth: 60, minHeight: 40, backgroundColor: "#f1f1f1", color: "#777" },
})
