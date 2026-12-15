import { type H, type Model, type Run, Msg } from "./model.ts"
import { center, count, filter, heading, label, line, metric, note, rankChange, title, typeName } from "./display.ts"
import { pageSize, pages } from "./rankings.ts"

const outcome = (a: number, b: number) => a > b ? "Win" : a < b ? "Loss" : "Tie"
const tone = (a: number, b: number) => a > b ? "success" : a < b ? "danger" : "muted"

export function inspector(h: H, model: Model) {
  const { run } = model
  const index = run?.report.rows.findIndex(row => row.id === model.selected) ?? -1
  const entry = run?.report.rows[index]
  const pane = h.col.style({ w: "full", h: "full", px: 16, pt: 10, pb: 14, gap: 12 })
  if (!entry || !run) return pane.children(
    h.text.style(heading).children("Inspector"),
    note(h, "Select a ranked form to inspect moves and matchup ratings.")
  )
  const before = model.baseline?.report.rows.findIndex(row => row.id === entry.id)
  const moves = entry.moves.map(title)
  const override = model.editor.moves.find(m => m.id === entry.id)
  const selected = override ?? {
    id: entry.id, fast: entry.moves[0]!, charged: entry.moves.slice(1, 3).filter(m => m !== "none")
  }
  return pane.children(
    h.col.style({ gap: 5, w: "full" }).children(
      h.row.style(center).children(
        h.text.style({ ...heading, size: 19, grow: 1, shrink: true, truncate: true, help: entry.name }).children(entry.name),
        h.text.style({ ...heading, color: "textAccent" }).children("#" + (index + 1))
      ),
      h.row.style({ ...center, gap: 12 }).children(
        ...entry.types.map(type => typeName(h, type)), h.spacer,
        before === undefined ? null : note(h, before < 0 ? "New" :
          `Was #${before + 1}  ${rankChange(before, index)}`)
      ),
      note(h, entry.id, { font: "mono", size: 11, selectable: true, truncate: true })
    ),
    line(h),
    h.row.style(center).children(
      metric(h, "Rating", String(entry.rating)),
      metric(h, "Wins", String(entry.wins)),
      metric(h, "Hard losses", String(entry.hardLosses))
    ),
    h.col.style({ w: "full", gap: 6, fill: "card", pad: 12, radius: 8 }).children(
      ...moves.map((move, i) => h.row.key("move-" + i).style(center).children(
        note(h, i === 0 ? "Fast" : "Charged " + i, { w: 70 }),
        h.text.style({ ...label, size: 13, truncate: true, shrink: true }).children(move)
      ))
    ),
    h.kit.button.key("moves").prop("variant", "outline")
      .prop("label", override ? "Edit fixed moves" : "Choose moves")
      .on("press", Msg.ChooseMoves({ moves: selected })),
    matchups(h, model, run, index)
  )
}

const rating = (matrix: readonly string[], a: number, b: number) =>
  Number.parseInt(matrix[a]!.slice(2 * b, 2 * b + 2), 36)

