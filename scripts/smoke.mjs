import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"

const home = mkdtempSync(join(tmpdir(), "pvprank-studio-"))
const proof = process.env.STUDIO_PROOF
if (proof) mkdirSync(proof, { recursive: true })
const env = { ...process.env, PVPRANK_STUDIO_HOME: home, RUNE_DIRS_ROOT: home, PVPRANK_STUDIO_OFFLINE: "1" }
const run = (file, args, options = {}) => execFileSync(file, args, {
  env, encoding: "utf8", maxBuffer: 32 * 1024 * 1024, ...options
})
const read = path => JSON.parse(readFileSync(path, "utf8"))
const ext = process.platform === "win32" ? ".exe" : ""
const bin = name => resolve(process.env.CARGO_TARGET_DIR || "target", "release", name + ext)
const cli = (args, input) => JSON.parse(run(bin("pvprank-studio"), args, { input }))
// The replay stops its clock while it waits for a key. Then it runs the frames that it owes without a pause.
// Thus a fixed gap after a wait can give the app almost no time. Wait for a key that shows the result of the input.
const click = (t, key) => ({ t, type: "click", key, wait_s: 30 })
const awaitField = (t, count) => ({ t, type: "move", key: "field-" + count, wait_s: 90 })
// The duration of a balance search changes with the speed of the computer. This limit only stops a search that does not end.
const awaitSearch = (t, key) => ({ t, type: "move", key, wait_s: 600 })
// Rune Kit adds this key when the inspector opens. Then the inspector slides in for 0.3 s of replay time.
// Click an element in the inspector 0.4 s or more after this event.
const awaitInspector = t => ({ t, type: "move", key: "inspector-pane/pane-open", wait_s: 30 })
// A completed run returns Compare to page one, even if the field size did not change.
const rerun = t => [
  click(t, "next"), { t: t + 0.2, type: "move", key: "rankings-1-Overall-true", wait_s: 30 },
  click(t + 0.4, "run"), { t: t + 0.6, type: "move", key: "rankings-0-Overall-true", wait_s: 90 }
]
const press = (t, name) => ({ t, type: "key", name })
const type = (t, text) => ({ t, type: "type", text, every: 0.02 })

function render(name, events, at, { size = "1360x880", scale = 1, theme = "light", fresh = false, keep = false } = {}) {
  // Each run starts without the unsaved work of the run before it.
  if (!keep) rmSync(join(home, "unsaved.json"), { force: true })
  const path = join(home, name)
  const launch = []
  if (!fresh) {
    // A full Recent list puts Examples below the fold in a compact window.
    const scroll = size === "1080x740" && cli(["history"]).filter(r => !r.parent).length >= 5
    if (scroll) launch.push({ t: 0.2, type: "wheel", key: "formats-list", dy: -180 })
    launch.push(click(scroll ? 0.5 : 0.1, "start-willpower"), awaitField(scroll ? 0.8 : 0.5, 334))
  }
  writeFileSync(path + ".events", JSON.stringify([...launch, ...events]))
  run(bin("studio-desktop"), ["--size", size, "--theme", theme,
    "--scale", String(scale), ...(process.platform === "darwin" ? ["--chrome"] : []), "--realtime", "--script", path + ".events", "--at", String(at),
    "--tree", path + ".json", "--snap", path + ".png"])
  const tree = read(path + ".json")
  if (proof) {
    for (const ext of [".events", ".json", ".png"]) copyFileSync(path + ext, join(proof, name + ext))
  }
  const strings = new Set(tree.elements.map(e => e.text).filter(Boolean))
  assert.deepEqual(tree.warnings, [])
  const element = key => tree.elements.find(e => e.key === key)
  const toggle = element("sidebar-toggle")
  assert(!tree.elements.some(e => e.path.endsWith("/toolbar/center/title") && e.text),
    name + " repeats a heading in the window title bar")
  if (process.platform === "darwin") {
    assert(toggle.rect[0] >= 84, name + " puts the sidebar button under the macOS window controls")
  }
  return {
    element,
    textColor: text => tree.elements.find(e => e.text === text).color,
    has: (...values) => values.forEach(v => assert(strings.has(v), name + " lacks " + JSON.stringify(v))),
    shows: value => strings.has(value),
    row: id => tree.elements.filter(e => e.path.includes("/row-" + id + "/")).map(e => e.text).filter(Boolean),
    cell: (row, id) => tree.elements.filter(e => e.path.includes(`/cell-${row}-${id}/`)).map(e => e.text).filter(Boolean),
    boxFill: key => tree.elements.find(e => e.path.includes("/" + key + "/") && e.key === "control").fill,
    field: key => tree.elements.find(e => e.path.includes("/" + key + "/") && e.text)?.text
  }
}

