import * as stylex from "@stylexjs/stylex"

// The colours point at the CSS variables in app.css, so `.dark` on <html> applies everywhere.
export const colors = stylex.defineVars({
  background: "var(--background)",
  foreground: "var(--foreground)",
  card: "var(--card)",
  popover: "var(--popover)",
  primary: "var(--primary)",
  primaryForeground: "var(--primary-foreground)",
  muted: "var(--muted)",
  mutedForeground: "var(--muted-foreground)",
  destructive: "var(--destructive)",
  border: "var(--border)",
  input: "var(--input)",
  ring: "var(--ring)",
  sidebar: "var(--sidebar)",
  sidebarAccent: "var(--sidebar-accent)",
  sidebarAccentForeground: "var(--sidebar-accent-foreground)",
  outlineBg: "var(--outline-bg)",
  backdrop: "var(--backdrop)",
  warn: "var(--warn)",
  warnForeground: "var(--warn-foreground)",
  warnIcon: "var(--warn-icon)",
})

export const shadows = stylex.defineVars({
  menu: "var(--shadow-menu)",
  dialog: "var(--shadow-dialog)",
})

export const radius = stylex.defineConsts({
  sm: "6px",
  md: "8px",
  lg: "10px",
  xl: "14px",
  full: "9999px",
})

export const space = stylex.defineConsts({
  0.5: "2px",
  1: "4px",
  1.5: "6px",
  2: "8px",
  2.5: "10px",
  3: "12px",
  3.5: "14px",
  4: "16px",
  5: "20px",
  6: "24px",
  8: "32px",
})

export const font = stylex.defineConsts({
  xxs: "11px",
  xs: "12px",
  ui: "13px",
  sm: "14px",
  base: "16px",
  xl: "22px",
})
