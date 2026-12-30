import { ContextMenu as ContextPrimitive } from "@base-ui/react/context-menu"
import { Menu as Primitive } from "@base-ui/react/menu"
import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { Check, ChevronRight } from "lucide-react"
import type { ReactElement, ReactNode } from "react"

import { menu } from "./menu-styles"
import { popupWithHotkeys } from "./overlay-hotkeys"

export type MenuEntry =
  | { label: string; icon?: LucideIcon; onClick: () => void; danger?: boolean; disabled?: boolean; /** Ticked: one of a few choices. */ on?: boolean }
  /** Opens another menu beside it. */
  | { label: string; icon?: LucideIcon; items: readonly MenuEntry[] }
  | "separator"

function Entries({ items }: { items: readonly MenuEntry[] }) {
  return items.map((item, i) =>
    item === "separator" ? (
      <Primitive.Separator key={`line-${i}`} {...stylex.props(menu.separator)} />
    ) : "items" in item ? (
      <SubMenu key={item.label} label={item.label} icon={item.icon}>
        <Entries items={item.items} />
      </SubMenu>
    ) : (
      <Primitive.Item key={item.label} disabled={item.disabled} onClick={item.onClick} {...stylex.props(menu.item, item.danger && menu.danger)}>
        {item.icon && <item.icon size={15} aria-hidden {...stylex.props(!item.danger && menu.icon)} />}
        {item.label}
        {item.on && <Check size={14} aria-label="Chosen" {...stylex.props(menu.end)} />}
      </Primitive.Item>
    ),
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

export function Menu({
  trigger,
  items,
  align,
  open,
  onOpenChange,
}: {
  trigger: ReactElement
  items: readonly MenuEntry[]
  align?: "start" | "end"
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  return (
    <Primitive.Root modal={false} open={open} onOpenChange={onOpenChange}>
      <Primitive.Trigger render={trigger} />
      <MenuCard align={align}>
        <Entries items={items} />
      </MenuCard>
    </Primitive.Root>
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
export function SubMenu({ label, icon: Icon, children }: { label: string; icon?: LucideIcon; children: ReactNode }) {
  return (
    <Primitive.SubmenuRoot>
      <Primitive.SubmenuTrigger label={label} {...stylex.props(menu.item)}>
        {Icon && <Icon size={15} aria-hidden {...stylex.props(menu.icon)} />}
        <span {...stylex.props(menu.text)}>{label}</span>
        <ChevronRight size={14} aria-hidden {...stylex.props(menu.end)} />
      </Primitive.SubmenuTrigger>
      <MenuCard side="right" align="start" alignOffset={-4} sideOffset={2}>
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
