import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  awaitField, awaitInspector, checkRankings, checkRow, cli, click, proof, rankOf, record, render, rerun,
  type
} from "./harness.mjs"

export function revisions() {
  const original = "examples/willpower.json"
  const revised = "examples/charm.json"
  const base = cli(["analyze", original, "--matrix"])
  const charm = cli(["analyze", revised, "--matrix"])
  const [murkrow, shadow] = ["murkrow_shadow", "gardevoir_shadow"].map(id => rankOf(charm.report, id))
  const allowBoth = [
    click(1.8, "edit-gardevoir"), click(2, "gardevoir/segment2"), click(2.3, "fast/segment2"),
    click(2.6, "run"), awaitField(3, 336)
  ]
  const changed = render("charm", [
    click(1.6, "save"), ...allowBoth, click(4.2, "save"), click(4.4, "search"), type(4.6, "gardevoir"),
    click(5.2, "row-gardevoir_shadow")
  ], 5.9)
  for (const i of [shadow, rankOf(charm.report, "gardevoir")]) checkRow(changed, charm.report.rows[i], i)
  const row = charm.report.rows[shadow]
  changed.has(row.score.toFixed(1), record(row, 336), "Elite TM")
  changed.has("Recent  1", "Gardevoir (Shadow)", "#20", "Charm", "Triple Axel", "Synchronoise", "New")
  if (proof) {
    const win = [...allowBoth, click(4, "search"), type(4.1, "gardevoir"), click(4.6, "row-gardevoir_shadow"),
      awaitInspector(4.7), click(5.1, "opponent-search"), type(5.4, "murkrow"), click(6, "match-murkrow_shadow"),
      { t: 6.3, type: "move", key: "evidence", wait_s: 30 }]
    render("win", win, 6.6).has("Win", "778  /  221")
    // Murkrow (Shadow) is also in the list of flips before the search. Paste the search as one change.
    // The clear button then shows that Studio applied the complete search.
    render("flip", [
      ...win, click(6.4, "hide-details"), click(6.5, "search/action"), click(6.7, "tabs/segment4"), click(7, "fast/segment1"),
      ...rerun(7.2), click(8, "tabs/segment4"), click(8.3, "row-gardevoir_shadow"), awaitInspector(8.4),
      click(8.8, "match-filter/segment3"), click(9.1, "opponent-search"), { t: 9.4, type: "paste", text: "murkrow" },
      { t: 9.6, type: "move", key: "opponent-search/action", wait_s: 30 }, click(9.9, "match-murkrow_shadow"),
      { t: 10.2, type: "move", key: "evidence", wait_s: 30 }
    ], 10.7).has("#155", "Confusion", "Loss", "Previous result  ·  Win", "248  /  751")
  }
  const [latest, first] = cli(["history"])
  if (proof) writeFileSync(join(proof, "history.json"), JSON.stringify([latest, first]))
  assert.equal(latest.parent, first.id)
  assert.deepEqual(first.draft, base.draft)
  assert.deepEqual(latest.draft, { ...charm.draft, name: base.draft.name })
  assert.deepEqual(cli(["analyze", "-", "--matrix"], JSON.stringify(latest.draft)).report, charm.report)
  const projectKey = "recent-" + first.id
  const recent = render("open-recent", [click(0.6, projectKey), awaitField(1, 336)], 2.4, { fresh: true })
  recent.has("Recent  1", "Willpower Cup", "Complete", "Cup rules", "336")
  checkRankings(recent, charm.report)
  assert(!recent.element("recent-" + latest.id))
  assert(!recent.element("create-format"))
  const older = render("open-older", [
    click(0.5, "formats"), click(1.1, "revision-1"), awaitField(1.6, 334)
  ], 2.4, { fresh: true })
  older.has("Recent  1", "334", "Latest #" + latest.id)
  assert.equal(older.element(projectKey).fill, recent.element(projectKey).fill)
  const compareSaved = [
    click(1.4, "tabs/segment4"), click(1.8, "pin"), click(2.2, projectKey),
    awaitField(2.6, 336), click(3.2, "tabs/segment4")
  ]
  render("pin-saved", compareSaved, 4).has("Pinned  ·  Willpower Cup", "Current  ·  Willpower Cup", "New")
  render("unpin-saved", [...compareSaved, click(3.7, "pin")], 4.3).has("Previous  ·  Willpower Cup", "New")
  const reopened = render("reopened", [
    click(1.6, "history"), click(2.1, "revision-0"), click(2.6, "run"), awaitField(3, 336), click(4.3, "tabs/segment2")
  ], 5.2)
  reopened.has("Complete", "Highest pressure", "Counter cycles",
    charm.report.cycleCount.toLocaleString("en-US"), (100 * charm.report.cycleExposure).toFixed(2) + "%")
}
