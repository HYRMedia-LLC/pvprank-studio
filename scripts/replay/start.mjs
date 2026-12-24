import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import {
  awaitField, cli, click, read, render, type
} from "./harness.mjs"

export function creation() {
  const fresh = { size: "1080x740", fresh: true }
  const launch = render("launch", [], 1, fresh)
  launch.has("Choose a league", "Little League", "Great League", "Ultra League", "Master League")
  assert(!launch.element("run") && !launch.element("field-334") && !launch.element("editor"))
  const updates = render("launch-updates", [click(0.6, "updates")], 1.3, fresh)
  updates.has("Software updates", "Include prereleases", "Check for updates")
  assert(!updates.element("restart-studio") && !updates.element("install-update"))
  const setup = [
    click(0.3, "league-1500"), click(0.6, "setup-name"), type(0.8, "Harbor Cup"),
    click(1.2, "choose-electric"), click(1.4, "choose-grass"), click(1.6, "choose-water")
  ]
  render("setup", [...setup, click(2, "back-league"), click(2.4, "league-1500")], 3, fresh)
    .has("Harbor Cup", "501 eligible forms")
  const created = render("created", [
    ...setup, click(2.1, "create-format"), awaitField(2.5, 501),
    click(3, "new-format"), click(3.4, "resume")
  ], 4, fresh)
  created.has("Harbor Cup", "Complete", "501", "Cup rules")
  assert(created.element("species-search") && !created.element("choose-water"))
  const gymbreakers = cli(["analyze", "-"], JSON.stringify(cli(["community", "gymbreakers"]))).report.rows.length
  const community = render("community", [click(0.5, "bundled-gymbreakers"), awaitField(1, gymbreakers)], 2.5, fresh)
  community.has("Complete", "Cup rules", "Local draft")
  assert(!community.element("create-format"))
  const duplicate = render("duplicate", [click(1.5, "duplicate"), awaitField(2, 334)], 3)
  duplicate.has("Willpower Cup copy", "Local draft", "334", "Complete")
  assert(!duplicate.element("create-format"))
  const choose = [click(1.5, "species-search"), type(1.7, "murk")]
  const suggestions = render("autocomplete", choose, 2.3)
  assert(suggestions.element("species-add-murkrow") && suggestions.element("species-add-murkrow_shadow"))
  render("same-name", [click(1.5, "species-search"), type(1.7, "swalot")], 2.3)
    .has("Swalot (swalot)", "Swalot (swalotm)")
  const keyboard = [...choose, { t: 2.1, type: "key", name: "ArrowDown" }, { t: 2.4, type: "key", name: "Enter" }]
  const banned = render("banned", keyboard, 2.9)
  assert(banned.element("species-remove-murkrow_shadow") && !banned.element("species-remove-murkrow"))
  const exception = render("exception", [
    ...keyboard, click(2.8, "species-remove-murkrow_shadow"), click(3.1, "species-kind/segment1"),
    click(3.4, "species-search"), type(3.6, "gardevoir"), click(4.2, "species-add-gardevoir_shadow")
  ], 4.8)
  assert(exception.element("species-remove-gardevoir_shadow"))
  assert.equal(cli(["history"]).length, 0)
}

