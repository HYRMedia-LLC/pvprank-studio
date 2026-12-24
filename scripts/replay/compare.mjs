import assert from "node:assert/strict"
import {
  awaitField, awaitInspector, cli, click, render, rerun, run, type
} from "./harness.mjs"

export function comparison() {
  const first = render("first-unpin", [click(1.5, "tabs/segment4"), click(2, "pin"), click(2.5, "pin")], 3.1)
  first.has("Rank changes", "Pin current run")
  assert(!first.element("row-murkrow_shadow"))

  render("new-baseline", [
    click(1.4, "tabs/segment4"), click(1.8, "pin"), click(2.2, "new-format"),
    click(2.6, "league-1500"), click(3, "choose-electric"), click(3.2, "choose-grass"), click(3.4, "choose-water"),
    click(3.9, "create-format"), awaitField(4.3, 501), click(5.5, "tabs/segment4")
  ], 6).has("Pin current run", "Change a rule and run again. Studio compares the next run with this one. Pin a run to keep it as the baseline.")

  const pinned = [
    click(1.8, "edit-gardevoir"), click(2, "gardevoir/segment2"), click(2.3, "fast/segment2"),
    click(2.6, "run"), awaitField(3, 336), click(4, "tabs/segment4"), click(4.4, "pin")
  ]
  const restored = render("unpin", [
    ...pinned.slice(0, -1), click(4.4, "row-gardevoir_shadow"), awaitInspector(4.5), click(4.9, "pin"), click(5.3, "match-filter/segment3"), click(5.7, "pin")
  ], 6.2)
  restored.has("Previous  ·  Willpower Cup", "335 of 335")
  for (const id of ["gardevoir_shadow", "gardevoir"]) assert.equal(restored.row(id).at(-1), "New")

  const confusion = [...pinned, click(4.8, "fast/segment1"), ...rerun(5)]
  const fixed = render("pinned", [
    ...confusion, click(6.4, "gardevoir/segment1"), click(6.7, "run"), awaitField(7, 335)
  ], 8.1)
  fixed.has("Complete", "Pinned  ·  Willpower Cup")
  assert.deepEqual(fixed.row("gardevoir_shadow").slice(-3), ["20", "·", "Left"])
  const recent = render("recent", [
    ...confusion, click(6.4, "fast/segment2"), ...rerun(6.7), ...rerun(8), click(9.3, "pin")
  ], 10)
  recent.has("Complete", "Previous  ·  Willpower Cup")
  assert.deepEqual(recent.row("gardevoir_shadow").slice(-3), ["155", "20", "↑ 135"])
}

// A ban shows in words. A form that left opens its details from the baseline.
export function ban() {
  const banned = [
    click(1.5, "species-search"), type(1.7, "annihilape"), click(2.4, "species-add-annihilape"), click(2.8, "run"), awaitField(3.1, 332)
  ]
  const left = render("left", [
    ...banned, click(4, "shields/segment0"), click(4.3, "run"),
    { t: 4.6, type: "move", key: "run", wait_s: 30 }, click(6, "tabs/segment4"), click(6.6, "row-annihilape")
  ], 7.4)
  left.has("Banned: Annihilape and its Shadow", "229 of 333 wins at 1 shield  ·  26 hard losses")
  assert.deepEqual(left.row("annihilape").slice(-3), ["2", "·", "Left"])
  const open = render("open-form-left", [...banned.slice(0, 3), click(2.6, "row-annihilape"), click(3, "run"), awaitField(3.3, 332)], 4.2)
  open.has("Annihilape", "This form is not in the cup of the last run.", "Show details before the change")
}

export function search() {
  const { report } = cli(["analyze", "examples/willpower.json"])
  render("search-order", [click(1.5, "search"), { t: 1.8, type: "paste", text: "shadow muk poison" }], 2.6)
    .has("Pokémon  ·  1", "Muk (Alolan) (Shadow)")
  const punch = report.rows.filter(row => row.moves.includes("ICE_PUNCH")).length
  render("search-attack", [click(1.5, "search"), { t: 1.8, type: "paste", text: "ice punch" }], 2.6)
    .has("Pokémon  ·  " + punch, "uses Ice Punch")
  const dark = report.rows.filter(row => row.types.includes("dark")).length
  render("type-filter", [click(1.5, "type-filter-trigger"), click(2, "option2")], 2.8)
    .has("Dark  ·  " + dark, "Pokémon  ·  " + dark)
}
