import { Combobox } from "@base-ui/react/combobox"
import * as stylex from "@stylexjs/stylex"
import { Check, ChevronDown, Search } from "lucide-react"
import type { ReactElement } from "react"
import { useMemo } from "react"

import { menu } from "@/components/ui/menu-styles"
import { popupWithHotkeys } from "@/components/ui/overlay-hotkeys"
import type { Catalog, Question } from "@/lib/questions"
import { colors, font, radius, space } from "@/styles/tokens.stylex"

import { KindIcon } from "./kind-icon"

type Props = {
  catalog: Catalog
  value: string | null
  onChange: (key: string | null) => void
  placeholder?: string
  /** Adds a first entry that means "nothing", with this text. */
  none?: string
  only?: (question: Question) => boolean
  "aria-label"?: string
  /** Something else to press than a text control. */
  trigger?: ReactElement
}

const NONE = "\0none"

/** Chooses one of a form's questions, by typing a part of it. */
export function QuestionPicker({ catalog, value, onChange, placeholder = "Choose a question", none, only, trigger, ...props }: Props) {
  const { items, labels } = useMemo(() => {
    const labels = new Map<string, Question>()
    const items = catalog.groups
      .map((g) => ({ value: g.id, title: g.title, items: g.questions.filter((q) => !only || only(q)).map((q) => q.key) }))
      .filter((g) => g.items.length > 0)
    for (const [key, q] of catalog.byKey) labels.set(key, q)
    if (none) items.unshift({ value: NONE, title: "", items: [NONE] })
    return { items, labels }
  }, [catalog, only, none])

  const text = (key: string) => (key === NONE ? (none ?? "") : (labels.get(key)?.label ?? key.split("/").at(-1) ?? key))
  const current = value ? text(value) : none
  return (
    <Combobox.Root
      items={items}
      value={value ?? (none ? NONE : null)}
      onValueChange={(next) => onChange(next === NONE ? null : (next as string | null))}
      itemToStringLabel={(key: string) => `${text(key)} ${labels.get(key)?.field.name ?? ""}`}
    >
      {trigger ? (
        <Combobox.Trigger render={trigger} />
      ) : (
        <Combobox.Trigger aria-label={props["aria-label"]} {...stylex.props(styles.trigger)}>
          <span {...stylex.props(styles.value, !value && styles.placeholder)}>{current ?? placeholder}</span>
          <ChevronDown size={14} aria-hidden {...stylex.props(styles.faint)} />
        </Combobox.Trigger>
      )}
      <Combobox.Portal>
        <Combobox.Positioner sideOffset={4} align="start" {...stylex.props(menu.positioner)}>
          <Combobox.Popup render={popupWithHotkeys} {...stylex.props(menu.popup, styles.popup)}>
            <div {...stylex.props(menu.search, styles.search)}>
              <Search size={14} aria-hidden {...stylex.props(styles.faint)} />
              <Combobox.Input placeholder="Search" {...stylex.props(menu.input)} />
            </div>
            <Combobox.Empty>
              <div {...stylex.props(styles.empty)}>No question matches.</div>
            </Combobox.Empty>
            <Combobox.List {...stylex.props(styles.list)}>
              {(group: { value: string; title: string; items: string[] }) => (
                <Combobox.Group key={group.value} items={group.items}>
                  {group.title && <Combobox.GroupLabel {...stylex.props(styles.group)}>{group.title}</Combobox.GroupLabel>}
                  <Combobox.Collection>
                    {(key: string) => {
                      const question = labels.get(key)
                      return (
                        <Combobox.Item key={key} value={key} {...stylex.props(menu.item, styles.item)}>
                          {question && <KindIcon kind={question.field.kind} />}
                          <span {...stylex.props(styles.itemText)}>
                            <span>{text(key)}</span>
                            {question?.sample && <span {...stylex.props(styles.sample)}>{question.sample}</span>}
                          </span>
                          <Combobox.ItemIndicator {...stylex.props(styles.check)}>
                            <Check size={14} />
                          </Combobox.ItemIndicator>
                        </Combobox.Item>
                      )
                    }}
                  </Combobox.Collection>
                </Combobox.Group>
              )}
            </Combobox.List>
          </Combobox.Popup>
        </Combobox.Positioner>
      </Combobox.Portal>
    </Combobox.Root>
  )
}

const styles = stylex.create({
  trigger: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: space[2],
    width: "100%",
    minWidth: 0,
    height: 32,
    paddingInline: 10,
    borderWidth: 1,
    borderStyle: "solid",
    borderColor: { default: colors.border, ":focus-visible": colors.ring },
    borderRadius: radius.md,
    backgroundColor: colors.outlineBg,
    fontSize: font.ui,
    textAlign: "start",
    cursor: "pointer",
    outline: "none",
    boxShadow: { default: null, ":focus-visible": `0 0 0 2px color-mix(in oklch, ${colors.ring} 35%, transparent)` },
  },
  value: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  placeholder: { color: colors.mutedForeground },
  faint: { flexShrink: 0, color: colors.mutedForeground },
  popup: { display: "flex", flexDirection: "column", width: 340, overflow: "hidden", paddingBlock: 0 },
  search: { flexShrink: 0, margin: 0 },
  empty: { padding: space[3], color: colors.mutedForeground },
  list: { overflowY: "auto", padding: { default: space[1], ":is([data-empty])": 0 }, outline: "none", overscrollBehavior: "contain" },
  group: { paddingInline: space[2], paddingTop: space[2], paddingBottom: space[1], fontSize: font.xs, fontWeight: 500, color: colors.mutedForeground },
  item: { marginInline: 0 },
  itemText: { display: "flex", flexDirection: "column", flexGrow: 1, minWidth: 0, lineHeight: 1.4 },
  sample: { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: font.xs, color: colors.mutedForeground },
  check: { flexShrink: 0, color: colors.primary },
})
