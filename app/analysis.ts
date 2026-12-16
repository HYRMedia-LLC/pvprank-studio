import { type H, type Model, type Run, Msg, baseline, inputs, same } from "./model.ts"
import { center, count, heading, label, line, note, ratio, title } from "./display.ts"

type Balance = Run["report"]["balance"]
type Target = Balance["hardPairs"]
const grades = {
  excellent: "Excellent", good: "Good", aboveTarget: "Above target",
  needsReview: "Needs review", unavailable: "Unavailable"
}
const percent = (n: number | null) => n === null ? "N/A" : (100 * n).toFixed(2) + "%"
const limit = (n: number) => Math.round(100 * n) + "%"

// Keep the displayed value consistent with the band at a rounding boundary.
function reading(target: Target) {
  const { value, excellent, good, reviewAbove } = target
  if (value === null) return "N/A"
  const rounded = percent(value)
  return [excellent, good, reviewAbove].some(cutoff => value > cutoff && rounded === percent(cutoff))
    ? ">" + rounded : rounded
}

function comparison(h: H, now: Balance, before?: Balance, reference = "Current") {
  const compact = reference === "Current" && !!before
  const row = (name: string, meaning: string, target: Target, prior?: Target) => {
    const current = target.value
    const old = prior?.value ?? null
    const delta = current === null || old === null ? null : (current - old) * 100
    const change = delta === null ? "N/A" : delta === 0 ? "No change" :
      (delta < 0 ? "↓ " : "↑ ") + (Math.abs(delta) < 0.005 ? "<0.01" : Math.abs(delta).toFixed(2)) + " pp"
    const color = target.band === "unavailable" ? "muted" : target.band === "needsReview" ? "danger" :
      target.band === "aboveTarget" ? "warning" : "success"
    const ranges = `Excellent ≤ ${limit(target.excellent)}    ·    Good ≤ ${limit(target.good)}    ·    Needs review > ${limit(target.reviewAbove)}`
    return h.col.style({ w: "full", gap: 3 }).children(
      h.row.style(center).children(
        h.col.style({ grow: 1, shrink: true, minW: 0, gap: 2 }).children(
          h.text.style({ ...label, size: 13 }).children(name),
          note(h, grades[target.band] + (compact ? "  ·  Goal ≤ " + limit(target.good) : ""), { color, weight: "medium", lines: 2 })
        ),
        prior ? note(h, reading(prior), { w: 74, textAlign: "end" }) : null,
        h.text.style({ ...label, size: compact ? 14 : 17, w: 82, textAlign: "end" }).children(reading(target)),
        before ? note(h, change, { w: 90, textAlign: "end", color: !delta ? "muted" : delta < 0 ? "success" : "warning" }) : null
      ),
      compact ? null : note(h, ranges, { color: "text", lines: 2 }),
      compact ? null : note(h, meaning, { lines: 2 })
    )
  }
  return h.col.style({ w: "full", gap: 8 }).children(
    before ? h.row.style(center).children(
      h.spacer, note(h, reference, { w: 74, textAlign: "end" }),
      note(h, compact ? "After edit" : "Current", { w: 82, textAlign: "end" }),
      note(h, "Change", { w: 90, textAlign: "end" })
    ) : null,
    row("Hard pairs", "One-sided matchups with a winning rating of 700 or more.", now.hardPairs, before?.hardPairs),
    compact ? null : line(h),
    row("Peak pressure", "How strongly the most dominant form limits your choices.", now.pressure, before?.pressure),
    compact ? null : line(h),
    row("Cycle exposure", now.cycleExposure.value === null ? "At least three forms are required." :
      "How common and decisive rock-paper-scissors matchups are.", now.cycleExposure, before?.cycleExposure)
  )
}

function testButton(h: H, model: Model, key: string) {
  if (model.job === "optimize") {
    return h.kit.button.key("stop-search").prop("label", model.stopping ? "Stopping…" : "Stop search")
      .prop("disabled", model.stopping).on("press", Msg.StopSearch())
  }
  return h.kit.button.key(key).prop("label", "Test changes")
    .prop("disabled", !!model.job).on("press", Msg.Optimize())
}

