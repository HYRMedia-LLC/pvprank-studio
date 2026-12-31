import assert from "node:assert/strict"
import { awaitInspector, cli, click, press, read, render } from "./harness.mjs"

export function alternates() {
  const file = "examples/willpower.json"
  const [form, opponent] = ["annihilape", "drapion"]
  const draft = read(file)
  // The rating of the CLI, from a run with these fixed moves.
  const rated = (shields, moves = []) => {
    const { rows, matrix } = cli(["analyze", "-", "--matrix"], JSON.stringify({ ...draft, shields, moves })).report
    return matrix[rows.findIndex(row => row.id === form)][rows.findIndex(row => row.id === opponent)]
  }
  const open = (shields, from = form, to = opponent) => [
    click(1.5, "row-" + from), awaitInspector(1.9), click(2.4, "opponent-search"), { t: 2.6, type: "paste", text: to.replace("_", " ") },
    click(3, "match-" + to), click(3.4, "shields-" + shields), { t: 3.8, type: "move", key: "alternates-answer", wait_s: 30 }
  ]
  // Selects moves or baits, and waits for the results that have them.
  const select = (t, key) => [click(t, key), { t: t + 0.4, type: "move", key: "selected-" + key, wait_s: 30 }]
  const movesets = (view, side) => view.keys.filter(key => key.startsWith(`moveset-${side}-`))

  const one = render("alternates", open(1), 4.2)
  one.has("Your moves", "Their moves", "Their baits", "Always works", "1 shield each")
  assert.match(one.element("alternates-answer").text, /^You lose 1-1\b/)
  assert(one.inside("bait-1-1").includes(String(rated(1))))
  const two = render("alternates-two", open(2), 4.2)
  assert.match(two.element("alternates-answer").text, / 2-2\b/)
  assert(two.inside("bait-1-1").includes(String(rated(2))))

  // A press selects the moves of the row. A run with these fixed moves gives the same rating.
  const other = movesets(one, 0).find(key => !one.element(key).itemSelected)
  const [fast, ...charged] = other.slice("moveset-0-".length).split("-")
  const fixed = String(rated(1, [{ id: form, fast, charged }]))
  assert(one.inside(other).includes(fixed), other + " lacks " + fixed)
  const moved = render("alternates-moves", [...open(1), ...select(4.2, other)], 5)
  assert(moved.inside("bait-1-1").includes(fixed))
  assert(moved.element(other).itemSelected)
  // The draft did not change, so the run is still current.
  moved.has("Complete")
  const baited = render("alternates-baits", [...open(1), ...select(4.2, "bait-0-2")], 5)
  const [rating] = baited.inside("bait-0-2").slice(-1)
  assert.notEqual(rating, String(rated(1)))
  const selected = movesets(baited, 0).find(key => baited.element(key).itemSelected)
  assert(baited.inside(selected).includes(rating))

  // The moves of the opponent. After this press, the moves of the form do not change.
  const reply = movesets(one, 1).find(key => !one.element(key).itemSelected)
  const theirs = render("alternates-theirs", [...open(1), { t: 4.2, type: "wheel", key: "alternates", dy: -900 }, ...select(4.8, reply)], 5.8)
  assert(theirs.element(reply).itemSelected)
  assert(theirs.inside("bait-1-1").includes(one.inside(reply).find(text => /^\d+$/.test(text))))

  render("alternates-many", open(1, form, "mew"), 4.4, { size: "1080x740", theme: "dark" })
    .has("This matchup has too many combinations, so the moves of one side change at a time.")
  render("alternates-equal", open(1, "murkrow_shadow", "raichu_alolan"), 4.2).has("Baits do not change this result.", "162")
  const back = render("alternates-back", [...open(1), press(4.2, "Escape")], 5)
  assert(!back.element("alternates-answer") && back.element("evidence"))
}
