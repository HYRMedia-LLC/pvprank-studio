import assert from "node:assert/strict"
import { awaitField, awaitInspector, cli, click, press, read, render } from "./harness.mjs"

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
  // Scrolls to a row or a cell of `view`, selects it, and waits for the results that have it.
  const select = (t, view, key) => [
    { t, type: "wheel", key: "alternates", dy: Math.min(0, 400 - view.element(key).rect[1]) },
    click(t + 0.6, key), { t: t + 1, type: "move", key: "selected-" + key, wait_s: 30 }
  ]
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
  const moved = render("alternates-moves", [...open(1), ...select(4.2, one, other)], 5.6)
  assert(moved.inside("bait-1-1").includes(fixed))
  assert(moved.element(other).itemSelected)
  // The draft did not change, so the run is still current.
  moved.has("Complete")
  const baited = render("alternates-baits", [...open(1), ...select(4.2, one, "bait-0-2")], 5.6)
  const [rating] = baited.inside("bait-0-2").slice(-1)
  assert.notEqual(rating, String(rated(1)))
  const selected = movesets(baited, 0).find(key => baited.element(key).itemSelected)
  assert(baited.inside(selected).includes(rating))

  // The moves of the opponent. After this press, the moves of the form do not change.
  const reply = movesets(one, 1).find(key => !one.element(key).itemSelected)
  const theirs = render("alternates-theirs", [...open(1), ...select(4.2, one, reply)], 5.6)
  assert(theirs.element(reply).itemSelected)
  assert(theirs.inside("bait-1-1").includes(one.inside(reply).find(text => /^\d+$/.test(text))))

  // Only the order of the charged moves makes Florges lose without shields in the open league.
  const florges = shields => [
    click(1.6, "history"), click(2, "new"), click(2.4, "league-1500"), click(2.8, "create-format"), awaitField(3, 1510),
    click(3.4, "search"), { t: 3.6, type: "paste", text: "florges" }, click(4.2, "row-florges"), awaitInspector(4.6),
    click(5.1, "opponent-search"), { t: 5.3, type: "paste", text: "corsola galarian" }, click(5.7, "match-corsola_galarian"),
    click(6.1, "shields-" + shields), { t: 6.5, type: "move", key: "alternates-answer", wait_s: 30 }
  ]
  const [water, blast] = ["CHILLING_WATER", "MOONBLAST"]
  const [choice, best] = ["play-0-choice", `play-0-${blast}-${blast}`]
  const ways = render("alternates-ways", florges(0), 6.9)
  assert.equal(ways.element("alternates-answer").text, "You lose 0-0, but you win with Moonblast first.")
  ways.has("How you play", "How they play")
  assert.deepEqual(ways.keys.filter(key => key.startsWith("play-0-")), [choice, best, `play-0-${water}-${water}`])
  assert(ways.element(choice).itemSelected)
  // A press selects the way. The baits and the moves then have its rating.
  const won = ways.inside(best).at(-1)
  assert(Number(won) > 500)
  const way = render("alternates-way", [...florges(0), ...select(6.9, ways, best)], 8.3)
  assert(way.element(best).itemSelected && !way.element(choice).itemSelected)
  assert.match(way.element("alternates-answer").text, /^You win 0-0\b/)
  const own = movesets(way, 0).find(key => way.element(key).itemSelected)
  assert(way.inside(own).includes(won))
  render("alternates-ways-shields", florges(1), 6.9, { size: "1080x740", theme: "dark" })
    .has("Chilling Water, then Moonblast", "Moonblast when the shields are gone")

  render("alternates-many", open(1, form, "mew"), 4.4, { size: "1080x740", theme: "dark" })
    .has("This matchup has too many combinations, so the moves of one side change at a time.")
  render("alternates-equal", open(1, "murkrow_shadow", "raichu_alolan"), 4.2).has("Baits do not change this result.", "162")
  const back = render("alternates-back", [...open(1), press(4.2, "Escape")], 5)
  assert(!back.element("alternates-answer") && back.element("evidence"))
}
