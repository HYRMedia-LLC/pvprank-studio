import assert from "node:assert/strict"
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import {
  awaitField, bin, cli, click, env, home, read, render, run, type
} from "./harness.mjs"

export function project() {
  const original = "examples/willpower.json"
  const revised = "examples/charm.json"
  // Make the project that the revisions group makes in the app: one cup with two revisions.
  const first = { id: cli(["save", original]) }
  cli(["save", revised, "--parent", first.id])
  const projectKey = "recent-" + first.id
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
  // A third project must also remain.
  cli(["save", original])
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
  // Another project gets the ID of a project that the CLI deletes while Studio is closed. The unsaved edits stay apart from it.
  const gone = cli(["save", original])
  render("edit-before-delete", [
    click(0.6, "recent-" + gone), awaitField(1, 334), click(1.4, "shadows"), { t: 1.8, type: "move", key: "undo", wait_s: 30 }
  ], 2.4, { fresh: true }).has("Unsaved changes")
  cli(["delete", gone])
  assert.equal(cli(["save", revised]), gone)
  render("save-after-delete", [click(0.8, "save"), { t: 1.2, type: "move", key: "delete-format", wait_s: 30 }], 1.8, { fresh: true, keep: true })
    .has("Willpower Cup", "Recent  4")
  const [separate, replacement] = cli(["history"])
  assert.deepEqual([separate.parent, separate.draft.name, replacement.id], [null, "Willpower Cup", gone])

  // A damaged draft in another project must not prevent a rulesheet export.
  const db = new DatabaseSync(join(home, "studio.sqlite3"))
  assert.equal(db.prepare("UPDATE revision SET draft = '{' WHERE id = ?").run(first.id).changes, 1)
  db.close()
  const rules = join(home, "rulesheet.md")
  const saved = render("saved-rulesheet", [
    click(1.6, "save"), { t: 1.8, type: "move", key: "delete-format", wait_s: 30 },
    click(2.1, "history"), click(2.5, "library-tabs/segment3"), click(2.9, "export-rulesheet"),
    { t: 3.7, type: "file-dialog", path: rules }
  ], 4.9)
  const text = readFileSync(rules, "utf8")
  const revision = text.match(/^Revision (\d+) /m)?.[1]
  assert(revision)
  saved.has("Saved revision #" + revision, "Saved Rulesheet.")
  const expected = run(bin("pvprank-studio"), ["export", "rulesheet", original])
  assert.equal(text, expected.replace("Revision unsaved", "Revision " + revision))
}
