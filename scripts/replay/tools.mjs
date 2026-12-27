import assert from "node:assert/strict"
import { join } from "node:path"
import {
  bin, cli, click, home, proof, read, render, run, type
} from "./harness.mjs"

export function tools() {
  const advanced = "examples/roster.json"
  assert.match(run(bin("pvprank-studio"), ["export", "search", advanced]), /team rules/)
  render("search", [
    click(1.6, "history"), click(2, "library-tabs/segment3"), click(2.4, "show-search"), click(2.9, "copy-search")
  ], 3.4).has("Copied the search. Paste it in the search field of Pokémon GO.")
  assert.match(run(bin("pvprank-studio"), ["export", "rulesheet", advanced]), /Level limit 40/)
  assert.equal(cli(["community", "gymbreakers"]).name, "Gymbreakers Invitational Season 7")
  const eligibility = render("explanation", [
    click(1.6, "rule-tools"), click(2, "form-id"), type(2.2, "Shadow Gardevoir"), click(2.8, "explain")
  ], 3.6)
  eligibility.has("Gardevoir (Shadow) (gardevoir_shadow)  ·  Excluded", "The ban on Gardevoir covers this form.")
  // Each reason is the reason of the CLI: a wrong type, a form above the CP limit, and a permitted form.
  for (const [scene, id, part] of [
    ["explanation-type", "tinkaton", "none of the allowed types"],
    ["explanation-cp", "mewtwo", "unavailable at 1500 CP"],
    ["explanation-eligible", "annihilape", "The cup permits"]
  ]) {
    const { name, eligible, reasons } = cli(["explain", "examples/willpower.json", id])
    assert(reasons[0].includes(part), reasons[0])
    render(scene, [click(1.6, "rule-tools"), click(2, "form-id"), type(2.2, id), click(2.8, "explain")], 3.6)
      .has(`${name} (${id})  ·  ${eligible ? "Eligible" : "Excluded"}`, ...reasons)
  }
  const roster = [
    click(1.6, "rule-tools"), click(2, "tools-tabs/segment2"), click(2.3, "example-rules"),
    click(2.6, "apply-rules"), click(3.2, "tools-tabs/segment1"), click(3.5, "example-roster"), click(3.8, "check-roster")
  ]
  render("roster", roster, 4.5).has("Illegal roster  ·  Points 8",
    "The roster costs 8 points. The budget is 6.",
    'The roster must include at most 1 Pokémon in the group "Shadow". Found 3 (Annihilape (Shadow), Sableye (Shadow), Murkrow (Shadow)).',
    "The selected team must include at least 1 Psychic-type Pokémon. No matches among Muk (Alolan), Annihilape, Annihilape (Shadow).")
  // Return breaks the line in a text area. Only Cmd+Return (Ctrl+Return off macOS) adds no line.
  const mac = process.platform === "darwin"
  const enter = (t, mods) => ({ t, type: "key", name: "Enter", ...mods })
  const lines = render("text-area-keys", [
    click(1.6, "rule-tools"), click(2, "tools-tabs/segment2"), click(2.4, "advanced-json"),
    { t: 2.6, type: "key", name: "a", cmd: true }, type(2.8, "{}"), enter(3), type(3.1, "A"),
    enter(3.3, { cmd: true }), type(3.4, "B"), enter(3.6, { cmd: true, shift: true }), type(3.7, "C"),
    ...(mac ? [enter(3.9, { ctrl: true }), type(4, "D")] : [])
  ], 4.6)
  assert(read(join(home, "text-area-keys.json")).elements.some(e => e.label === "Advanced rules (JSON)"))
  assert.equal(lines.field("advanced-json"), mac ? "{}\nAB\nC\nD" : "{}\nAB\nC")
  if (proof) render("legal", [
    ...roster, click(4.4, "roster-ids"), { t: 4.65, type: "key", name: "a", cmd: true },
    type(4.9, "Alolan Muk, Annihilape, Shadow Annihilape, Murkrow, Metang, Medicham"),
    click(6.6, "selected-ids"), { t: 6.85, type: "key", name: "a", cmd: true },
    type(7.1, "Alolan Muk, Annihilape, Metang"), click(8, "check-roster")
  ], 8.8).has("Legal roster  ·  Points 4")
}
