import { type H, type Model, type Run, Msg, edit, inputs, same } from "./model.ts"
import { center, count, heading, label, line, metric, note, ratio, title } from "./display.ts"

export function balance(h: H, model: Model, run: Run) {
  const { report } = run
  const names = new Map(report.rows.map(row => [row.id, row.name]))
  const name = (id: string) => names.get(id) ?? title(id)
  const risk = report.cycleExposure
  const dominant = report.rows.filter(row => row.hardWins * 2 > report.rows.length - 1)
  const frequent = report.hardPairs * 2 > report.pairs
  return h.col.key("balance").style({ w: "full", grow: 1, minH: 0, gap: 12, scroll: "y" }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Balance"), h.spacer, note(h, "Experimental  ·  Equal weights")
    ),
    h.row.style({ ...center, pad: 12, radius: 8, fill: "layer01" }).children(
      metric(h, "Hard pairs", ratio(report.hardPairs, report.pairs), count(report.hardPairs) + " distinct pairs"),
      metric(h, "Cycles", count(report.cycleCount)),
      metric(h, "Cycle exposure", risk === null ? "N/A" : (100 * risk).toFixed(2) + "%")
    ),
    h.text.style({ ...heading, size: 15 }).children(frequent ? "Most matchups are hard counters" : "Rock-paper-scissors risk"),
    note(h, `${count(report.hardCycles)} cycles have three hard wins. A hard win has a rating of 700 or more. Cycle exposure averages the weakest win over all distinct triples. Other triples count as zero.`),
    dominant.length ? note(h, `${dominant.length} form${dominant.length > 1 ? "s" : ""} beat${dominant.length === 1 ? "s" : ""} more than half the field by a hard win. Check ${dominant.slice(0, 3).map(row => row.name).join(", ")}.`, { color: "warning" }) : null,
    h.row.style(center).children(
      h.text.style({ ...heading, size: 15 }).children("Highest pressure"), h.spacer,
      report.threats[0] ? note(h, ratio(report.threats[0].pressure) + " peak pressure") : null
    ),
    note(h, "Pressure rises with wins and hard wins. It falls as more viable counters beat the form. Select a form to inspect its losses."),
    ...report.threats.slice(0, 5).map(threat =>
      h.kit.listRow.key("threat-" + threat.id).prop("label", name(threat.id))
        .prop("height", 40).prop("selected", model.inspector.open && model.selected === threat.id).prop("detail", threat.counters + " counters")
        .prop("badge", ratio(threat.pressure)).on("select", Msg.Inspect({ id: threat.id }))
    ),
    line(h),
    h.text.style({ ...heading, size: 15 }).children("Counter cycles"),
    note(h, report.cycles.length ? "Each arrow points to the loser. Select a matchup to see both ratings. A cycle alone does not establish a balance problem." : "This scenario has no counter cycles."),
    ...report.cycles.map((cycle, index) => h.col.key("cycle-" + index)
      .style({ w: "full", gap: 3, px: 10, py: 8, fill: "layer01", radius: 8 }).children(
        note(h, "Cycle " + (index + 1)),
        ...cycle.ids.map((id, i) => {
          const opponent = cycle.ids[(i + 1) % cycle.ids.length]!
          return h.kit.listRow.key(`cycle-${index}-${i}`).prop("label", name(id) + "  →  " + name(opponent))
            .prop("detail", String(cycle.ratings[i])).prop("height", 40).prop("selected", model.inspector.open && model.selected === id && model.opponent === opponent)
            .on("select", Msg.Match({ id, opponent }))
        })
      )
    )
  )
}

