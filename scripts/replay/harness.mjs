// The tools that each scene group uses. One process runs one group with its own home folder.
import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"

export const home = process.env.STUDIO_REPLAY_HOME ?? ""
export const proof = process.env.STUDIO_PROOF
if (proof) mkdirSync(proof, { recursive: true })
export const env = { ...process.env, PVPRANK_STUDIO_HOME: home, RUNE_DIRS_ROOT: home, PVPRANK_STUDIO_OFFLINE: "1" }
export const run = (file, args, options = {}) => execFileSync(file, args, {
  env, encoding: "utf8", maxBuffer: 32 * 1024 * 1024, ...options
})
export const read = path => JSON.parse(readFileSync(path, "utf8"))
export const ext = process.platform === "win32" ? ".exe" : ""
export const bin = name => resolve(process.env.CARGO_TARGET_DIR || "target", "release", name + ext)
export const cli = (args, input) => JSON.parse(run(bin("pvprank-studio"), args, { input }))
// The replay stops its clock while it waits for a key. Then it runs the frames that it owes without a pause.
// Thus a fixed gap after a wait can give the app almost no time. Wait for a key that shows the result of the input.
export const click = (t, key) => ({ t, type: "click", key, wait_s: 30 })
export const awaitField = (t, count) => ({ t, type: "move", key: "field-" + count, wait_s: 90 })
// The duration of a balance search changes with the speed of the computer. This limit only stops a search that does not end.
export const awaitSearch = (t, key) => ({ t, type: "move", key, wait_s: 600 })
// Rune Kit adds this key when the inspector opens. Then the inspector slides in for 0.3 s of replay time.
// Click an element in the inspector 0.4 s or more after this event.
export const awaitInspector = t => ({ t, type: "move", key: "inspector-pane/pane-open", wait_s: 30 })
// A completed run returns Compare to page one, even if the field size did not change.
export const rerun = t => [
  click(t, "next"), { t: t + 0.2, type: "move", key: "rankings-1-Overall-true", wait_s: 30 },
  click(t + 0.4, "run"), { t: t + 0.6, type: "move", key: "rankings-0-Overall-true", wait_s: 90 }
]
export const press = (t, name) => ({ t, type: "key", name })
export const type = (t, text) => ({ t, type: "type", text, every: 0.02 })

/** The names of the scenes that ran. A name is the file name in STUDIO_PROOF, so it is unique in all groups. */
export const captures = []

export function render(name, events, at, { size = "1360x880", scale = 1, theme = "light", fresh = false, keep = false } = {}) {
  assert(!captures.includes(name), "Two scenes have the name " + name)
  captures.push(name)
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
  // The app keeps the unsaved work 0.3 s after an edit, but the replay can end sooner. A quit keeps it at once.
  writeFileSync(path + ".events", JSON.stringify([...launch, ...events, { t: at, quit_request: true }]))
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
    keys: tree.elements.map(e => e.key).filter(Boolean),
    inside: key => tree.elements.filter(e => e.path.includes("/" + key + "/")).map(e => e.text).filter(Boolean),
    boxFill: key => tree.elements.find(e => e.path.includes("/" + key + "/") && e.key === "control").fill,
    field: key => tree.elements.find(e => e.path.includes("/" + key + "/") && e.text)?.text
  }
}

// Click the displayed area, including the parts that used to ignore a press.
export function edge(t, element, right = false) {
  const [x, y, w, h] = element.rect
  return { t, type: "click", x: x + (right ? w - 5 : 5), y: y + h / 2 }
}

export const rankOf = (report, id) => report.rows.findIndex(row => row.id === id)
export const record = (row, forms) => `${row.wins} of ${forms - 1} wins at 1 shield  ·  ${row.hardLosses} hard losses`

export function checkRow(view, row, rank) {
  const cells = view.row(row.id)
  assert.equal(cells[0], String(rank + 1))
  for (const v of [row.name, row.score.toFixed(1)]) assert(cells.includes(v), "Missing " + v + " for " + row.id)
}

export function checkRankings(view, report) {
  view.has("Complete", report.rows.length.toLocaleString("en-US"),
    (report.rows.length * (report.rows.length - 1) / 2).toLocaleString("en-US"))
  for (const [rank, row] of report.rows.slice(0, 7).entries()) checkRow(view, row, rank)
}
