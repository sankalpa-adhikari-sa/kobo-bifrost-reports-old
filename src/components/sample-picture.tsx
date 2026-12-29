import * as stylex from "@stylexjs/stylex"

import { font, radius, shadows, space } from "@/styles/tokens.stylex"

const LINE = "#d9d9d9"

const columns = stylex.create({
  number: { flexShrink: 0, width: 44, justifyContent: "center" },
  name: { flexGrow: 3, flexBasis: 0 },
  age: { flexShrink: 0, width: 56, justifyContent: "center" },
  needs: { flexGrow: 4, flexBasis: 0, borderInlineEndWidth: 0 },
})
const widths = [columns.number, columns.name, columns.age, columns.needs]

const rows = [
  ["1", "Sita Sharma", "34", "Water filter"],
  ["2", "John Okello", "51", "Blanket"],
  ["3", "Ana Torres", "28", "School books"],
]

/** What the app does, in one picture: a submission becomes the next row of an Excel file. Paper stays white in the dark, as in the setup. */
export function SamplePicture() {
  return (
    <div aria-hidden {...stylex.props(styles.sheet)}>
      <div {...stylex.props(styles.row, styles.letters)}>
        <span {...stylex.props(styles.number)} />
        {["A", "B", "C", "D"].map((c, i) => (
          <span key={c} {...stylex.props(styles.cell, styles.letter, widths[i])}>
            {c}
          </span>
        ))}
      </div>
      <div {...stylex.props(styles.row)}>
        <span {...stylex.props(styles.number)}>1</span>
        <span {...stylex.props(styles.cell, styles.title)}>People who asked for support</span>
      </div>
      <div {...stylex.props(styles.row)}>
        <span {...stylex.props(styles.number)}>2</span>
        {["No.", "Name", "Age", "Needs"].map((c, i) => (
          <span key={c} {...stylex.props(styles.cell, styles.heading, widths[i])}>
            {c}
          </span>
        ))}
      </div>
      {rows.map((cells, n) => (
        <div key={n} {...stylex.props(styles.row, n === rows.length - 1 && styles.latest)}>
          <span {...stylex.props(styles.number)}>{n + 3}</span>
          {cells.map((c, i) => (
            <span key={i} {...stylex.props(styles.cell, widths[i])}>
              {c}
            </span>
          ))}
          {n === rows.length - 1 && <span {...stylex.props(styles.tag)}>New submission</span>}
        </div>
      ))}
      {[6, 7].map((n) => (
        <div key={n} {...stylex.props(styles.row)}>
          <span {...stylex.props(styles.number)}>{n}</span>
          {widths.map((w, i) => (
            <span key={i} {...stylex.props(styles.cell, w)} />
          ))}
        </div>
      ))}
    </div>
  )
}

const styles = stylex.create({
  sheet: { position: "relative", borderRadius: radius.lg, overflow: "hidden", color: "#111", backgroundColor: "white", fontSize: font.ui, boxShadow: shadows.menu, userSelect: "none" },
  row: { position: "relative", display: "flex", height: 32, borderBottomWidth: { default: 1, ":last-child": 0 }, borderBottomStyle: "solid", borderBottomColor: LINE },
  letters: { height: 24, backgroundColor: "#f3f3f1" },
  letter: { justifyContent: "center", fontSize: font.xxs, color: "#5c5c58" },
  number: { display: "grid", placeItems: "center", flexShrink: 0, width: 32, fontSize: font.xxs, color: "#5c5c58", backgroundColor: "#f3f3f1", borderInlineEndWidth: 1, borderInlineEndStyle: "solid", borderInlineEndColor: LINE },
  cell: { display: "flex", alignItems: "center", minWidth: 0, paddingInline: space[2], whiteSpace: "nowrap", borderInlineEndWidth: 1, borderInlineEndStyle: "solid", borderInlineEndColor: LINE },
  title: { flexGrow: 1, borderInlineEndWidth: 0, justifyContent: "center", fontWeight: 600 },
  heading: { fontWeight: 600, backgroundColor: "#f8f8f6" },
  latest: { backgroundColor: "#e6f4ea" },
  tag: { position: "absolute", insetInlineEnd: 8, top: 25, zIndex: 1, paddingInline: 8, borderRadius: radius.full, fontSize: font.xxs, fontWeight: 500, lineHeight: "20px", color: "white", backgroundColor: "#1f7a45" },
})
