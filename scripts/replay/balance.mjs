import assert from "node:assert/strict"
import {
  awaitField, awaitSearch, cli, click, press, rankOf, read, render, type
} from "./harness.mjs"

export function balance() {
  const original = "examples/willpower.json"
  const base = cli(["analyze", original, "--matrix"])
  const forecast = render("meta", [click(1.6, "tabs/segment5")], 2.2)
  forecast.has("Unresolved after 50 rounds", "Round 50 of 50")
  assert.match(forecast.element("meta-state").text, /Do not read it as the final meta/)
  const estimate = cli(["optimize", original])
  assert.deepEqual(estimate.balance, base.report.balance)
  assert.equal(estimate.stop, "editLimit")
  assert(estimate.improved)
  assert.equal(estimate.editLimit, 10)
  assert(estimate.tested > estimate.trials.length)
  assert(estimate.trials[0].edits > 3)
  assert(estimate.trials[0].balance.cycleExposure.value < 0.045)
  assert(estimate.trials[0].balance.pressure.value < 0.44)
  // The optimizer changes species and form rules. The types set the theme of the cup.
  for (const t of estimate.trials) {
    assert.deepEqual([t.draft.types, t.draft.excludedTypes], [base.draft.types, base.draft.excludedTypes], t.id)
    assert(t.draft.exceptions.length <= base.draft.exceptions.length + 3, t.id)
    assert(base.draft.bans.every(id => t.draft.bans.includes(id)), t.id)
    assert(t.edits <= 10, t.id)
  }
  const trial = cli(["analyze", "-"], JSON.stringify(estimate.trials[0].draft)).report
  assert.deepEqual(estimate.trials[0].balance, trial.balance)
  const balanced = cli(["optimize", "-"], JSON.stringify(cli(["community", "gymbreakers"])))
  assert.equal(balanced.stop, "targetsMet")
  assert.equal(balanced.balance.met, 3)
  assert.deepEqual(balanced.trials, [])
  const experiments = render("experiments", [
    click(1.6, "tabs/segment3"), click(2.1, "optimize"), awaitSearch(2.6, "search-outcome"),
    click(2.9, "trial-next"), { t: 3, type: "move", key: "try-1", wait_s: 30 }, click(3.1, "trial-prev"), click(3.5, "try-0"),
    awaitField(4, trial.rows.length), click(4.4, "target-help")
  ], 5)
  experiments.has("Complete", "Undo", "Balance", "Previous", "Peak pressure",
    `${trial.balance.met} of 3 targets met`, "Good",
    "Excellent ≤ 40%    ·    Good ≤ 45%    ·    Needs review > 50%",
    "Excellent ≤ 40%    ·    Good ≤ 50%    ·    Needs review > 60%",
    "Excellent ≤ 3%    ·    Good ≤ 4%    ·    Needs review > 5%",
    (100 * trial.cycleExposure).toFixed(2) + "%",
    `Experimental  ·  Strongest 200 of ${trial.rows.length} forms  ·  Lower is better.`)
  const cost = (search, t) => `${search.originalForms} to ${t.forms} forms  ·  ${t.retainedSpecies} of ${search.originalSpecies} species stay`
  assert.equal(experiments.element("trial-cost").text, cost(estimate, estimate.trials[0]))
}

export function searchOptions() {
  const original = "examples/willpower.json"
  const base = cli(["analyze", original, "--matrix"])
  // The search obeys the same options in both clients.
  const limited = cli(["optimize", original, "--max-edits", "3", "--keep-shadows", "--never-ban", "Hoopa"])
  assert.equal(limited.editLimit, 3)
  assert(limited.trials.every(t => t.draft.shadows && t.edits <= 3 && !t.draft.bans.includes("hoopa")))
  const options = render("search-options", [
    click(1.6, "tabs/segment3"), click(2, "keep-shadows"), click(2.3, "never-ban"), type(2.5, "hoopa"),
    click(3, "never-ban-add"), click(3.3, "max-edits-trigger"), click(3.7, "option2"), click(4.2, "optimize"), awaitSearch(4.6, "search-outcome")
  ], 5.2)
  assert(options.element("search-outcome").text.startsWith(`${limited.tested.toLocaleString("en-US")} alternatives tested.`))
  // The focus moves to the result when the button of an action goes away.
  assert(options.element("search-outcome").focused)
  const shields = cli(["shields", original]).balances
  assert.deepEqual(shields[1], base.report.balance)
  const threat = base.report.threats[0].id
  const at = rankOf(base.report, threat)
  const losses = base.report.matrix[at].filter((rating, i) => i !== at && rating < base.report.matrix[i][at]).length
  render("shields", [
    click(1.6, "tabs/segment2"), click(2, "compare-shields"), { t: 2.4, type: "move", key: "shield-counts", wait_s: 90 },
    { t: 2.6, type: "wheel", key: "shield-counts", dy: -200 }, click(3.2, "threat-" + threat)
  ], 4.2).has("0 shields", "2 shields", (100 * shields[2].cycleExposure.value).toFixed(2) + "%", `${losses} of 333`)
  const stopped = render("stopped", [
    click(1.6, "tabs/segment3"), click(2.1, "optimize"),
    // The Willpower search takes about two seconds. Stop it as soon as the first progress shows.
    { t: 2.6, type: "move", key: "search-progress", wait_s: 30 }, click(2.7, "stop-search"),
    { t: 3.3, type: "move", key: "optimize", wait_s: 30 }
  ], 3.9)
  stopped.has("Complete", "Test changes")
  assert(stopped.element("try-0"))
  assert(!stopped.element("stop-search"))
  assert(stopped.element("search-outcome").focused)
  const edited = { ...base.draft, shadows: false }
  const after = cli(["analyze", "-"], JSON.stringify(edited)).report
  const tested = render("test-edited", [
    click(1.6, "shadows"), click(2, "tabs/segment2"), click(2.5, "test-balance"),
    awaitSearch(3, "search-outcome"), awaitField(3.5, after.rows.length), { t: 4, type: "move", key: "try-0", wait_s: 30 },
    { t: 4.2, type: "wheel", key: "trial-cost", dy: -2000 }, click(4.8, "target-help")
  ], 5.6, { size: "1080x740", theme: "dark" })
  tested.has("Complete", "Effect of each edit", "Alternatives", (100 * after.cycleExposure).toFixed(2) + "%", "Good")
  assert.match(tested.element("search-outcome").text, /No result with up to 10 edits meets all three targets/)
}

export function trialFocus() {
  const original = "examples/willpower.json"
  const estimate = cli(["optimize", original])
  const trial = cli(["analyze", "-"], JSON.stringify(estimate.trials[0].draft)).report
  // Space presses the control with the focus. It must not press a control that has no part in the action.
  const tried = [
    click(1.6, "tabs/segment3"), click(2.1, "optimize"), awaitSearch(2.6, "search-outcome"), press(2.9, " "),
    click(3.2, "try-0"), awaitField(3.6, trial.rows.length), press(4, " ")
  ]
  const applied = render("trial-focus", tried, 4.6)
  applied.has("Draft comparison")
  assert(applied.element("balance-title").focused)
  const keptTrial = render("trial-saved", [...tried, click(4.4, "save-trial"), { t: 4.8, type: "move", key: "trial-saved", wait_s: 30 }, press(5.2, " ")], 5.8)
  assert(keptTrial.element("trial-saved").focused)
  assert(!keptTrial.element("rule-sheet"))
}
