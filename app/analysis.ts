import { type H, type Draft, type Model, type Run, Msg, baseline, inputs, same } from "./model.ts"
import { center, count, heading, label, line, note, ratio, title, typeName } from "./display.ts"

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

const metrics = [
  ["hardPairs", "Hard pairs", "One-sided matchups with a winning rating of 700 or more."],
  ["pressure", "Peak pressure", "How strongly the most dominant form limits your choices."],
  ["cycleExposure", "Cycle exposure", "How common and decisive rock-paper-scissors matchups are."]
] as const

function targets(h: H, met: number) {
  return h.row.style({ align: "center", gap: 6 }).children(
    ...metrics.map((_, i) => h.box.style({ w: 7, h: 7, radius: 4, fill: i < met ? "success" : "border" })),
    note(h, `${met} of 3 targets met`)
  )
}

// Cycle exposure is much smaller than the other percentages. Give it its own scale.
function gauge(h: H, target: Target, width: number) {
  if (target.value === null) return null
  const scale = target.good < 0.1 ? Math.max(target.value, 0.07) : 1
  const value = Math.round(width * target.value / scale)
  const goal = Math.round(width * target.good / scale)
  const tone = target.value <= target.good ? "success" : target.band === "aboveTarget" ? "warning" : "danger"
  const segment = (start: number, end: number) => end > start
    ? h.box.style({ w: end - start, h: 3, fill: start < value ? tone : "border" }) : null
  return h.row.style({ align: "center" }).children(
    segment(0, Math.min(goal, value)), segment(value, goal),
    h.box.style({ w: 2, h: 7, fill: "text" }),
    segment(goal, value), segment(Math.max(goal, value), width)
  )
}

function comparison(h: H, now: Balance, before?: Balance, reference = "Current", progress = false) {
  const proposed = !!before && reference === "Current"
  const col = (text: string, w = 66) => note(h, text, { w, textAlign: "end" })
  return h.col.style({ w: "full", gap: 6 }).children(
    h.row.style(center).children(
      note(h, "Balance"), h.spacer, before ? col(reference) : null,
      col(proposed ? "Proposed" : progress ? "Best" : "Current"), col("Target", 54),
      before && !proposed ? col("Change", 82) : null
    ),
    line(h),
    ...metrics.map(([key, name, meaning]) => {
      const target = now[key]
      const old = before?.[key].value ?? null
      const delta = target.value === null || old === null ? null : (target.value - old) * 100
      const change = delta === null ? "N/A" : delta === 0 ? "No change" :
        (delta < 0 ? "↓ " : "↑ ") + (Math.abs(delta) < 0.005 ? "<0.01" : Math.abs(delta).toFixed(2)) + " pp"
      const color = target.band === "unavailable" ? "muted" : target.band === "needsReview" ? "danger" :
        target.band === "aboveTarget" ? "warning" : "success"
      return h.col.key("metric-" + key).style({ w: "full", gap: 8 }).children(
        h.row.style(center).children(
          h.col.style({ grow: 1, shrink: true, minW: 0, gap: 5 }).children(
            h.row.style({ align: "center", gap: 5 }).children(
              h.text.style({ ...label, size: 13, help: meaning }).children(name),
              target.value !== null && target.value <= target.good
                ? note(h, "✓", { color: "success", label: "Target met" }) : null
            ),
            gauge(h, target, before && !proposed ? 136 : 194)
          ),
          before ? col(reading(before[key])) : null,
          h.text.style({ ...label, size: 13, color, w: 66, textAlign: "end" }).children(reading(target)),
          col("≤ " + limit(target.good), 54),
          before && !proposed ? note(h, change, { w: 82, textAlign: "end", color: !delta ? "muted" : delta < 0 ? "success" : "warning" }) : null
        ),
        line(h)
      )
    })
  )
}

function targetDetails(h: H, balance: Balance, compact = false) {
  return h.col.style({ w: "full", gap: 8 }).children(
    compact ? null : h.text.style({ ...heading, size: 15 }).children("Balance targets"),
    ...metrics.map(([key, name, meaning]) => {
      const target = balance[key]
      return h.col.style({ w: "full", gap: 3 }).children(
        h.row.style(center).children(
          h.text.style(label).children(name),
          note(h, grades[target.band] + (compact ? "  ·  Goal ≤ " + limit(target.good) : ""))
        ),
        note(h, target.value === null ? "At least three forms are required." : meaning),
        compact ? null : note(h, `Excellent ≤ ${limit(target.excellent)}    ·    Good ≤ ${limit(target.good)}    ·    Needs review > ${limit(target.reviewAbove)}`)
      )
    })
  )
}