function matchups(h: H, model: Model, run: Run, index: number) {
  const { rows, base36Rows } = run.report
  const subject = rows[index]!
  const base = model.baseline?.report
  const old = new Map(base?.rows.map((row, i) => [row.id, i]))
  const oldIndex = old.get(subject.id)
  const matches = filter(model.matchQuery)
  const list = rows.flatMap((row, i) => {
    if (i === index || !matches(row)) return []
    const a = rating(base36Rows, index, i)
    const b = rating(base36Rows, i, index)
    const result = outcome(a, b)
    const rival = old.get(row.id)
    const previous = base && oldIndex !== undefined && rival !== undefined ?
      outcome(rating(base.base36Rows, oldIndex, rival), rating(base.base36Rows, rival, oldIndex)) : null
    const flipped = previous !== null && previous !== result && previous !== "Tie" && result !== "Tie"
    if (model.matchFilter === "Flips" && !flipped || model.matchFilter === "Wins" && result !== "Win" ||
      model.matchFilter === "Losses" && result !== "Loss") return []
    return [{ row, a, b, result, previous }]
  }).sort((x, y) => x.a - y.a)
  const page = Math.min(model.matchPage, Math.max(0, Math.ceil(list.length / pageSize) - 1))
  const slice = list.slice(page * pageSize, (page + 1) * pageSize)
  const selected = list.find(match => match.row.id === model.opponent) ?? slice[0]
  const filters = ["All", "Losses", "Wins", "Flips"] as const
  return h.col.style({ w: "full", grow: 1, minH: 0, gap: 9 }).children(
    h.row.style(center).children(
      h.text.style({ ...heading, size: 15 }).children("Matchups"), h.spacer,
      note(h, count(list.length) + " of " + count(rows.length - 1))
    ),
    h.kit.segmented.key("match-filter").prop("label", "Matchup filter").prop("width", model.inspector.width - 32)
      .prop("value", model.matchFilter).prop("options", filters.map(value => ({
        value, label: value, disabled: value === "Flips" && oldIndex === undefined,
        ...(value === "Flips" ? { help: "The winner changed since the baseline." } : {})
      }))).on("change", value => Msg.FilterMatches({ filter: filters.find(f => f === value) ?? "All" })),
    h.kit.textField.key("opponent-search").style({ label: "Search opponents" }).prop("value", model.matchQuery)
      .prop("placeholder", "Find an opponent").prop("clearButton", true).on("change", text => Msg.SearchMatches({ text })),
    selected ? h.col.key("evidence").style({ w: "full", pad: 10, gap: 5, radius: 8, fill: "card" }).children(
      h.row.style(center).children(
        h.text.style({ ...label, size: 13, truncate: true, grow: 1, shrink: true }).children("vs. " + selected.row.name),
        h.text.style({ ...label, color: tone(selected.a, selected.b) }).children(
          (selected.previous && selected.previous !== selected.result ? selected.previous + " → " : "") + selected.result
        )
      ),
      h.row.style(center).children(
        note(h, "Raw ratings"), h.spacer,
        h.text.style({ font: "mono", size: 13 }).children(selected.a + "  /  " + selected.b)
      ),
      note(h, selected.row.moves.map(title).join("  ·  "), { lines: 2 }),
      h.kit.button.key("inspect-opponent").prop("size", "small").prop("variant", "outline")
        .prop("label", "Inspect opponent").on("press", Msg.Inspect({ id: selected.row.id }))
    ) : note(h, model.matchFilter === "Flips" ? "No changes in winner for these opponents." : "No matching opponents."),
    selected ? h.virtualList.key(`matches-${index}-${page}-${model.matchFilter}`).rowHeight(31)
      .style({ w: "full", minH: 0, grow: 1 }).children(
        ...slice.map(({ row, a, b, result }) =>
          h.kit.listRow.key("match-" + row.id).prop("label", row.name).prop("height", 31)
            .prop("selected", selected.row.id === row.id).prop("detail", result + "  " + a + " / " + b)
            .on("select", Msg.Match({ id: subject.id, opponent: row.id }))
        )
      ) : null,
    pages(h, list.length, page, true)
  )
}

export function movesEditor(h: H, model: Model) {
  const moves = model.editingMoves
  const row = model.run?.report.rows.find(row => row.id === moves?.id)
  if (!moves || !row) return null
  const close = Msg.ChooseMoves({ moves: null })
  const replace = (patch: Partial<typeof moves>) => Msg.ChooseMoves({ moves: { ...moves, ...patch } })
  const remaining = model.editor.moves.filter(m => m.id !== moves.id)
  const apply = (fixed: boolean) => Msg.Edit({
    editor: { ...model.editor, moves: fixed ? [...remaining, moves] : remaining }
  })
  const field = (name: string, value: string, values: readonly string[], set: (v: string) => typeof close) =>
    h.col.style({ w: "full", gap: 6 }).children(
      h.text.style(label).children(name),
      h.kit.select.key(name).prop("label", name).prop("appearance", "field").prop("fill", true)
        .prop("options", values.map(v => ({ value: v, label: title(v) }))).prop("value", value).on("change", set)
    )
  const [one = "", two = "none"] = moves.charged
  const valid = row.fastOptions.includes(moves.fast) && row.chargedOptions.includes(one) &&
    (two === "none" || two !== one && row.chargedOptions.includes(two))
  return h.kit.sheet.key("moves-editor").prop("open", true).prop("title", row.name)
    .prop("description", "Set moves for this form only. Run the rankings to test the change.")
    .prop("width", 420).on("close", close).children(
      field("Fast move", moves.fast, row.fastOptions, fast => replace({ fast })),
      field("Charged move 1", one, row.chargedOptions,
        v => replace({ charged: two === "none" || v === two ? [v] : [v, two] })),
      field("Charged move 2", two, ["none", ...row.chargedOptions.filter(v => v !== one)],
        v => replace({ charged: v === "none" ? [one] : [one, v] })),
      h.row.style(center).children(
        h.kit.button.key("automatic").prop("label", "Use automatic moves").on("press", apply(false)),
        h.spacer, h.kit.button.key("cancel-moves").prop("label", "Cancel").on("press", close),
        h.kit.button.key("apply-moves").prop("label", "Apply").prop("variant", "submit")
          .prop("disabled", !valid).on("press", apply(true))
      )
    )
}
