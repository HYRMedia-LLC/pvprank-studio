import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  awaitField, checkRankings, cli, click, home, render, type
} from "./harness.mjs"

export function openCup() {
  const { draft } = cli(["analyze", "examples/willpower.json"])
  const open = { ...draft, name: "Untitled cup", types: [], bans: [] }
  const unrestricted = cli(["analyze", "-"], JSON.stringify(open)).report
  assert.equal(unrestricted.rows.length, 1510)
  const full = render("open", [
    click(1.6, "history"), click(2, "new"), click(2.4, "league-1500"), click(2.8, "create-format"), awaitField(3, 1510),
    click(5.1, "search"), { t: 5.5, type: "type", text: "murkrow", every: 0.15 },
    click(7.3, "row-murkrow_shadow"), click(7.8, "opponent-search"), { t: 8, type: "paste", text: "bastiodon shadow" }, click(8.4, "match-bastiodon_shadow"), click(9, "search/action")
  ], 9.7)
  checkRankings(full, unrestricted)
  full.has("75  /  924")
}

export function leagueBan() {
  const { draft } = cli(["analyze", "examples/willpower.json"])
  const open = { ...draft, name: "Untitled cup", types: [], bans: [] }
  // A league has hand-set ranking data, and a custom cup has none. After one ban, each change of a rank comes from the
  // ban: both runs use the custom method. The CLI gives the same changes.
  const league = join(home, "league.json"), oneBan = join(home, "one-ban.json")
  writeFileSync(league, JSON.stringify(open))
  writeFileSync(oneBan, JSON.stringify({ ...open, bans: ["azumarill"] }))
  const forms = cli(["analyze", oneBan]).report.rows
  const change = new Map(cli(["compare", league, oneBan]).changes.map(c => [c.id, c]))
  const leagueBan = render("league-ban", [
    click(1.6, "history"), click(2, "new"), click(2.4, "league-1500"), click(2.8, "create-format"), awaitField(3, 1510),
    click(3.6, "species-search"), type(3.8, "azumarill"), click(4.6, "species-add-azumarill"), click(5, "run"), awaitField(5.3, forms.length)
  ], 6.2)
  leagueBan.has("Complete", "PvPRank ranking for a custom format", "Change")
  for (const { id } of forms.slice(0, 10)) {
    const c = change.get(id)
    const moved = c ? c.oldRank - c.newRank : 0
    assert.equal(leagueBan.row(id).at(-1), moved ? `${moved > 0 ? "↑" : "↓"} ${Math.abs(moved)}` : "·", id)
  }
}
