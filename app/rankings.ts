import { defineRuneContainer, type ColorProp } from "@just-be/effect-rune"
import { type H, type Model, type Run, Msg, baseline, searchField, sidebarVisible } from "./model.ts"
import { center, count, filter, heading, label, line, note, rankChange, ratio, scenario, small, typeName } from "./display.ts"

const TableRow = defineRuneContainer<{ selected: boolean, enabled: boolean }, null>("TableRow")
const rowHeight = 54
export const pageSize = 48
export function pages(h: H, total: number, page: number, matches = false) {
  const turn = (page: number) => matches ? Msg.MatchPage({ page }) : Msg.Page({ page })
  const start = page * pageSize
  const end = Math.min(start + pageSize, total)
  const button = h.kit.button.prop("size", "large").prop("variant", "outline")
  return total <= pageSize ? null : h.row.style(center).children(
    note(h, `${count(start + 1)}–${count(end)} of ${count(total)}`), h.spacer,
    button.key(matches ? "matches-prev" : "prev").prop("label", "Previous")
      .prop("disabled", !page).on("press", turn(page - 1)),
    button.key(matches ? "matches-next" : "next").prop("label", "Next")
      .prop("disabled", end === total).on("press", turn(page + 1))
  )
}

export function rankings(h: H, model: Model, run: Run, compare = false) {
  const reference = baseline(model)
  const base = reference?.report.rows ?? []
  const before = new Map(base.map((row, i) => [row.id, i]))
  const now = run.report.rows
  const current = new Set(now.map(row => row.id))
  const results = now.map((row, i) => ({ row, index: i, old: before.get(row.id) ?? -1 }))
  if (compare) {
    base.forEach((row, old) => {
      if (!current.has(row.id)) results.push({ row, index: -1, old })
    })
    results.sort((a, b) => {
      const gain = (item: typeof a) => item.old < 0 || item.index < 0 ? Infinity : Math.abs(item.old - item.index)
      return gain(b) - gain(a)
    })
  }
  const matches = filter(model.query)
  const filtered = results.filter(({ row }) => matches(row))
  const page = Math.min(model.page, Math.max(0, Math.ceil(filtered.length / pageSize) - 1))
  const rows = filtered.slice(pageSize * page, pageSize * (page + 1))
  const col = (text: string, w: number) => note(h, text, { w, textAlign: "end", weight: "medium" })
  const value = (n: string, w: number, color: ColorProp = "text") =>
    h.text.style({ w, textAlign: "end", font: "mono", size: 13, color }).children(n)
  const layout = { ...center, px: 12, gap: 14 }
  const showChange = !!reference
  const width = model.width - (sidebarVisible(model) ? model.sidebar.width : 0) - (model.inspector.open ? model.inspector.width : 0)
  const separateTypes = width >= 860
  return h.col.style({ grow: 1, minH: 0, gap: 10, w: "full" }).children(
    h.row.style({ ...center, gap: 18 }).children(
      h.col.style({ grow: 1, minW: 0 }).children(
        h.kit.textField.key("search").ref(searchField).style({ label: "Search rankings" })
          .prop("value", model.query).prop("clearButton", !!model.query).prop("large", true)
          .prop("placeholder", "Search forms, types, or moves").on("change", text => Msg.Search({ text }))
      ),
      !model.inspector.open && !compare ? note(h, "Select a Pokémon to see moves and matchups.") : null
    ),
    h.row.style(layout).children(
      compare ? null : col("Rank", 36),
      h.text.style({ ...small, weight: "medium", grow: 1 }).children(model.query ? "Pokémon  ·  " + count(filtered.length) : "Pokémon"),
      separateTypes ? note(h, "Type", { w: "32%", weight: "medium" }) : null,
      compare ? col("Before", 60) : col("Wins", 56),
      compare ? col("Now", 52) : col("Win rate", 76),
      compare ? null : col("Rating", 64),
      showChange ? col("Change", 54) : null
    ),
    line(h),
    filtered.length === 0 ? note(h, "No forms match this search. Clear the search field to show all forms.") :
      h.virtualList.key(`rankings-${page}-${compare}`).rowHeight(rowHeight).style({ grow: 1, w: "full", minH: 0 })
        .children(...rows.map(({ row, index, old }) => {
          const selected = model.details && model.inspector.open && row.id === model.selected
          const change = rankChange(old, index)
          const enabled = index >= 0
          const rank = enabled ? "Rank " + (index + 1) : "Left the cup"
          const stats = compare ? "Previously " + (old < 0 ? "unranked" : old + 1) :
            row.wins + " wins, " + ratio(row.wins, now.length - 1) + " win rate, rating " + row.rating
          const types = h.row.style({ align: "center", gap: 12, ...(separateTypes ? { w: "32%" as const } : {}) })
            .children(...row.types.map(type => typeName(h, type)))
          return TableRow<typeof Msg.Type>({ selected, enabled }, enabled ? () => Msg.Inspect({ id: row.id }) : undefined)
            .key("row-" + row.id).style({
              ...layout, h: rowHeight, radius: 7, cursor: enabled ? "pointer" : "default",
              label: [rank, row.name, ...row.types, stats].join(", ")
            }).children(
              compare ? null : value(String(index + 1), 36, selected ? "textAccent" : "muted"),
              h.col.style({ grow: 1, shrink: true, minW: 0, gap: 4 }).children(
                h.text.style({ size: 14, weight: "medium", color: enabled ? "text" : "muted", truncate: true }).children(row.name),
                separateTypes ? null : types
              ),
              separateTypes ? types : null,
              compare ? value(old < 0 ? "·" : String(old + 1), 60, "muted") : value(String(row.wins), 56),
              compare ? value(index < 0 ? "·" : String(index + 1), 52) : value(ratio(row.wins, now.length - 1), 76),
              compare ? null : value(String(row.rating), 64),
              showChange ? value(change, 54, change === "·" ? "muted" :
                change === "Left" || change.startsWith("↓") ? "danger" : "success") : null
            )
        })),
    pages(h, filtered.length, page)
  )
}

export function compare(h: H, model: Model, run: Run) {
  const base = baseline(model)
  const summary = (name: string, item: Run) => {
    const { draft, report } = item
    return h.col.style({ gap: 4, w: "49%", shrink: true }).children(
      h.text.style({ ...label, truncate: true }).children(name + "  ·  " + draft.name),
      note(h, scenario(draft)),
      note(h, `${count(report.rows.length)} forms  ·  ${ratio(report.hardPairs, report.pairs)} hard`),
      note(h, `${ratio(report.threats[0]!.pressure)} peak pressure  ·  ${draft.moves.length} fixed sets`)
    )
  }
  return h.col.style({ grow: 1, minH: 0, w: "full", gap: 12 }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Rank changes"), h.spacer,
      h.kit.button.key("pin").prop("label", model.pinned ? "Use recent runs" : "Pin current run")
        .on("press", model.pinned ? Msg.Unpin() : Msg.Pin())
    ),
    base ? h.row.style({ gap: 8, w: "full", pad: 12, radius: 8, fill: "layer01" }).children(
      summary(model.pinned ? "Pinned" : "Previous", base), summary("Current", run)
    ) : null,
    !base ? note(h, "Change a rule and run again. Studio compares the next run with this one. Pin a run to keep it as the baseline.") :
      rankings(h, model, run, true)
  )
}