export function optimize(h: H, model: Model, run: Run) {
  const { suggestions } = model
  const stale = !same(run.draft, inputs(model.editor))
  const peak = run.report.threats[0]?.pressure
  const exposure = (risk: number | null) => risk === null ? "N/A" : (100 * risk).toFixed(2) + "%"
  return h.col.key("experiments").style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 14 }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Rule experiments"), h.spacer,
      h.kit.button.key("optimize").prop("label", model.job === "optimize" ? "Testing…" : "Test changes")
        .prop("disabled", !!model.job || stale).on("press", Msg.Optimize())
    ),
    note(h, stale ? "Run the edited cup to test rule changes." :
      "Test one edit at a time against the current field. Each estimate uses the selected shields. Try an edit in the draft, then run to inspect its rankings."),
    h.col.style({ gap: 6, w: "full" }).children(
      h.text.style(label).children("Current field"),
      note(h, `${ratio(run.report.hardPairs, run.report.pairs)} hard pairs  ·  ${peak === undefined ? "N/A" : ratio(peak)} peak pressure  ·  ${exposure(run.report.cycleExposure)} cycle exposure`)
    ),
    line(h),
    suggestions?.length ? note(h, "Highlighted edits reduce the hard-pair fraction, peak pressure and cycle exposure.") : null,
    suggestions?.length === 0 ? note(h, "No changes were available to test.") : null,
    ...(suggestions ?? []).map((item, i) =>
      h.row.key("experiment-" + i).style({ ...center, pad: 12, radius: 8, fill: "layer01" }).children(
        h.col.style({ grow: 1, shrink: true, gap: 6 }).children(
          h.text.style({ ...label, size: 14, color: item.improvesAll ? "success" : "text" }).children(item.action + (item.improvesAll ? "  ·  All three lower" : "")),
          note(h, `${ratio(item.hardPairs, item.pairs)} hard pairs  ·  ${ratio(item.pressure)} peak pressure`),
          note(h, `${exposure(item.cycleExposure)} cycle exposure  ·  ${count(item.pairs)} pairs`)
        ),
        h.kit.button.key("try-" + i).prop("label", "Try edit")
          .on("press", Msg.Edit({ editor: edit(item.draft) }))
      )
    )
  )
}

export function meta(h: H, model: Model, run: Run) {
  const { forecast, rows } = run.report
  const { rounds, state, period } = forecast
  const last = rounds.length - 1
  const round = Math.min(last, model.round)
  const field = rounds[round]!
  const previous = rounds[Math.max(0, round - 1)]!
  const top = rows.map((row, i) => ({ row, weight: field[i]!, before: previous[i]! }))
    .sort((a, b) => b.weight - a.weight).slice(0, 20)
  const button = h.kit.button.prop("variant", "outline").prop("size", "large")
  const result = state === "stable" ? "Stable after " + last + " rounds" :
    state === "repeating" ? "Repeats every " + period + " rounds" : "Unresolved after " + last + " rounds"
  return h.col.key("forecast").style({ w: "full", grow: 1, minH: 0, gap: 12 }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Simulated meta"), h.spacer,
      h.text.style({ ...label, color: state === "stable" ? "success" : "warning" }).children(result)
    ),
    note(h, "Round 0 gives each form equal weight. Each round shifts half the field toward forms that win against the previous field. The percentages are model weights. They do not measure tournament usage."),
    h.row.style(center).children(
      h.text.style(label).children(`Round ${round} of ${last}`), h.spacer,
      button.key("first").prop("disabled", round === 0).prop("label", "Start").on("press", Msg.Round({ round: 0 })),
      button.key("back").prop("disabled", round === 0).prop("label", "Previous").on("press", Msg.Round({ round: round - 1 })),
      button.key("forward").prop("disabled", round === last).prop("label", "Next").on("press", Msg.Round({ round: round + 1 })),
      button.key("last").prop("disabled", round === last).prop("label", "Last").on("press", Msg.Round({ round: last }))
    ),
    note(h, "Top forms by weight  ·  Previous and selected round"),
    h.col.style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 4 }).children(
      ...top.map(({ row, weight, before }) => h.kit.listRow.key("meta-" + row.id)
        .prop("label", row.name).prop("height", 40).prop("selected", model.inspector.open && model.selected === row.id)
        .prop("detail", (100 * before).toFixed(2) + "%  →  " + (100 * weight).toFixed(2) + "%")
        .on("select", Msg.Inspect({ id: row.id })))
    )
  )
}