function ruleChanges(h: H, model: Model, before: Draft, after: Draft, counts: NonNullable<Model["appliedTrial"]>, met?: number) {
  const added = (a: readonly string[], b: readonly string[]) => b.filter(x => !a.includes(x))
  const name = (id: string) => model.pokemon.find(p => p.id === id)?.name ?? title(id)
  const row = (name: string, values: readonly string[], types = false) => values.length
    ? h.row.style({ w: "full", gap: 8, align: "start" }).children(
      note(h, name, { w: 90 }),
      types ? h.row.style({ grow: 1, shrink: true, wrap: true, gap: 8 }).children(...values.map(t => typeName(h, t))) :
        h.text.style({ size: 13, grow: 1, shrink: true, wrap: "anywhere" }).children(values.join(", "))
    ) : null
  const forms = []
  if (before.shadows !== after.shadows) forms.push(after.shadows ? "Allow Shadow" : "Ban Shadow")
  if (before.megas !== after.megas) forms.push(after.megas ? "Allow Mega" : "Ban Mega")
  return h.col.style({ w: "full", gap: 6 }).children(
    h.row.style(center).children(
      h.text.style({ ...label, size: 14 }).children(counts.edits + (counts.edits === 1 ? " rule change" : " rule changes")),
      h.spacer, met === undefined ? null : targets(h, met)
    ),
    note(h, `Keeps ${counts.retainedSpecies} of ${counts.originalSpecies} original species  ·  ${counts.species} eligible after edits`),
    row("Allow types", added(before.types, after.types), true),
    row("Drop types", added(after.types, before.types), true),
    row("Forms", forms),
    row("Ban", added(before.bans, after.bans).map(name)),
    row("Lift ban", added(after.bans, before.bans).map(name)),
    row("Exceptions", added(before.exceptions, after.exceptions).map(name)),
    row("Remove exceptions", added(after.exceptions, before.exceptions).map(name))
  )
}

