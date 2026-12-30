import { ContextMenu as ContextPrimitive } from "@base-ui/react/context-menu"
import { Menu as Primitive } from "@base-ui/react/menu"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { Check, ChevronRight, Search } from "lucide-react"
import { type ReactElement, type ReactNode, useEffect, useRef } from "react"

import { menu } from "./menu-styles"
import { popupWithHotkeys } from "./overlay-hotkeys"

export type MenuEntry =
  | { label: string; icon?: LucideIcon; onClick: () => void; danger?: boolean; disabled?: boolean; /** Ticked: one of a few choices. */ on?: boolean; /** At its end, for telling it from the others. It is found by this too. */ hint?: string }
  /** Opens another menu beside it. `search`: see `Menu`. */
  | { label: string; icon?: LucideIcon; items: readonly MenuEntry[]; search?: string }
  | "separator"

function Entries({ items }: { items: readonly MenuEntry[] }) {
  return items.map((item, i) =>
    item === "separator" ? (
      <Primitive.Separator key={`line-${i}`} {...stylex.props(menu.separator)} />
    ) : "items" in item ? (
      <Found key={item.label} by={searchFor(item)}>
        <SubMenu label={item.label} icon={item.icon} style={!!searchFor(item) && styles.still(item.items.length)}>
          <Content items={item.items} search={searchFor(item)} beside />
        </SubMenu>
      </Found>
    ) : (
      <Primitive.Item key={item.label} label={item.hint && `${item.label} ${item.hint}`} disabled={item.disabled} onClick={item.onClick} {...stylex.props(menu.item, item.danger && menu.danger)}>
        {item.icon && <item.icon size={15} aria-hidden {...stylex.props(!item.danger && menu.icon)} />}
        {item.hint ? <span {...stylex.props(menu.text)}>{item.label}</span> : item.label}
        {item.hint && <span {...stylex.props(menu.end, menu.hint)}>{item.hint}</span>}
        {item.on && <Check size={14} aria-label="Chosen" {...stylex.props(menu.end)} />}
      </Primitive.Item>
    ),
  )
}

/** So many are seen at a glance; a box to search them would only be in the way. */
const FEW = 4

const searchFor = ({ items, search }: { items: readonly MenuEntry[]; search?: string }) => (items.length > FEW ? search : undefined)

/** Makes the entries of the menu inside it findable by typing. */
function Found({ by, children }: { by: string | undefined; children: ReactNode }) {
  return by ? <Primitive.FilterProvider autoHighlight>{children}</Primitive.FilterProvider> : children
}

function Content({ items, search, beside }: { items: readonly MenuEntry[]; search: string | undefined; beside?: boolean }) {
  if (!search) return <Entries items={items} />
  return (
    <SearchList label={search} none="Nothing with that name." beside={beside}>
      <Entries items={items} />
    </SearchList>
  )
}

/** The entries of a menu under a box to search them, inside a `FilterProvider`. */
export function SearchList({ label, none, beside, children }: { label: string; /** When nothing is found. */ none: string; /** In a menu that another one opened. */ beside?: boolean; children: ReactNode }) {
  const input = useRef<HTMLInputElement>(null)
  // Opened with the pointer, such a menu leaves the cursor in the one before it.
  useEffect(() => {
    if (beside) input.current?.focus({ preventScroll: true })
  }, [beside])
  return (
    <>
      <div {...stylex.props(menu.search)}>
        <Search size={14} aria-hidden {...stylex.props(menu.icon)} />
        <Primitive.Input ref={input} aria-label={label} placeholder={label} {...stylex.props(menu.input)} />
      </div>
      <Primitive.Empty>
        <div {...stylex.props(menu.empty)}>{none}</div>
      </Primitive.Empty>
      <Primitive.List {...stylex.props(menu.list)}>{children}</Primitive.List>
    </>
  )
}

type Place = Pick<Primitive.Positioner.Props, "align" | "alignOffset" | "side" | "sideOffset">

