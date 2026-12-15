import type { ColorProp } from "@just-be/effect-rune"
import { type H, type Model, type Run, Msg, searchField } from "./model.ts"
import { center, colors, count, filter, heading, label, line, note, rankChange, ratio, scenario, small, title } from "./display.ts"

export const pageSize = 48
export function pages(h: H, total: number, page: number, matches = false) {
  const turn = (page: number) => matches ? Msg.MatchPage({ page }) : Msg.Page({ page })
  const start = page * pageSize
  const end = Math.min(start + pageSize, total)
  const button = h.kit.button.prop("size", "small").prop("variant", "outline")
  return total <= pageSize ? null : h.row.style(center).children(
    note(h, `${count(start + 1)}–${count(end)} of ${count(total)}`), h.spacer,
    button.key(matches ? "matches-prev" : "prev").prop("label", "Previous")
      .prop("disabled", !page).on("press", turn(page - 1)),
    button.key(matches ? "matches-next" : "next").prop("label", "Next")
      .prop("disabled", end === total).on("press", turn(page + 1))
  )
}

export function rankings(h: H, model: Model, run: Run, compare = false) {
  const base = model.baseline?.report.rows ?? []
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
  const header = h.row.style({ ...center, px: 8, gap: 7 })
  const showChange = !!model.baseline
  return h.col.style({ grow: 1, minH: 0, gap: 10, w: "full" }).children(
    h.kit.textField.key("search").ref(searchField).style({ label: "Search rankings" })
      .prop("value", model.query).prop("clearButton", true).prop("large", true)
      .prop("placeholder", "Search forms, types, or moves").on("change", text => Msg.Search({ text })),
    header.children(
      compare ? null : col("Rank", 36),
      h.text.style({ ...small, pl: compare ? 8 : 12, grow: 1 }).children("Pokémon  ·  " + count(filtered.length)),
      compare ? col("Before", 60) : col("Wins", 48),
      compare ? col("Now", 52) : col("Win rate", 68),
      compare ? null : col("Rating", 54),
      showChange ? col("Change", 54) : null
    ),
    line(h),
    filtered.length === 0 ? note(h, "No forms match this search. Clear the search field to show all forms.") :
      h.virtualList.key(`rankings-${page}-${compare}`).rowHeight(48).style({ grow: 1, w: "full", minH: 0 })
        .children(...rows.map(({ row, index, old }) => {
          const selected = row.id === model.selected
          const change = rankChange(old, index)
          const name = row.name
          const subtitle = row.types.map(title).join("  /  ")
          return h.row.key("row-" + row.id).style({
            ...center, h: 48, px: 8, gap: 7, radius: 6, ...(selected ? { fill: "#4188eb19" } : {})
          }).children(
            compare ? null : value(String(index + 1), 36, selected ? "textAccent" : "muted"),
            h.col.style({ w: 4, radius: 2, clip: true }).children(
              ...row.types.map(type => h.box.style({ w: 4, h: 24 / row.types.length, fill: colors[type] ?? "muted" }))
            ),
            h.col.style({ grow: 1, shrink: true, minW: 0 }).children(
              index >= 0 ? h.kit.listRow.key("rank-" + row.id).prop("label", name)
                .prop("subtitle", subtitle).prop("selected", selected).prop("height", 44)
                .on("select", Msg.Inspect({ id: row.id }))
                : h.text.style({ color: "muted", pl: 8, truncate: true }).children(name)
            ),
            compare ? value(old < 0 ? "·" : String(old + 1), 60, "muted") : value(String(row.wins), 48),
            compare ? value(index < 0 ? "·" : String(index + 1), 52) : value(ratio(row.wins, now.length - 1), 68),
            compare ? null : value(String(row.rating), 54),
            showChange ? value(change, 54, change === "·" ? "muted" :
              change === "Left" || change.startsWith("↓") ? "danger" : "success") : null
          )
        })),
    pages(h, filtered.length, page)
  )
}

export function compare(h: H, model: Model, run: Run) {
  const base = model.baseline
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
      h.kit.button.key("pin").prop("label", model.locked ? "Use recent runs" : "Pin current run")
        .on("press", model.locked ? Msg.Unpin() : Msg.Pin())
    ),
    base ? h.row.style({ gap: 8, w: "full", pad: 12, radius: 8, fill: "layer01" }).children(
      summary(model.locked ? "Pinned" : "Previous", base), summary("Current", run)
    ) : null,
    !base ? note(h, "Change a rule and run again. Studio compares the next run with this one. Pin a run to keep it as the baseline.") :
      rankings(h, model, run, true)
  )
}
