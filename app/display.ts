import type { ColorProp, Style } from "@just-be/effect-rune"
import type { Draft, Entry, H } from "./model.ts"

export const colors: Record<string, ColorProp> = {
  bug: "#93a33d", dark: "#8d7682", dragon: "#7662c8", electric: "#e3b633", fairy: "#d575a4", fighting: "#cc634e",
  fire: "#e67c3c", flying: "#8299ce", ghost: "#8464a4", grass: "#64ad66", ground: "#bc9063", ice: "#53b5c4",
  normal: "#9a9da6", poison: "#aa69b9", psychic: "#dd6488", rock: "#b1a166", steel: "#738fa3", water: "#518fc8"
}
export const title = (word: string) => word.toLowerCase().split("_")
  .map(part => part.charAt(0).toUpperCase() + part.slice(1)).join(" ")
export const count = (value: number) => String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ",")
export const ratio = (part: number, total = 1) => total > 0 ? (100 * part / total).toFixed(1) + "%" : "N/A"
export const cap = (cp: number) => cp === 10000 ? "Master" : count(cp) + " CP"
export const scenario = (draft: Draft) =>
  `${cap(draft.cp)}${draft.levelCap ? "  ·  Level " + draft.levelCap : ""}  ·  ${draft.shields} shield${draft.shields === 1 ? "" : "s"} each  ·  0 energy`
export const filter = (text: string) => {
  const query = text.trim().toLowerCase().replaceAll("_", " ")
  return (row: Entry) => [row.name, row.id, ...row.types, ...row.moves]
    .some(s => s.toLowerCase().replaceAll("_", " ").includes(query))
}

export const small = { font: "small", color: "muted", size: 12 } as const
export const label = { font: "smallMedium", size: 12, weight: "medium" } as const
export const heading = { font: "bodyMedium", size: 17, weight: "semibold", role: "heading" } as const
export const center = { align: "center", w: "full", gap: 8 } as const
export const line = (h: H) => h.box.style({ h: 1, w: "full", fill: "borderMuted" })
export const note = (h: H, text: string, style: Style = {}) => h.text.style({ ...small, ...style }).children(text)
export const metric = (h: H, name: string, value: string, help?: string) =>
  h.col.style({ grow: 1, gap: 3, ...(help ? { help } : {}) }).children(
    h.text.style({ ...small, truncate: true }).children(name),
    h.text.style({ size: 20, weight: "semibold", truncate: true }).children(value)
  )
export const typeName = (h: H, type: string) =>
  h.row.style({ gap: 5, align: "center" }).children(
    h.box.style({ radius: 4, h: 8, w: 8, fill: colors[type] ?? "muted" }),
    h.text.style({ ...label, color: "muted" }).children(title(type))
  )
export const rankChange = (before: number, now: number) => {
  if (before < 0) return "New"
  if (now < 0) return "Left"
  if (before === now) return "·"
  return (before > now ? "↑ " : "↓ ") + Math.abs(before - now)
}
