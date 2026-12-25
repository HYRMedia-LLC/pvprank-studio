import assert from "node:assert/strict"
import { readFileSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import {
  awaitField, cli, click, home, read, render
} from "./harness.mjs"

export function imports() {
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
  // PvPRank keeps two limit names for its own rules. Studio refuses the file and gives the message of the CLI.
  const kept = join(home, "kept-name.json")
  const file = read(format)
  file.rules.teamRules.limits[0].name = "mega"
  writeFileSync(kept, JSON.stringify(file))
  const why = 'PvPRank keeps the limit name "mega" for its own rules. Give the limit another name.'
  assert.throws(() => cli(["import-pvprank", kept]), { stderr: why + "\n" })
  const refused = render("import-kept-name", [...choosePvprank, { t: 2.7, type: "file-dialog", path: kept }], 3.5, compact)
  refused.has("Import failed. " + why)
  assert(!refused.element("open-pvprank"))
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
}
