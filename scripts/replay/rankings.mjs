import assert from "node:assert/strict"
import {
  checkRankings, cli, click, edge, press, proof, rankOf, read, record, render, type
} from "./harness.mjs"

export function rankings() {
  const original = "examples/willpower.json"
  const base = cli(["analyze", original, "--matrix"])
  const before = render("baseline", [], 2.5)
  checkRankings(before, base.report)
  // The details show the rank and the score of the selected list.
  const lead = base.report.rankings.leads[2]
  const leads = render("leads", [click(1.5, "role/segment1"), click(2, "row-" + lead.id)], 2.8)
  assert.equal(leads.row(lead.id)[0], "3")
  const leadRow = base.report.rows.find(row => row.id === lead.id)
  leads.has("#3", lead.score.toFixed(1), leadRow.score.toFixed(1), record(leadRow, 334))
  if (proof) checkRankings(render("dark", [], 2.5, { theme: "dark" }), base.report)
  const updates = render("updates", [click(1.6, "updates"), click(2.2, "update-previews")], 2.8, { size: "1080x740", theme: "dark" })
  updates.has("Software updates", "Running version  ·  PvPRank Studio " + read("package.json").version,
    "Include prereleases", "Check for updates", "All releases", "Check GitHub Releases for a newer version.")
  assert(!updates.element("install-update"))
  const evidence = render("matchup", [
    edge(1.5, before.element("row-murkrow_shadow"), true),
    click(2.4, "opponent-search"), { t: 2.6, type: "paste", text: "alolan raichu" }, click(3, "match-raichu_alolan")
  ], 3.6)
  evidence.has("162  /  837", `vs. #${rankOf(base.report, "raichu_alolan") + 1} Raichu (Alolan)`)
  assert.throws(() => checkRankings(before, { ...base.report, rows: base.report.rows.slice(1) }), /lacks/)
}

export function navigation() {
  const original = "examples/willpower.json"
  const base = cli(["analyze", original, "--matrix"])
  const before = render("navigation", [], 2.5)
  // Undo removes the type that makes the Gardevoir editor available.
  // Redo restores the row without reopening the editor.
  const redone = render("redo-types", [
    click(1.3, "edit-types"), click(1.7, "type-fighting"), click(2.1, "rules-done"),
    click(2.5, "edit-types"), click(2.9, "type-fighting"), click(3.3, "rules-done"),
    click(3.7, "edit-gardevoir"), click(4.1, "undo"), click(4.5, "redo")
  ], 5.2)
  assert(redone.element("edit-gardevoir") && redone.element("edit-types"))
  assert(!redone.element("rules-done"))

  assert(!before.element("hide-details"))
  const sidebar = before.element("sidebar-toggle")
  const hidden = render("hidden", [edge(1.5, sidebar)], 2.4)
  assert.equal(hidden.element("sidebar-toggle").expanded, false)
  const compact = render("compact", [
    edge(1.5, before.element("row-annihilape"), true),
    { t: 2.3, type: "resize", dw: -280, dh: -140, dur: 0.2 }
  ], 3.4, { theme: "dark", scale: 2 })
  compact.has("#2", "Low Kick", "Matchups")
  assert.equal(compact.element("sidebar-toggle").expanded, false)
  const first = before.element("row-muk_alolan")
  const [x, y, width, height] = first.rect
  assert(first.focusable && first.role === "option" && height >= 32)
  const scrolled = render("scroll", [
    { t: 1.5, type: "wheel", x: x + width / 2, y: y + height / 2, dy: -3 * height },
    edge(2.3, first)
  ], 3.1)
  scrolled.has("#4", "Murkrow", "Matchups")
  const keyboard = render("keyboard", [
    click(1.5, "row-annihilape"), press(2.3, "ArrowDown"), press(2.6, "Enter")
  ], 3.2)
  keyboard.has("#3", "Annihilape (Shadow)", "Matchups")
  assert(keyboard.element("row-annihilape_shadow").itemSelected)
  assert(!keyboard.element("row-annihilape").itemSelected)
  const last = render("keyboard-end", [click(1.5, "row-annihilape"), press(2.3, "End")], 3)
  assert(last.element("row-" + base.report.rows[47].id).focused)
  const restored = render("focus-restored", [
    click(1.5, "row-muk_alolan"), click(2.3, "hide-details"),
    click(3.1, "edit-types"), { t: 3.6, type: "key", name: "Escape" }
  ], 4.2, { size: "1080x740" })
  assert(restored.element("sidebar-toggle").expanded)
  assert(!restored.element("hide-details"))
  assert(restored.element("edit-types").focused)
}
