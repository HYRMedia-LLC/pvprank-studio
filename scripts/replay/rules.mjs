import assert from "node:assert/strict"
import {
  awaitField, cli, click, press, read, render, type
} from "./harness.mjs"

// The conditions and the team rules are sentences. The number on a choice is the change in the forms.
export function conditions() {
  const { report } = cli(["analyze", "examples/willpower.json"])
  const open = click(1.5, "edit-conditions")
  const field = conditions => {
    const draft = read("examples/willpower.json")
    return cli(["analyze", "-"], JSON.stringify({ ...draft, advanced: { eligibility: conditions } })).report.rows.length
  }
  const left = field({ not: { tag: "legendary" } })
  const view = render("conditions", [open, click(2.2, "no-legendary"), { t: 2.6, type: "move", key: "condition-remove-0", wait_s: 30 }], 3.4)
  view.has("Conditions", String(left), "of 334 forms stay")
  const ran = render("conditions-run", [open, click(2.2, "no-legendary"), click(2.8, "rules-done"), click(3.2, "run"), awaitField(3.6, left)], 4.4)
  ran.has("Complete", String(left))
  // The section shows the effect of each choice also when the cup had conditions before it opened.
  const again = render("conditions-again", [
    open, click(2.2, "no-legendary"), click(2.8, "rules-done"), click(3.2, "shadows"), click(4.2, "edit-conditions")
  ], 6)
  again.has("Only", "No")
  assert(!again.shows("…"))
  render("conditions-removed", [
    open, click(2.2, "no-legendary"), click(2.8, "condition-remove-0")
  ], 3.6).has("334")

  // Ten Galarian forms get no Overall score, and Studio does not show a rank for them.
  const small = render("small-cup", [
    open, click(2, "condition-search"), type(2.2, "galarian"), click(3, "only-galarian"), click(3.6, "run"), awaitField(4, 14)
  ], 5)
  small.has("Complete")
  assert(small.element("no-ranking").text.includes("These lists have scores: Leads"))
  // Three forms can meet each balance target, but they cannot make a roster of six.
  const team = render("no-team", [
    open, click(2, "condition-search"), type(2.2, "paldean"), click(3, "only-paldean"), click(3.6, "run"), awaitField(4, 3),
    click(4.4, "tabs/segment2")
  ], 5.4)
  assert.equal(team.element("no-team").text, "This cup has no legal team. The team needs 6 Pokémon, but the cup has 3. Change the rules first.")
  // Matchups, the rule pane and the CLI give the same reason, also without team rules.
  const few = "The team needs 6 Pokémon, but the cup has 3."
  const pairs = render("board-small", [
    open, click(2, "condition-search"), type(2.2, "paldean"), click(3, "only-paldean"), click(3.6, "run"), awaitField(4, 3),
    click(4.4, "rules-done"), click(4.8, "tabs/segment1"), { t: 5.2, type: "move", key: "grid-shields", wait_s: 90 }
  ], 6)
  assert.equal(pairs.element("no-team").text, `This cup has no legal team. ${few} Change the rules first.`)
  assert.equal(pairs.element("team-problem-0").text, "⚠  " + few)
  assert(!pairs.element("core-pair-0"))
  const paldean = JSON.stringify({ ...read("examples/willpower.json"), advanced: { eligibility: { tag: "paldean" } } })
  const member = cli(["analyze", "-"], paldean).report.rows[0].id
  assert.equal(cli(["core", "-", "--names", member], paldean).brokenRule, few)
  assert.equal(cli(["optimize", "-"], paldean).problem, few)
}

export function teamRules() {
  const { report } = cli(["analyze", "examples/willpower.json"])
  const separate = render("no-separate-types", [click(1.5, "edit-team"), click(2, "no-shared-types")], 3.4)
  assert.equal(separate.element("team-problem-0").text, "⚠  The cup does not have 6 Pokémon without a shared type.")
  const limit = [click(1.5, "edit-team"), click(2, "limit-add"), click(2.4, "team-search"), type(2.6, "steel"), press(3.2, "Enter")]
  const steel = report.rows.filter(row => row.types.includes("steel")).length
  render("team-limit", limit, 5).has("Steel: at most 1", steel + " forms")
  // PvPRank takes one type without a name. Studio offers the rules that PvPRank adds.
  render("publish-team", [...limit, click(3.8, "tabs/segment6"), { t: 4.2, type: "move", key: "adopt", wait_s: 30 }], 5)
    .has("Steel: at most 1.", "Mega or Primal: at most 1.", "Apply team rules")
  const level = render("level-cap", [click(1.5, "level-trigger"), click(2, "option0")], 2.8)
  level.has("Level 40")
}