// Click the displayed area, including the parts that used to ignore a press.
function edge(t, element, right = false) {
  const [x, y, w, h] = element.rect
  return { t, type: "click", x: x + (right ? w - 5 : 5), y: y + h / 2 }
}

function checkCreation() {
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

function checkQuickAdd() {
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
  const unknown = JSON.stringify({ ...JSON.parse(readFileSync(willpower)), bans: ["nosuch"] })
  assert.throws(() => cli(["quick-add", "-", "--top", "1"], unknown), /Unknown form 'nosuch'/)
  assert.equal(cli(["history"]).length, 0)
}

function checkAppearance() {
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

function checkTargets(before, base) {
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
  const restored = render("restored", [
    click(1.5, "row-muk_alolan"), click(2.3, "hide-details"),
    click(3.1, "edit-types"), { t: 3.6, type: "key", name: "Escape" }
  ], 4.2, { size: "1080x740" })
  assert(restored.element("sidebar-toggle").expanded)
  assert(!restored.element("hide-details"))
  assert(restored.element("edit-types").focused)
}

function checkComparison() {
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

const record = (row, forms) => `${row.wins} of ${forms - 1} wins at 1 shield  ·  ${row.hardLosses} hard losses`

// A ban shows in words. A form that left opens its details from the baseline.
function checkBan() {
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

function checkSearch(report) {
  render("search-order", [click(1.5, "search"), { t: 1.8, type: "paste", text: "shadow muk poison" }], 2.6)
    .has("Pokémon  ·  1", "Muk (Alolan) (Shadow)")
  const punch = report.rows.filter(row => row.moves.includes("ICE_PUNCH")).length
  render("search-attack", [click(1.5, "search"), { t: 1.8, type: "paste", text: "ice punch" }], 2.6)
    .has("Pokémon  ·  " + punch, "uses Ice Punch")
  const dark = report.rows.filter(row => row.types.includes("dark")).length
  render("type-filter", [click(1.5, "type-filter-trigger"), click(2, "option2")], 2.8)
    .has("Dark  ·  " + dark, "Pokémon  ·  " + dark)
}

// The conditions and the team rules are sentences. The number on a choice is the change in the forms.
function checkRules(report) {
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

function checkMatchups(base) {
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

function checkRow(view, row, rank) {
  const cells = view.row(row.id)
  assert.equal(cells[0], String(rank + 1))
  for (const v of [row.name, row.score.toFixed(1)]) assert(cells.includes(v), "Missing " + v + " for " + row.id)
}

function checkRankings(view, report) {
  view.has("Complete", report.rows.length.toLocaleString("en-US"),
    (report.rows.length * (report.rows.length - 1) / 2).toLocaleString("en-US"))
  for (const [rank, row] of report.rows.slice(0, 7).entries()) checkRow(view, row, rank)
}

try {
  run("cargo", ["build", "--locked", "--release", "-p", "studio-desktop", "-p", "studio-cli"], { stdio: "inherit" })
  const original = "examples/willpower.json"
  const revised = "examples/charm.json"
  const base = cli(["analyze", original, "--matrix"])
  const charm = cli(["analyze", revised, "--matrix"])
  if (proof) {
    for (const [name, result] of Object.entries({ base, charm })) {
      writeFileSync(join(proof, name + "-analysis.json"), JSON.stringify(result))
    }
  }
  const digest = createHash("sha256").update(readFileSync("data/gamemaster.json")).digest("hex")
  assert.equal(base.source.dataSha256, digest)
  assert(readFileSync("Cargo.toml", "utf8").includes(base.source.engine))
  assert.equal(base.report.rows.length, 334)
  assert.equal(charm.report.rows.length, 336)
  const rankOf = (report, id) => report.rows.findIndex(row => row.id === id)
  const [murkrow, shadow] = ["murkrow_shadow", "gardevoir_shadow"].map(id => rankOf(charm.report, id))
  assert.deepEqual([murkrow, shadow], [6, 19])
  assert.equal(rankOf(charm.report, "gardevoir"), 31)
  assert.equal(charm.report.matrix[shadow][murkrow], 778)
  assert.equal(charm.report.matrix[murkrow][shadow], 221)
  assert.deepEqual(cli(["analyze", original, "--matrix"]), base)
  assert.deepEqual(cli(["analyze", revised, "--matrix"]), charm)
  const settings = cli(["export-pvpoke", revised])
  // PvPoke always applies its stat product floor, so the import turns it on.
  assert.deepEqual(cli(["import-pvpoke", "-"], JSON.stringify(settings)), { ...read(revised), advanced: { statProductFloor: true } })
  const comparison = cli(["compare", original, revised])
  assert.equal(comparison.changes.find(c => c.id === "gardevoir_shadow").newRank, 20)

  checkCreation()
  checkQuickAdd()
  checkAppearance()
  const before = render("baseline", [], 2.5)
  checkRankings(before, base.report)
  // The details show the rank and the score of the selected list.
  const lead = base.report.rankings.leads[2]
  const leads = render("leads", [click(1.5, "role/segment1"), click(2, "row-" + lead.id)], 2.8)
  assert.equal(leads.row(lead.id)[0], "3")
  const leadRow = base.report.rows.find(row => row.id === lead.id)
  leads.has("#3", lead.score.toFixed(1), leadRow.score.toFixed(1), record(leadRow, 334))
  if (proof) checkRankings(render("dark", [], 2.5, { theme: "dark" }), base.report)
  checkTargets(before, base)
  const updates = render("updates", [click(1.6, "updates"), click(2.2, "update-previews")], 2.8, { size: "1080x740", theme: "dark" })
  updates.has("Software updates", "Running version  ·  PvPRank Studio " + read("package.json").version,
    "Include prereleases", "Check for updates", "All releases", "Check GitHub Releases for a newer version.")
  assert(!updates.element("install-update"))
  checkComparison()
  checkBan()
  checkSearch(base.report)
  checkRules(base.report)
  checkMatchups(base)
  const format = resolve("examples/pvprank.json")
  const nightfall = cli(["import-pvprank", format])
  assert.deepEqual(cli(["import-pvprank", "-"], readFileSync(format)), nightfall)
  const compact = { size: "1080x740" }
  const history = [click(1.5, "history")]
  const local = render("formats-local", history, 2.1, compact)
  const tabs = local.element("library-tabs").rect
  // Use the original pointer positions, even while the previous selection is settling.
  const [x, y, width, height] = tabs
  const chooseTab = (t, index) => ({ t, type: "click", x: x + (index + 0.5) * width / 4, y: y + height / 2 })
  const community = render("formats-community", [...history, chooseTab(2.1, 1)], 2.7, compact)
  assert(community.element("community-0"))
  const exports = render("formats-rapid", [
    ...history, chooseTab(2.1, 1), chooseTab(2.25, 2), chooseTab(2.4, 3)
  ], 3, { ...compact, theme: "dark" })
  exports.has("Rankings CSV")
  const choosePvprank = [click(1.5, "history"), click(1.9, "library-tabs/segment2"), click(2.3, "import-pvprank")]
  const openFormat = [...choosePvprank, { t: 2.7, type: "file-dialog", path: format }]
  const preview = render("format-preview", openFormat, 3.5, compact)
  for (const panel of [community, exports, preview]) {
    assert.deepEqual(panel.element("library-tabs").rect, tabs)
    assert.deepEqual(panel.element("library-dialog").rect, local.element("library-dialog").rect)
  }
  preview.has("Nightfall Cup", "Open local copy", "Willpower Cup", "Pokémon with a low stat product for the league cannot enter.",
    "Ghost picks: 1 to 3. Ghost.", "The team can cost 8 points.", "2.5 points: Machamp and its Shadow.", "Each other Pokémon costs 1 point.")
  const copyView = render("local-copy", [
    click(0.4, "import-rules"), click(0.9, "import-file"), { t: 1.3, type: "file-dialog", path: format },
    click(2.2, "open-pvprank"), awaitField(2.8, 160)
  ], 4, { fresh: true })
  copyView.has("Nightfall Cup", "160", "12,720", "Complete", "Unsaved changes")
  const pasted = render("paste-rules", [
    click(0.4, "import-rules"), { t: 0.9, type: "paste", text: JSON.stringify(cli(["export-pvpoke", "examples/charm.json"])) },
    click(1.3, "import-pasted"), { t: 1.7, type: "move", key: "run", wait_s: 30 }
  ], 2.2, { fresh: true })
  pasted.has("Willpower Cup with Charm")
  // The next start opens the pasted cup. Another format keeps it one Undo away.
  render("restored", [], 1, { fresh: true, keep: true })
    .has("Willpower Cup with Charm", "Studio restored your unsaved changes.", "Unsaved changes")
  render("left-unsaved", [click(0.5, "start-willpower"), { t: 0.9, type: "move", key: "notice-undo", wait_s: 30 }], 1.4, { fresh: true, keep: true })
    .has("Willpower Cup with Charm has unsaved changes. Undo opens it again.")
  render("undo-notice", [click(0.5, "notice-undo")], 1.2, { fresh: true, keep: true })
    .has("Willpower Cup with Charm")
  const scores = join(home, "scores.json")
  writeFileSync(scores, '[{"rank":1}]')
  const failedImport = render("scores", [...choosePvprank, { t: 2.7, type: "file-dialog", path: scores }], 3.5)
  failedImport.has("Willpower Cup")
  assert(!failedImport.element("open-pvprank"))
  assert(failedImport.element("import-pvprank"))
  assert.equal(cli(["history"]).length, 0)
  const evidence = render("matchup", [
    edge(1.5, before.element("row-murkrow_shadow"), true),
    click(2.4, "opponent-search"), { t: 2.6, type: "paste", text: "alolan raichu" }, click(3, "match-raichu_alolan")
  ], 3.6)
  evidence.has("162  /  837", `vs. #${rankOf(base.report, "raichu_alolan") + 1} Raichu (Alolan)`)
  assert.throws(() => checkRankings(before, { ...base.report, rows: base.report.rows.slice(1) }), /lacks/)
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
  const advanced = "examples/roster.json"
  const id = cli(["save", advanced, "--parent", first.id])
  const archive = run(bin("pvprank-studio"), ["export-project", id])
  const projectPath = join(home, "studio.project.json")
  writeFileSync(projectPath, archive)
  assert.equal(JSON.parse(archive).project.revisions.length, 3)
  const clean = { ...env, PVPRANK_STUDIO_HOME: join(home, "clean") }
  const imported = JSON.parse(run(bin("pvprank-studio"), ["import-project", "-"], { env: clean, input: archive }))
  assert.deepEqual(imported.draft, read(advanced))
  assert.deepEqual(JSON.parse(run(bin("pvprank-studio"), ["history", imported.id], { env: clean })), read(advanced))
  assert.throws(() => cli(["import-project", "-"], archive.replace("Willpower Six", "Changed cup")), /checksum|digest/i)
  assert.equal(cli(["history"]).length, 3)
  assert.match(run(bin("pvprank-studio"), ["export", "search", advanced]), /team rules/)
  render("search", [
    click(1.6, "history"), click(2, "library-tabs/segment3"), click(2.4, "show-search"), click(2.9, "copy-search")
  ], 3.4).has("Copied the search. Paste it in the search field of Pokémon GO.")
  assert.match(run(bin("pvprank-studio"), ["export", "rulesheet", advanced]), /Level limit 40/)
  assert.equal(cli(["community", "mountain"]).name, "Mountain Cup")
  const eligibility = render("explanation", [
    click(1.6, "rule-tools"), click(2, "form-id"), type(2.2, "Shadow Gardevoir"), click(2.8, "explain")
  ], 3.6)
  eligibility.has("Gardevoir (Shadow) (gardevoir_shadow)  ·  Excluded", "The ban on Gardevoir covers this form.")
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
  const copy = join(home, "roundtrip.json")
  const document = render("project", [
    click(1.6, "history"), click(2, "import"), click(2.3, "import-file"), { t: 2.7, type: "file-dialog", path: projectPath },
    click(3.5, "history"), click(4, "library-tabs/segment3"), click(4.4, "export-project"),
    { t: 5.2, type: "file-dialog", path: copy }
  ], 6.4)
  document.has("Saved Studio project.")
  const exported = read(copy).project
  assert.notEqual(exported.active, id)
  assert.deepEqual(exported.revisions.find(r => r.id === exported.active).draft, read(advanced))
  assert.equal(exported.revisions.length, 3)
  assert.equal(exported.revisions[2].parent, exported.revisions[0].id)
  // An imported project is a separate copy, even when all the names match.
  document.has("Recent  2")
  assert.equal(document.element(projectKey).label, "Willpower Six")
  assert.equal(document.element("recent-" + exported.revisions[0].id).label, "Willpower Six")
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
  const previewRules = cli(["prepare-pvprank", original])
  assert.deepEqual(Object.keys(previewRules.format).sort(), ["name", "rules"])
  assert.deepEqual(cli(["prepare-pvprank", "-"], JSON.stringify(nightfall)).draft, nightfall)
  const publish = render("publish", [click(1.6, "tabs/segment6")], 2.6, { size: "1080x740" })
  publish.has("Publish to PvPRank", "Sign in with Discord", "Apply team rules", "Use each species one time.", "Mega or Primal: at most 1.")
  assert(!publish.element("pvprank-publish"))
  const blocked = render("publish-blocked", [
    click(0.6, projectKey), { t: 1, type: "move", key: "tabs/segment6", wait_s: 90 }, click(1.4, "tabs/segment6"),
    { t: 1.8, type: "move", key: "blocked-rulesheet", wait_s: 90 }
  ], 2.3, { fresh: true })
  blocked.has("PvPRank cannot hold this cup", "PvPRank cannot hold rules for the selected three. Psychic: at least 1.")
  assert(!blocked.element("connect-discord"))
  const prepared = render("prepare", [
    click(1.6, "tabs/segment6"), click(2.2, "adopt"), click(3.6, "save-for-publish")
  ], 4.6, { theme: "dark" })
  prepared.has("Complete", "Sign in with Discord")
  assert(!prepared.element("adopt"))
  assert(!prepared.element("pvprank-stage"))
  assert(prepared.element("local-revision").focused)
  assert.deepEqual(cli(["history"])[0].draft, previewRules.draft)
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
  const open = { ...base.draft, name: "Untitled cup", types: [], bans: [] }
  const unrestricted = cli(["analyze", "-"], JSON.stringify(open)).report
  assert.equal(unrestricted.rows.length, 1510)
  const full = render("open", [
    click(1.6, "history"), click(2, "new"), click(2.4, "league-1500"), click(2.8, "create-format"), awaitField(3, 1510),
    click(5.1, "search"), { t: 5.5, type: "type", text: "murkrow", every: 0.15 },
    click(7.3, "row-murkrow_shadow"), click(7.8, "opponent-search"), { t: 8, type: "paste", text: "bastiodon shadow" }, click(8.4, "match-bastiodon_shadow"), click(9, "search/action")
  ], 9.7)
  checkRankings(full, unrestricted)
  full.has("75  /  924")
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
  // Delete the imported copy from the sidebar entry. The original project must remain.
  const copyIds = exported.revisions.map(r => r.id)
  const kept = cli(["history"]).filter(r => !copyIds.includes(r.id))
  const six = cli(["analyze", advanced]).report.rows.length
  const confirm = [
    click(0.6, "recent-" + copyIds[0]), awaitField(1, six), click(1.6, "delete-format"),
    { t: 1.8, type: "move", key: "confirm-delete", wait_s: 30 }
  ]
  const asked = render("delete-confirm", confirm, 2.4, { fresh: true })
  asked.has("Delete Willpower Six?", "Studio removes all 3 revisions and branches from this device. You cannot undo this.")
  const lost = "Your unsaved rule changes are also lost. An export contains only saved revisions."
  assert(!read(join(home, "delete-confirm.json")).elements.some(e => e.text === lost))
  render("delete-unsaved", [
    click(0.6, "recent-" + copyIds[0]), awaitField(1, six), click(1.4, "shadows"), click(1.8, "delete-format"),
    { t: 2, type: "move", key: "confirm-delete", wait_s: 30 }
  ], 2.6, { fresh: true }).has("Delete Willpower Six?", lost)
  // Dismissing the right-click menu does nothing. On macOS and Windows the menu asks first.
  // Linux has no native pop-up menu, so a right-click opens the confirmation. Cancel it there.
  const rightClick = { ...click(0.6, "recent-" + copyIds[0]), button: "secondary" }
  const dismissed = process.platform === "linux"
    ? render("delete-menu-cancel", [
      rightClick, { t: 0.8, type: "move", key: "cancel-delete", wait_s: 30 }, click(1, "cancel-delete")
    ], 1.8, { fresh: true })
    : render("delete-menu-cancel", [rightClick, { t: 0.8, type: "menu-cancel" }], 1.6, { fresh: true })
  assert(!dismissed.element("confirm-delete") && !dismissed.element("run"))
  if (process.platform === "linux") {
    assert(dismissed.element("recent-" + copyIds[0]))
    assert(cli(["history"]).some(r => r.id === copyIds[0]))
  }
  // Right-click the sidebar entry. Studio deletes the format without opening it.
  const deleted = render("deleted", [
    rightClick, ...(process.platform === "linux" ? [] : [{ t: 0.8, type: "menu-pick", id: "delete" }]),
    { t: 1, type: "move", key: "confirm-delete", wait_s: 30 }, click(1.4, "confirm-delete")
  ], 2.2, { fresh: true })
  deleted.has("Choose a league")
  assert(!deleted.element("recent-" + copyIds[0]))
  assert(deleted.element(projectKey))
  assert.deepEqual(cli(["history"]), kept)
  assert.throws(() => cli(["delete", copyIds[0]]))
  console.log("Desktop rankings, revisions, balance, forecast, rule trials, CLI replay, open cup, format deletion and PvPoke exchange passed.")
  rmSync(home, { recursive: true })
} catch (error) {
  console.error("Inspect the test profile and Rune captures in", home)
  throw error
}
