#!/usr/bin/env node
// Drives scripts/update-official.mjs on a temporary copy of data, without a network request.
// Usage: .agents/skills/verify/scripts/data-update.mjs
// A stand-in for cargo gives the script the bundle that the download would give, made from the files in data.
// The Rust tests of the download (crates/exchange/src/live.rs) check the other half.
// $STUDIO_PROOF/data-update.log gets the output and the exit code of each run.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { appendFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { delimiter, join } from "node:path"

assert(process.env.STUDIO_PROOF, "Set STUDIO_PROOF to the run directory.")
const log = join(process.env.STUDIO_PROOF, "data-update.log")
writeFileSync(log, "")
const root = mkdtempSync(join(tmpdir(), "studio-data-update-"))
const data = name => join(root, "data", name)
const text = name => readFileSync(data(name), "utf8")
try {
  cpSync("data", join(root, "data"), { recursive: true })
  mkdirSync(join(root, "scripts"))
  cpSync("scripts/update-official.mjs", join(root, "scripts/update-official.mjs"))
  mkdirSync(join(root, "bin"))
  writeFileSync(join(root, "bin/cargo"), `#!/usr/bin/env node
const { appendFileSync, readFileSync } = require("node:fs")
appendFileSync(${JSON.stringify(join(root, "cargo.log"))}, process.argv.slice(2).join(" ") + "\\n")
process.stdout.write(readFileSync(${JSON.stringify(join(root, "bundle.json"))}))
`, { mode: 0o755 })

  const files = {}
  for (const kind of ["rankings", "overrides"]) {
    for (const name of readdirSync(data("official/" + kind))) {
      const [, cup, cp] = name.match(/^(\w+)-(\d+)\.json$/)
      files[kind === "rankings" ? `rankings/${cup}/overall/rankings-${cp}.json` : `overrides/${cup}/${cp}.json`] = text(`official/${kind}/${name}`)
    }
  }
  const { repository, commit } = JSON.parse(text("SOURCE.json"))
  const bundle = {
    source: JSON.stringify({ repository, commit }), gameMaster: text("gamemaster.json"), files,
    leagues: JSON.parse(text("official/leagues.json"))
  }
  const download = bundle => writeFileSync(join(root, "bundle.json"), JSON.stringify(bundle))
  const update = (title, ...args) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [join(root, "scripts/update-official.mjs"), ...args], {
      encoding: "utf8", env: { ...process.env, PATH: join(root, "bin") + delimiter + process.env.PATH }
    })
    appendFileSync(log, `## ${title}\n$ node scripts/update-official.mjs ${args.join(" ")}\n${stdout}${stderr}exit ${status}\n\n`)
    return { status, stdout, stderr }
  }

  download(bundle)
  const current = update("No change", "--check")
  assert.equal(current.status, 0, current.stdout + current.stderr)
  assert.match(current.stdout, /, 0 different\./)

  const ranking = "official/rankings/all-1500.json"
  const good = text(ranking)
  writeFileSync(data(ranking), "[]\n")
  const stale = update("A stale file, check only", "--check")
  assert.equal(stale.status, 1)
  assert.match(stale.stdout, /Different official\/rankings\/all-1500\.json/)
  assert.equal(text(ranking), "[]\n", "--check must not write")
  const updated = update("A stale file, update", "--latest")
  assert.equal(updated.status, 0)
  assert.match(updated.stdout, /Updated official\/rankings\/all-1500\.json/)
  assert.equal(text(ranking), good)

  // PvPoke removes a cup some time after its season. The script names its files and keeps them.
  const kept = Object.fromEntries(Object.entries(files).filter(([path]) => !path.includes("/gymbreakers/")))
  download({ ...bundle, files: kept })
  const removed = update("A removed cup")
  assert.equal(removed.status, 1)
  for (const kind of ["rankings", "overrides"]) {
    assert(removed.stderr.includes(`PvPoke removed official/${kind}/gymbreakers-1500.json.`), removed.stderr)
    assert(existsSync(data(`official/${kind}/gymbreakers-1500.json`)))
  }

  const calls = readFileSync(join(root, "cargo.log"), "utf8").trim().split("\n")
  for (const call of calls) assert.match(call, /-p studio-exchange --example built_in_files/)
  assert.deepEqual(calls.map(call => call.endsWith("-- --latest")), [false, false, true, false])
  console.log(readFileSync(log, "utf8") + "The data update passed.")
} finally {
  rmSync(root, { recursive: true })
}