export function balance(h: H, model: Model, run: Run) {
  const { report } = run
  const names = new Map(report.rows.map(row => [row.id, row.name]))
  const name = (id: string) => names.get(id) ?? title(id)
  const dominant = report.rows.filter(row => row.hardWins * 2 > report.rows.length - 1)
  const peak = report.threats[0]!
  const base = baseline(model)
  const differentShields = base && base.draft.shields !== run.draft.shields
  return h.col.key("balance").style({ w: "full", grow: 1, minH: 0, gap: 12, scroll: "y" }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Balance"), note(h, "Experimental  ·  Equal weights"), h.spacer,
      testButton(h, model, "test-balance")
    ),
    h.col.style({ w: "full", gap: 9, pad: 12, radius: 8, fill: "layer01" }).children(
      h.text.style({ ...label, size: 14 }).children(`${report.balance.met} of 3 targets met`),
      note(h, "Aim for Good or Excellent. Lower is better. Above target falls between Good and Needs review.", { lines: 3 }),
      comparison(h, report.balance, base?.report.balance, model.pinned ? "Pinned" : "Previous"),
      base ? note(h, `Compared with ${base.draft.name}  ·  ${count(base.report.rows.length)} → ${count(report.rows.length)} forms  ·  pp = percentage points`, { lines: 2 }) :
        note(h, "Test changes searches for rule combinations that meet all three targets.", { lines: 2 }),
      differentShields ? note(h, `Shields changed from ${base.draft.shields} to ${run.draft.shields} per side. This can change the results.`, { color: "warning", lines: 2 }) : null
    ),
    h.text.style({ ...heading, size: 15 }).children("Highest pressure"),
    note(h, `${name(peak.id)} has the highest pressure. Pressure rises with wins and hard wins. It falls when more strong opponents can beat the form.`, { lines: 3 }),
    dominant.length ? note(h, `${dominant.length} form${dominant.length === 1 ? " beats" : "s beat"} over half the field by a hard win. Check ${dominant.slice(0, 3).map(row => row.name).join(", ")}.`, { color: "warning", lines: 3 }) : null,
    note(h, "Select a form to inspect its losses. Counters here win against it and score at least 45% of possible points across the field.", { lines: 3 }),
    ...report.threats.slice(0, 5).map(threat =>
      h.kit.listRow.key("threat-" + threat.id).prop("label", name(threat.id))
        .prop("height", 40).prop("selected", model.inspector.open && model.selected === threat.id).prop("detail", threat.counters + " counters")
        .prop("badge", ratio(threat.pressure)).on("select", Msg.Inspect({ id: threat.id }))
    ),
    line(h),
    h.text.style({ ...heading, size: 15 }).children("Counter cycles"),
    h.row.style(center).children(
      note(h, count(report.cycleCount)), note(h, "cycles"), note(h, " · " + count(report.hardCycles) + " with three hard wins")
    ),
    note(h, report.cycleExposure === null ? "Cycle exposure needs at least three forms." :
      "Cycle exposure uses the weakest win in each cycle and zero for other groups of three. It averages these values across all groups.", { lines: 3 }),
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

const revisited = (n: number) => `Revisited ${n} earlier ${n === 1 ? "choice" : "choices"}`

function outcome(search: NonNullable<Model["suggestions"]>) {
  switch (search.stop) {
    case "targetsMet": return search.improved ? "Found a change that meets all three targets." : "All three targets are met. Keep the current rules."
    case "missingExposure": return "Add a third eligible form to test cycle exposure and optimize the cup."
    case "noImprovement": return "No more combinations to test with these edits."
    case "searchLimit": return `Stopped after ${search.backtrackLimit} tests without a better result.`
    case "stopped": return "Search stopped. Only completed tests are shown."
  }
}

export function optimize(h: H, model: Model, run: Run) {
  const { suggestions, progress } = model
  const stale = !same(run.draft, inputs(model.editor))
  const current = run.report.balance
  return h.col.key("experiments").style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 12 }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Rule experiments"), h.spacer,
      testButton(h, model, "optimize")
    ),
    note(h, model.stopping ? "Finishing the current ranking and keeping completed tests…" :
      progress?.backtracks ? `Trying other combinations. Studio will stop in ${progress.remaining} more tests unless it finds a better result.` :
      model.job === "optimize" ? progress ? "Testing edits. If progress stalls, Studio will revisit earlier choices." : "Ranking the current draft…" :
      stale ? "Test changes ranks your edited cup first. It then searches for rules that meet all three targets." :
      "Studio aims for all three targets. If progress stalls, it returns to earlier choices and tries other combinations.", { lines: 3 }),
    progress ? h.col.style({ w: "full", gap: 10, pad: 12, radius: 8, fill: "layer01" }).children(
      h.text.key(progress.tested ? "search-progress" : "search-start").style({ ...label, size: 14, lines: 2 }).children(
        `${progress.tested} tested  ·  Best so far  ·  ${progress.edits} edit${progress.edits === 1 ? "" : "s"}  ·  ${progress.balance.met} of 3 targets met`
      ),
      progress.backtracks ? note(h, revisited(progress.backtracks)) : null,
      comparison(h, progress.balance)
    ) : null,
    suggestions ? h.text.key("search-outcome").style({ ...label, size: 13, lines: 3 }).children(
      (suggestions.trials.length ? `${suggestions.trials.length} alternatives tested. ` : "") + outcome(suggestions)
    ) : null,
    suggestions?.backtracks ? h.text.key("revisited").style(label).children(revisited(suggestions.backtracks)) : null,
    suggestions?.trials.length ? note(h, "Studio adds the gaps above each goal as a fraction of that goal. Smallest total first. Changes use percentage points (pp). Try & rank updates the draft. Undo restores it.", { lines: 3 }) :
      !stale && !progress ? comparison(h, current) : null,
    ...(suggestions?.trials.slice(0, model.trialLimit) ?? []).map((item, i) =>
      h.col.key("experiment-" + i).style({ w: "full", gap: 8, pad: 12, radius: 8, fill: "layer01" }).children(
        h.row.style(center).children(
          h.text.style({ ...label, grow: 1, shrink: true, lines: Math.max(4, item.edits * 2), size: 14 }).children(item.action),
          h.kit.button.key("try-" + i).prop("label", "Try & rank").prop("disabled", !!model.job)
            .on("press", Msg.TryEdit({ index: i }))
        ),
        note(h, `${i === 0 && suggestions?.improved ? "Best found  ·  " : ""}${current.met} → ${item.balance.met} of 3 targets met  ·  ${item.edits} edit${item.edits === 1 ? "" : "s"}`, { color: "text", weight: "medium", lines: 2 }),
        note(h, `Keeps ${item.retainedSpecies} of ${suggestions?.originalSpecies} original species  ·  ${item.species} eligible after edits`, { lines: 2 }),
        comparison(h, item.balance, current)
      )
    ),
    suggestions && suggestions.trials.length > model.trialLimit
      ? h.kit.button.key("more-trials").prop("label", "Show more alternatives").on("press", Msg.MoreTrials()) : null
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
