import assert from "node:assert/strict"
import { join } from "node:path"
import {
  awaitField, cli, click, press, read, render, run, type
} from "./harness.mjs"

export function matchups() {
  const original = "examples/willpower.json"
  const base = cli(["analyze", original, "--matrix"])
  const board = [click(1.5, "tabs/segment1"), { t: 1.9, type: "move", key: "grid-shields", wait_s: 90 }]
  const [first, second] = base.report.rows
  const grid = render("board", board, 2.6)
  assert(grid.cell(0, second.id).some(text => text.endsWith(String(base.report.matrix[0][1]))))
  const core = render("board-core", [...board, click(2.3, "grid-tick-" + first.id), click(2.6, "grid-tick-" + second.id)], 3.4)
  core.has("Best of 2", "Each number is one battle between two Pokémon. It is not a team win rate.")
  const { open, opponents } = cli(["core", "examples/willpower.json", "--names", `${first.id}, ${second.id}`, "--top", "12"])
  assert(open.length > 0)
  core.has(`${open.length} of ${opponents.length} open`)
  const nameOf = id => base.report.rows.find(row => row.id === id).name
  assert.equal(core.element("core-open").text, open.map(nameOf).join(", "))
  // The advice obeys the team rules, and names the rule that a core breaks.
  const [a, b] = base.report.rows.filter(row => row.types.includes("dark"))
  const limit = [click(1.5, "edit-team"), click(2, "limit-add"), click(2.4, "team-search"), type(2.6, "dark"), press(3.2, "Enter"), click(3.8, "tabs/segment1")]
  const ticks = [{ t: 4.2, type: "move", key: "grid-shields", wait_s: 90 }, click(4.6, "grid-tick-" + a.id)]
  const limits = { roster: { limits: [{ filter: { type: "dark" }, max: 1 }] } }
  const limited = names => cli(["core", "-", "--names", names, "--top", "12"], JSON.stringify({ ...read("examples/willpower.json"), advanced: limits }))
  const advice = render("board-rules", [...limit, ...ticks], 5.6)
  const { partners, brokenRule } = limited(a.id)
  assert.equal(brokenRule, null)
  for (const { id } of partners.slice(0, 3)) {
    assert(!base.report.rows.find(row => row.id === id).types.includes("dark"))
    assert(advice.element("core-add-" + id), id)
  }
  const rule = limited(`${a.id}, ${b.id}`).brokenRule
  assert.equal(rule, "Dark: at most 1.")
  render("board-broken", [...limit, ...ticks, click(5, "grid-tick-" + b.id)], 5.8).has("No full team can have this core. " + rule)
  // The next run has other forms, and ends while Matchups is closed.
  const megas = { ...read("examples/willpower.json"), advanced: limits, megas: true }
  const more = cli(["core", "-", "--names", a.id, "--top", "12"], JSON.stringify(megas)).partners.slice(0, 3)
  const field = cli(["analyze", "-"], JSON.stringify(megas)).report.rows
  const last = render("board-rerun", [...limit, click(4.2, "tabs/segment0"), click(4.6, "rules-done"), click(5, "megas"), click(5.4, "run"),
    awaitField(5.8, field.length), click(6.2, "tabs/segment1"), { t: 6.6, type: "move", key: "grid-shields", wait_s: 90 }, click(7, "grid-tick-" + a.id)], 8)
  assert(more.length > 0)
  for (const { id } of more) assert(last.element("core-add-" + id), id)
  // "Shadow" is a group of forms, and Return adds it.
  render("team-shadow", [click(1.5, "edit-team"), click(2, "limit-add"), click(2.4, "team-search"), type(2.6, "shadow"), press(3.4, "Enter")], 5)
    .has("Shadow: at most 1", base.report.rows.filter(row => row.id.endsWith("_shadow")).length + " forms")
  const opened = render("board-details", [...board, click(2.3, `cell-0-${second.id}`), { t: 2.7, type: "move", key: "evidence", wait_s: 30 }], 3.6)
  opened.has("vs. #2 " + second.name, `${base.report.matrix[0][1]}  /  ${base.report.matrix[1][0]}`, "0 shields", "2 shields")
}