/** The card of a menu, for the ones that hold more than plain entries. */
export function MenuCard({ align = "end", sideOffset = 4, alignOffset, side, children, style }: Place & { children: ReactNode; style?: stylex.StyleXStyles }) {
  return (
    <Primitive.Portal>
      <Primitive.Positioner align={align} alignOffset={alignOffset} side={side} sideOffset={sideOffset} {...stylex.props(menu.positioner)}>
        <Primitive.Popup render={popupWithHotkeys} {...stylex.props(menu.popup, style)}>
          {children}
        </Primitive.Popup>
      </Primitive.Positioner>
    </Primitive.Portal>
  )
}

/** `search`: what the box over the entries says, for as many as nobody wants to read through. */
export function Menu({
  trigger,
  items,
  search,
  align,
  open,
  onOpenChange,
}: {
  trigger: ReactElement
  items: readonly MenuEntry[]
  search?: string
  align?: "start" | "end"
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  return (
    <Found by={searchFor({ items, search })}>
      <Primitive.Root modal={false} open={open} onOpenChange={onOpenChange}>
        <Primitive.Trigger render={trigger} />
        <MenuCard align={align} style={!!searchFor({ items, search }) && styles.still(items.length)}>
          <Content items={items} search={searchFor({ items, search })} />
        </MenuCard>
      </Primitive.Root>
    </Found>
  )
}

/** The same entries on a right-click on `trigger`, whose content is `children`. */
export function ContextMenu({ trigger, items, children }: { trigger: ReactElement; items: readonly MenuEntry[]; children: ReactNode }) {
  return (
    <ContextPrimitive.Root>
      <ContextPrimitive.Trigger render={trigger}>{children}</ContextPrimitive.Trigger>
      <ContextPrimitive.Portal>
        <ContextPrimitive.Positioner {...stylex.props(menu.positioner)}>
          <ContextPrimitive.Popup render={popupWithHotkeys} {...stylex.props(menu.popup)}>
            <Entries items={items} />
          </ContextPrimitive.Popup>
        </ContextPrimitive.Positioner>
      </ContextPrimitive.Portal>
    </ContextPrimitive.Root>
  )
}

/** An entry that opens another menu beside it. */
export function SubMenu({ label, icon: Icon, style, children }: { label: string; icon?: LucideIcon; style?: stylex.StyleXStyles; children: ReactNode }) {
  return (
    <Primitive.SubmenuRoot>
      <Primitive.SubmenuTrigger label={label} {...stylex.props(menu.item)}>
        {Icon && <Icon size={15} aria-hidden {...stylex.props(menu.icon)} />}
        <span {...stylex.props(menu.text)}>{label}</span>
        <ChevronRight size={14} aria-hidden {...stylex.props(menu.end)} />
      </Primitive.SubmenuTrigger>
      <MenuCard side="right" align="start" alignOffset={-4} sideOffset={2} style={style}>
        {children}
      </MenuCard>
    </Primitive.SubmenuRoot>
  )
}

/** An entry to tick; the menu stays open for more. */
export function TickItem({ label, hint, checked, onChange }: { label: string; hint?: ReactNode; checked: boolean; onChange: (on: boolean) => void }) {
  return (
    <Primitive.CheckboxItem label={label} checked={checked} onCheckedChange={(on) => onChange(on)} {...stylex.props(menu.item)}>
      <span aria-hidden {...stylex.props(menu.box, checked && menu.boxOn)}>
        {checked && <Check size={11} strokeWidth={3} />}
      </span>
      <span {...stylex.props(menu.text)}>{label}</span>
      {hint != null && <span {...stylex.props(menu.end)}>{hint}</span>}
    </Primitive.CheckboxItem>
  )
}

const styles = stylex.create({
  // The box to type in must not move under the cursor. Only a menu under its button can get smaller without that.
  still: (entries: number) => ({
    height: { default: `min(${entries * 32 + 46}px, 320px, var(--available-height))`, ':is([data-side="bottom"])': "auto" },
    maxHeight: "min(320px, var(--available-height))",
  }),
})
