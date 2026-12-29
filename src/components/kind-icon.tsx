import * as stylex from "@stylexjs/stylex"
import type { LucideIcon } from "lucide-react"
import { Calendar, CalendarClock, CircleDot, Clock, Hash, Image, ListChecks, MapPin, Paperclip, Sigma, Type } from "lucide-react"

import type { FieldKind } from "@/lib/bindings/FieldKind"
import { kindNames } from "@/lib/questions"
import { colors } from "@/styles/tokens.stylex"

export const kindIcons: Record<FieldKind, LucideIcon> = {
  text: Type,
  number: Hash,
  calculated: Sigma,
  selectOne: CircleDot,
  selectMany: ListChecks,
  date: Calendar,
  dateTime: CalendarClock,
  time: Clock,
  location: MapPin,
  photo: Image,
  media: Paperclip,
}

export function KindIcon({ kind, size = 14 }: { kind: FieldKind; size?: number }) {
  const Icon = kindIcons[kind]
  return <Icon size={size} aria-label={kindNames[kind]} {...stylex.props(styles.icon)} />
}

const styles = stylex.create({ icon: { flexShrink: 0, color: colors.mutedForeground } })
