import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"

// Usage: node scripts/test-package.mjs <package> <CLI executable>
// The pull request checks give the release build of the desktop app instead of a package. Then the script installs nothing.
const [packagePath, cliPath] = process.argv.slice(2).map(p => resolve(p))
assert(packagePath && cliPath, "Pass the desktop package or executable, and the CLI executable.")
const home = mkdtempSync(join(tmpdir(), "studio-installed-"))
const env = {
  ...process.env, PVPRANK_STUDIO_HOME: home, RUNE_DIRS_ROOT: home,
  PVPRANK_STUDIO_OFFLINE: "1", APPIMAGE_EXTRACT_AND_RUN: "1"
}
const run = (exe, args) =>
  execFileSync(exe, args, { cwd: home, env, encoding: "utf8", timeout: 180_000, maxBuffer: 8 * 1024 * 1024 })
const version = JSON.parse(readFileSync("package.json", "utf8")).version
assert.equal(run(cliPath, ["--version"]).trim(), "pvprank-studio " + version)
const sample = resolve("examples/willpower.json")
const result = JSON.parse(run(cliPath, ["analyze", sample]))
assert.equal(result.report.rows.length, 334)
assert.deepEqual([result.report.measured, result.report.pairs], [200, 19900])
assert.equal(result.report.rows[0].id, "muk_alolan")
// The official league list is a part of the binary.
assert(JSON.parse(run(cliPath, ["quick-add", sample, "--top", "10"])).bans.includes("melmetal"))
const format = JSON.parse(run(cliPath, ["import-pvprank", resolve("examples/pvprank.json")]))
assert.equal(format.name, "Nightfall Cup")
assert.equal(format.advanced.roster.points[0].cost, 2.5)
assert.equal(format.levelCap, 51)
const advanced = resolve("examples/roster.json")
const check = JSON.parse(run(cliPath, ["check-roster", advanced,
  "--roster", "umbreon,malamar,murkrow,hypno,machamp,medicham", "--selected", "hypno,machamp,medicham"]))
assert.deepEqual([check.legal, check.points, check.violations], [true, 6, []])
assert.deepEqual(check.members.map(m => [m.id, m.points]),
  [["umbreon", 2], ["malamar", 2], ["murkrow", 2], ["hypno", 0], ["machamp", 0], ["medicham", 0]])
assert.equal(JSON.parse(run(cliPath, ["explain", advanced, "gardevoir"])).eligible, false)
const id = JSON.parse(run(cliPath, ["save", advanced]))
assert.deepEqual(JSON.parse(run(cliPath, ["export-project", id])).project.revisions[0].draft, JSON.parse(readFileSync(advanced, "utf8")))
let app = packagePath
let installed = false
if (process.platform === "win32") {
  assert(process.env.GITHUB_ACTIONS, "Install the MSI only on a disposable Windows runner.")
  app = join(process.env.LOCALAPPDATA ?? "", "Programs", "PvPRank Studio", "pvprank-studio.exe")
  assert(!existsSync(app), "A local copy already exists.")
  run("msiexec", ["/i", packagePath, "/qn", "/norestart", "/l*v", join(home, "install.log")])
  installed = true
} else if (packagePath.endsWith(".app")) {
  app = join(packagePath, "Contents", "MacOS", "pvprank-studio")
  run("codesign", ["--verify", "--strict", "--deep", packagePath])
}
try {
  assert(existsSync(app), "Cannot find the installed desktop app.")
  const tree = join(home, "tree.json")
  const args = ["--scale", "1", "--realtime", "--at", "8", "--tree", tree, "--snap", join(home, "cup.png")]
  const script = join(home, "format.events")
  const click = (t, key) => ({ t, type: "click", key, wait_s: 30 })
  const start = [click(0.2, "start-willpower"), { t: 0.5, type: "move", key: "field-334", wait_s: 60 }]
  writeFileSync(script, JSON.stringify(start))
  run(app, [...args, "--script", script])
  const contents = JSON.parse(readFileSync(tree, "utf8"))
  assert(contents.elements.some(e => e.key === "row-muk_alolan" && e.role === "option" && e.focusable))
  assert(contents.elements.some(e => e.key === "edit-types"))
  const visible = new Set(contents.elements.map(e => e.text))
  for (const text of ["Willpower Cup", "334", "55,611", "Muk (Alolan)", "Complete", "Rule tools", "Updates"]) {
    assert(visible.has(text), "Installed app lacks " + text)
  }
  writeFileSync(script, JSON.stringify([
    ...start,
    click(1.5, "history"), click(2, "library-tabs/segment2"), click(2.6, "import-pvprank"),
    { t: 3.2, type: "file-dialog", path: resolve("examples/pvprank.json") },
    click(4, "open-pvprank"), click(4.8, "run"),
    { t: 5.4, type: "move", key: "field-160", wait_s: 60 }
  ]))
  run(app, [...args, "--script", script])
  const imported = JSON.parse(readFileSync(tree, "utf8"))
  const texts = new Set(imported.elements.map(e => e.text))
  for (const text of ["Nightfall Cup", "160", "12,720", "Complete"]) {
    assert(texts.has(text), "Packaged PvPRank import lacks " + text)
  }
  console.log("Imported Nightfall Cup and verified 160 forms and 12,720 matchups.")
  console.log("Verified " + version + " on " + process.platform + " " + process.arch + " with 334 forms and 55,611 matchups.")
} finally {
  if (installed) {
    run("msiexec", ["/x", packagePath, "/qn", "/norestart", "/l*v", join(home, "uninstall.log")])
    assert(!existsSync(app))
  }
}
rmSync(home, { recursive: true })
