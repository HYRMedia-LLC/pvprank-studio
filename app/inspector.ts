import { type H, type Model, type Run, Msg, baseline, sidebarVisible } from "./model.ts"
import { center, count, filter, heading, label, line, note, rankChange, title, typeName } from "./display.ts"
import { pageSize, pages } from "./rankings.ts"

const outcome = (a: number, b: number) => a > b ? "Win" : a < b ? "Loss" : "Tie"
const tone = (a: number, b: number) => a > b ? "success" : a < b ? "danger" : "muted"

export function inspector(h: H, model: Model) {
  if (!model.inspector.open) return h.box
  const { run } = model
  const index = run?.report.rows.findIndex(row => row.id === model.selected) ?? -1
  const entry = run?.report.rows[index]
  const pane = h.col.style({ w: "full", h: "full", px: 16, py: 16, gap: 14 })
  const close = h.kit.button.key("hide-details").prop("label", "Done").prop("size", "large")
    .style({ label: "Close Pokémon details" }).on("press", Msg.HideDetails())
  if (!entry || !run) return pane.children(
    close, note(h, "Select a Pokémon to see its moves and matchups.")
  )
  const before = baseline(model)?.report.rows.findIndex(row => row.id === entry.id)
  const moves = entry.moves.map(title)
  const override = model.editor.moves.find(m => m.id === entry.id)
  const selected = override ?? {
    id: entry.id, fast: entry.moves[0]!, charged: entry.moves.slice(1, 3).filter(m => m !== "none")
  }
  const escape = !model.library && !model.tool && !model.editingMoves && !(model.ruleSection && sidebarVisible(model))
  return pane.children(
    escape ? h.shortcut.keys("escape").on("fire", model.opponent ?
      Msg.Match({ id: entry.id, opponent: "" }) : Msg.HideDetails()) : null,
    h.col.style({ gap: 7, w: "full" }).children(
      h.row.style(center).children(
        h.text.style({ ...heading, color: "textAccent" }).children("#" + (index + 1)),
        h.text.style({ ...heading, grow: 1, minW: 0, shrink: true, lines: 2, help: entry.id }).children(entry.name),
        close
      ),
      h.row.style({ ...center, gap: 12 }).children(
        ...entry.types.map(type => typeName(h, type)), h.spacer,
        before === undefined ? null : note(h, before < 0 ? "New" :
          `Was #${before + 1}  ${rankChange(before, index)}`)
      ),
      note(h, `${entry.rating} rating  ·  ${entry.wins} wins  ·  ${entry.hardLosses} hard losses`)
    ),
    line(h),
    h.col.style({ w: "full", gap: 8 }).children(
      h.row.style(center).children(
        h.text.style({ ...heading, size: 15 }).children("Moves"), h.spacer,
        h.kit.button.key("moves").prop("size", "large").prop("variant", "outline")
          .prop("label", override ? "Edit fixed moves" : "Choose moves")
          .on("press", Msg.ChooseMoves({ moves: selected }))
      ),
      ...moves.map((move, i) => h.row.key("move-" + i).style(center).children(
        note(h, i === 0 ? "Fast" : "Charged " + i, { w: 76 }),
        h.text.style({ ...label, size: 13, truncate: true, shrink: true }).children(move)
      ))
    ),
    line(h),
    matchups(h, model, run, index)
  )
}

const rating = (matrix: readonly string[], a: number, b: number) =>
  Number.parseInt(matrix[a]!.slice(2 * b, 2 * b + 2), 36)

function matchups(h: H, model: Model, run: Run, index: number) {
  const { rows, base36Rows } = run.report
  const subject = rows[index]!
  const base = baseline(model)?.report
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
  const selected = list.find(match => match.row.id === model.opponent)
  const filters = oldIndex === undefined ? ["All", "Losses", "Wins"] as const : ["All", "Losses", "Wins", "Flips"] as const
  const back = Msg.Match({ id: subject.id, opponent: "" })
  if (selected) {
    const { row, result, previous, a, b } = selected
    return h.col.key("evidence").style({ w: "full", grow: 1, minH: 0, gap: 14, scroll: "y" }).children(
      h.kit.button.key("back-to-matches").prop("size", "large").prop("label", "Back to matchups").on("press", back),
      h.row.style(center).children(
        h.text.style({ ...heading, size: 16, grow: 1, shrink: true, lines: 2 }).children("vs. " + row.name),
        h.text.style({ weight: "semibold", color: tone(a, b) }).children(result)
      ),
      previous && previous !== result ? note(h, "Previous result  ·  " + previous) : null,
      h.row.style(center).children(
        note(h, "Raw ratings"), h.spacer, h.text.style({ font: "mono", size: 14 }).children(a + "  /  " + b)
      ),
      note(h, "The first rating belongs to " + subject.name + "."),
      line(h),
      h.text.style({ ...heading, size: 15 }).children("Opponent moves"),
      ...row.moves.map((move, i) => h.row.key("opponent-move-" + i).style(center).children(
        note(h, i === 0 ? "Fast" : "Charged " + i, { w: 76 }),
        h.text.style({ size: 13 }).children(title(move))
      )),
      h.kit.button.key("inspect-opponent").prop("size", "large").prop("variant", "outline")
        .prop("label", "Inspect opponent").on("press", Msg.Inspect({ id: row.id }))
    )
  }
  return h.col.style({ w: "full", grow: 1, minH: 0, gap: 10 }).children(
    h.row.style(center).children(
      h.text.style({ ...heading, size: 15 }).children("Matchups"), h.spacer,
      note(h, count(list.length) + " of " + count(rows.length - 1))
    ),
    h.kit.segmented.key("match-filter").prop("label", "Matchup filter").prop("fit", true)
      .prop("value", model.matchFilter).prop("options", filters.map(value => ({
        value, label: value, ...(value === "Flips" ? { help: "The winner changed since the baseline." } : {})
      }))).on("change", value => Msg.FilterMatches({ filter: filters.find(f => f === value) ?? "All" })),
    h.kit.textField.key("opponent-search").style({ label: "Search opponents" }).prop("value", model.matchQuery)
      .prop("placeholder", "Find an opponent").prop("clearButton", !!model.matchQuery).prop("large", true)
      .on("change", text => Msg.SearchMatches({ text })),
    list.length ? h.virtualList.key(`matches-${index}-${page}-${model.matchFilter}`).rowHeight(40)
      .style({ w: "full", minH: 0, grow: 1 }).children(
        ...slice.map(({ row, a, result }) =>
          h.kit.listRow.key("match-" + row.id).prop("label", row.name).prop("height", 40)
            .prop("detail", result + "   " + a)
            .on("select", Msg.Match({ id: subject.id, opponent: row.id }))
        )
      ) : note(h, model.matchFilter === "Flips" ? "No changes in winner for these opponents." : "No matching opponents."),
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