export function quickAdd() {
  const paste = [click(1.5, "species-search"), { t: 1.8, type: "paste", text: "1. Lugia\r\nGiratina\nGarchmop\nShadow Mewtwo\nGardevoir\nWargreymon" }]
  const review = render("paste-list", paste, 2.6)
  review.has("Bans  3", "Lugia, Mewtwo (Shadow)", "1 already banned", "Which form?", "Did you mean?", "No match", "Ban 2 Pokémon")
  const added = render("paste-added", [
    ...paste, click(2.4, "listed-1-giratina_origin"), click(2.7, "listed-2-garchomp"), click(3, "listed-add")
  ], 3.7)
  added.has("Bans  7")
  for (const id of ["lugia", "giratina_origin", "garchomp", "mewtwo_shadow"]) {
    assert(added.element("species-remove-" + id), "The list did not ban " + id)
  }
  assert.equal(added.field("species-search").trim(), "Wargreymon,")
  const search = text => [click(1.5, "species-search"), type(1.7, text)]
  assert(render("word-order", search("shadow lugia"), 2.5).element("species-add-lugia_shadow"))
  const forms = render("all-forms", [...search("ninetales"), click(2.4, "species-all-forms")], 3)
  assert(forms.element("species-remove-ninetales") && forms.element("species-remove-ninetales_alolan"))
  assert(!forms.element("species-remove-vulpix"))

  const open = [click(1.5, "quick-add")]
  const filters = render("quick-add", [...open, click(2, "group-legendary"), click(2.4, "group-mythical")], 3)
  filters.has("Bans  109", "Legendaries", "77", "Great League ranking", "Official Overall list. Bans do not change it.")
  // The tree has no checked state. A full or a mixed check fills the box.
  const box = name => filters.boxFill("group-" + name)
  for (const name of ["legendary-mega", "mythical", "gen1"]) assert.equal(box(name), box("legendary"), name)
  for (const name of ["ultra-beast", "starter"]) assert.notEqual(box(name), box("legendary"), name)
  render("quick-undo", [...open, click(2, "group-legendary"), click(2.4, "undo")], 3).has("Bans  3")
  // The Gardevoir ban of the example is also a Gen 3 ban. It stays.
  const removed = render("quick-remove", [...open, click(2, "group-gen3"), click(2.4, "group-gen3"), click(2.8, "rules-done")], 3.4)
  removed.has("Bans  3")
  assert(removed.element("species-remove-gardevoir"))

  // The button bans the first ranks of the official league list. The CLI gives the same rules.
  const willpower = "examples/willpower.json"
  const top = cli(["quick-add", willpower, "--top", "25"])
  const official = read("data/official/leagues.json").find(l => l.name === "Great League").top.slice(0, 25)
  assert(top.bans.slice(3).every(id => official.includes(id)))
  // The list does not change after the bans.
  assert.deepEqual(cli(["quick-add", "-", "--top", "25"], JSON.stringify(top)), top)
  const left = cli(["analyze", "-"], JSON.stringify(top)).report.rows
  const ranked = render("quick-top", [
    ...open, click(2, "top-25"), click(2.4, "rules-done"), click(2.8, "run"), awaitField(3.2, left.length)
  ], 4.4)
  ranked.has("Complete", "Bans  " + top.bans.length)
  for (const [i, row] of left.slice(0, 5).entries()) assert.equal(ranked.row(row.id)[0], String(i + 1))
  const groups = cli(["quick-add", willpower, "--group", "legendary,mythical", "--names", "Shadow Machamp"])
  assert.equal(groups.bans.length, 110)
  assert.equal(groups.bans.at(-1), "machamp_shadow")
  assert.throws(() => cli(["quick-add", willpower, "--names", "Lugia, Giratina"]), /Giratina \(Altered\), Giratina \(Origin\)/)
  const unknown = JSON.stringify({ ...JSON.parse(readFileSync(willpower, "utf8")), bans: ["nosuch"] })
  assert.throws(() => cli(["quick-add", "-", "--top", "1"], unknown), /Unknown form 'nosuch'/)
  assert.equal(cli(["history"]).length, 0)
}

export function appearance() {
  const fresh = { fresh: true, size: "1080x740" }
  const choose = option => [click(0.4, "appearance-trigger"), click(0.8, option)]
  const cat = render("catppuccin", choose("option3"), 1.4, fresh)
  cat.has("Catppuccin")
  const restored = render("theme-restored", [], 1, fresh)
  restored.has("Catppuccin")
  assert.equal(restored.element("window").fill, cat.element("window").fill)
  assert.equal(restored.textColor("Choose a league"), cat.textColor("Choose a league"))
  const dark = render("fixed-dark", choose("option2"), 1.4, fresh)
  dark.has("Dark")
  const fixedLight = render("fixed-light", choose("option1"), 1.4, { ...fresh, theme: "dark" })
  fixedLight.has("Light")
  assert.notEqual(fixedLight.textColor("Choose a league"), dark.textColor("Choose a league"))
  const light = render("system", choose("option0"), 1.4, fresh)
  light.has("System")
  assert.notEqual(light.element("window").fill, cat.element("window").fill)
  assert.notEqual(light.textColor("Choose a league"), cat.textColor("Choose a league"))
  assert.equal(light.textColor("Choose a league"), fixedLight.textColor("Choose a league"))
}