function testButton(h: H, model: Model, key: string, primary = false) {
  if (model.job === "optimize") {
    return h.kit.button.key("stop-search").prop("label", model.stopping ? "Stopping…" : "Stop search")
      .prop("disabled", model.stopping).on("press", Msg.StopSearch())
  }
  return h.kit.button.key(key).prop("label", "Test changes")
    .prop("variant", primary ? "submit" : "neutral").prop("size", primary ? "large" : "regular")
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
  const applied = model.appliedTrial && !model.job && model.previous && same(run.draft, inputs(model.editor))
    ? model.appliedTrial : null
  const saved = model.saved && same(model.saved.draft, run.draft)
  return h.col.key("balance").style({ w: "full", grow: 1, minH: 0, gap: 12, scroll: "y" }).children(
    h.row.style(center).children(
      h.text.style(heading).children(applied ? "Draft comparison" : "Balance"), h.spacer,
      targets(h, report.balance.met)
    ),
    comparison(h, report.balance, base?.report.balance, model.pinned ? "Pinned" : "Previous"),
    applied && model.pinned ? note(h, "The scores use your pinned run. The rule changes below use your previous draft.") : null,
    applied && model.previous ? ruleChanges(h, model, model.previous.draft, run.draft, applied) : null,
    applied ? h.row.style(center).children(
      h.kit.button.key("undo-trial").prop("label", "Undo").prop("variant", "outline").prop("size", "large")
        .prop("disabled", model.saving || !model.past.length).on("press", Msg.Undo()),
      h.spacer,
      h.kit.button.key("save-trial").prop("label", saved ? "Saved locally" : "Save revision").prop("variant", "submit").prop("size", "large")
        .prop("disabled", model.saving || !!saved).on("press", Msg.Save({ asNew: false }))
    ) : null,
    base ? note(h, `Compared with ${base.draft.name}  ·  ${count(base.report.rows.length)} → ${count(report.rows.length)} forms  ·  pp = percentage points`, { lines: 2 }) : null,
    differentShields ? note(h, `Shields changed from ${base.draft.shields} to ${run.draft.shields} per side. This can change the results.`, { color: "warning", lines: 2 }) : null,
    h.row.style(center).children(
      note(h, "Experimental  ·  Equal weights  ·  Lower is better."), h.spacer, testButton(h, model, "test-balance")
    ),
    targetDetails(h, report.balance),
    line(h),
    h.text.style({ ...heading, size: 15 }).children("Highest pressure"),
    note(h, `${name(peak.id)} has the highest pressure. Pressure rises with wins and hard wins. It falls when more strong opponents can beat the form.`, { lines: 3 }),
    dominant.length ? note(h, `${dominant.length} form${dominant.length === 1 ? " beats" : "s beat"} over half the field by a hard win. Check ${dominant.slice(0, 3).map(row => row.name).join(", ")}.`, { color: "warning", lines: 3 }) : null,
    note(h, "Select a form to inspect its losses. Counters here win against it and score at least 45% of possible points across the field.", { lines: 3 }),
    ...report.threats.slice(0, 5).map(threat =>
      h.kit.listRow.key("threat-" + threat.id).prop("label", name(threat.id))
        .prop("height", 40).prop("selected", model.details && model.inspector.open && model.selected === threat.id).prop("detail", threat.counters + " counters")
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
            .prop("detail", String(cycle.ratings[i])).prop("height", 40).prop("selected", model.details && model.inspector.open && model.selected === id && model.opponent === opponent)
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

function trialPicker(h: H, search: NonNullable<Model["suggestions"]>, index: number) {
  const total = search.trials.length
  const select = (value: number) => Msg.SelectTrial({ index: value })
  return h.row.style(center).children(
    h.kit.select.key("trial-select").prop("label", "Alternative").prop("appearance", "field")
      .prop("width", 158).prop("value", String(index))
      .prop("options", search.trials.map((trial, i) => ({
        value: String(i),
        label: (i === 0 && search.improved ? "Best" : "#" + (i + 1)) +
          " · " + trial.edits + (trial.edits === 1 ? " edit" : " edits")
      }))).on("change", value => select(Number(value))),
    h.spacer,
    h.kit.button.key("trial-prev").prop("label", "Previous").prop("disabled", !index).on("press", select(index - 1)),
    note(h, `${index + 1} / ${total}`),
    h.kit.button.key("trial-next").prop("label", "Next").prop("disabled", index + 1 >= total).on("press", select(index + 1))
  )
}

export function optimize(h: H, model: Model, run: Run) {
  const { suggestions, progress, trialIndex } = model
  const stale = !same(run.draft, inputs(model.editor))
  const current = run.report.balance
  const item = suggestions?.trials[trialIndex]
  const testing = model.job === "optimize"
  const balance = item?.balance ?? progress?.balance ?? current
  return h.col.key("experiments").style({ w: "full", grow: 1, minH: 0, gap: 10 }).children(
    suggestions && item ? trialPicker(h, suggestions, trialIndex) : h.row.style(center).children(
      h.text.style(heading).children(testing ? "Rule experiments" : "Balance targets"),
      h.spacer, stale && !progress ? null : targets(h, balance.met)
    ),
    h.col.key("review-" + trialIndex).style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 10 }).children(
      progress ? h.text.key(progress.tested ? "search-progress" : "search-start").style({ ...label, size: 13, role: "status" })
        .children(`${progress.tested} tested  ·  Best so far  ·  ${progress.edits} edit${progress.edits === 1 ? "" : "s"}`) : null,
      progress?.backtracks ? note(h, revisited(progress.backtracks)) : null,
      !stale || progress ? comparison(h, balance, item ? current : undefined, "Current", !!progress) : null,
      suggestions && item ? ruleChanges(h, model, run.draft, item.draft, { ...item, originalSpecies: suggestions.originalSpecies }, balance.met) : null,
      item ? h.kit.listRow.key("search-details").prop("height", 28).prop("label", "Rule experiments")
        .prop("icon", model.showTargets ? "triangleDown" : "triangleRight").on("select", Msg.ToggleTargets()) : null,
      suggestions ? h.text.key("search-outcome").style({ ...label, role: "status" }).children(
        (suggestions.trials.length ? `${suggestions.trials.length} alternatives tested. ` : "") + outcome(suggestions)
      ) : null,
      suggestions?.backtracks && (!item || model.showTargets) ? h.text.key("revisited").style(label).children(revisited(suggestions.backtracks)) : null,
      item && !model.showTargets ? null : note(h, model.stopping ? "Finishing the current step and keeping completed tests…" :
        progress?.backtracks ? `Trying other combinations. Studio will stop in ${progress.remaining} more tests unless it finds a better result.` :
        testing ? progress ? "Testing edits. If progress stalls, Studio will revisit earlier choices." : "Ranking the current draft…" :
        stale ? "Test changes ranks your edited cup first. It then searches for rules that meet all three targets." :
        item ? "Studio lists the smallest total gap first. It measures each gap above a target as a fraction of that target." :
        "Lower is better. A rule change can improve one target and worsen another."),
      item && model.showTargets ? note(h, item.action, { selectable: true, wrap: "anywhere" }) : null,
      !item && !testing ? h.row.style(center).children(
        suggestions?.trials.length ? h.kit.button.key("view-results").prop("label", "View results")
          .prop("variant", "outline").on("press", Msg.SelectTrial({ index: 0 })) : null,
        h.spacer, testButton(h, model, "optimize", true)
      ) : null,
      !testing && !stale && !item ? h.kit.listRow.key("target-help").prop("height", 28)
        .prop("label", "What do the targets measure?").prop("icon", model.showTargets ? "triangleDown" : "triangleRight")
        .on("select", Msg.ToggleTargets()) : null,
      !testing && !stale && model.showTargets ? targetDetails(h, balance, true) : null
    ),
    item || testing ? h.row.style(center).children(
      item ? h.kit.button.key("back-targets").prop("label", "Back to targets")
        .prop("variant", "outline").prop("size", "large").on("press", Msg.SelectTrial({ index: -1 })) : null,
      h.spacer, testButton(h, model, "optimize"),
      item ? h.kit.button.key("try-" + trialIndex).prop("label", "Try & rank").prop("variant", "submit")
        .prop("size", "large").prop("disabled", !!model.job || stale).on("press", Msg.TryEdit({ index: trialIndex })) : null
    ) : null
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
        .prop("label", row.name).prop("height", 40).prop("selected", model.details && model.inspector.open && model.selected === row.id)
        .prop("detail", (100 * before).toFixed(2) + "%  →  " + (100 * weight).toFixed(2) + "%")
        .on("select", Msg.Inspect({ id: row.id })))
    )
  )
}
