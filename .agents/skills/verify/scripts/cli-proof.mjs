#!/usr/bin/env node
// Drives the release CLI through the features in the feature map and checks each result.
// Usage: .agents/skills/verify/scripts/cli-proof.mjs [--against <cli>] [--changed <case,case>]
// --against also runs each command with another build. The two results must be equal, except the engine commit.
// --changed names the cases whose result must differ from that build.
// $STUDIO_PROOF/cli gets the input, the output and the exit code of each command, and summary.json.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { parseArgs } from "node:util"

const { values } = parseArgs({ options: { against: { type: "string" }, changed: { type: "string", default: "" } } })
const changed = new Set(values.changed.split(",").filter(Boolean))
assert(process.env.STUDIO_PROOF, "Set STUDIO_PROOF to the run directory.")
const proof = join(process.env.STUDIO_PROOF, "cli")
mkdirSync(proof, { recursive: true })
const home = mkdtempSync(join(tmpdir(), "studio-cli-proof-"))
const env = { ...process.env, PVPRANK_STUDIO_HOME: home, PVPRANK_STUDIO_OFFLINE: "1" }
const mine = join(resolve(process.env.CARGO_TARGET_DIR || "target"), "release", "pvprank-studio")
const start = (cli, args, input) => {
  const { status, stdout, stderr, error } = spawnSync(cli, args, { env, input, encoding: "utf8", maxBuffer: 2 ** 28 })
  if (error) throw error
  return { status, stdout, stderr }
}
const engine = cli => JSON.parse(start(cli, ["data"]).stdout).engine
const other = values.against && { cli: resolve(values.against), engine: engine(resolve(values.against)) }
const own = engine(mine)
const summary = []

/** Runs one command, keeps its transcript and compares it with the other build. */
function run(name, args, input) {
  const text = input && JSON.stringify(input)
  const result = start(mine, args, text)
  writeFileSync(join(proof, name + ".out"), result.stdout)
  const entry = { name, command: ["pvprank-studio", ...args].join(" "), input, exit: result.status, stderr: result.stderr }
  if (other) {
    const before = start(other.cli, args, text)
    before.stdout = before.stdout.replaceAll(other.engine, own)
    const same = JSON.stringify(before) === JSON.stringify(result)
    entry.against = same ? "equal" : "different"
    if (!same) entry.before = { exit: before.status, stderr: before.stderr }
    assert.equal(same, !changed.has(name), `${name}: the result is ${entry.against} from the other build`)
  }
  summary.push(entry)
  return result
}
const json = (name, args, input) => {
  const { status, stdout, stderr } = run(name, args, input)
  assert.equal(status, 0, `${name}: ${stderr}`)
  return JSON.parse(stdout)
}
const read = path => JSON.parse(readFileSync(path, "utf8"))
const willpower = read("examples/willpower.json")

const cases = {
  "Import a format": () => {
    const file = name => {
      const format = read("examples/pvprank.json")
      if (name) format.rules.teamRules.limits[0].name = name
      return format
    }
    const draft = json("import-valid", ["import-pvprank", "-"], file())
    assert.deepEqual(draft.advanced.roster.limits.map(limit => limit.name), ["Mega or Primal", "Ghost picks"])
    for (const name of ["mega", "restricted"]) {
      const { status, stdout, stderr } = run("import-" + name, ["import-pvprank", "-"], file(` ${name} `))
      assert.deepEqual([status, stdout], [1, ""])
      assert.equal(stderr, `PvPRank keeps the limit name "${name}" for its own rules. Give the limit another name.\n`)
    }
    json("import-similar", ["import-pvprank", "-"], file("restricted picks"))
  },
  "Prepare a publication": () => {
    const draft = name => ({ ...willpower, advanced: { roster: { limits: [{ name, max: 1, filter: { type: "steel" } }] } } })
    const { format } = json("prepare-valid", ["prepare-pvprank", "-"], draft("Steel picks"))
    assert.deepEqual(format.rules.teamRules.limits.map(limit => limit.name), ["Steel picks"])
    for (const name of ["mega", "restricted"]) {
      const { status, stdout, stderr } = run("prepare-" + name, ["prepare-pvprank", "-"], draft(name))
      assert.deepEqual([status, stdout], [1, ""])
      assert.match(stderr, new RegExp(`limit name "${name}" for its own rules`))
    }
  },
  "Analyze an official cup": () => {
    const cup = json("cup", ["community", "gymbreakers"])
    const { report } = json("cup-matrix", ["analyze", "--matrix", "-"], cup)
    // Count the wins again from the ratings of the matrix. A mirror does not count.
    for (const [i, row] of report.rows.entries()) {
      const wins = report.matrix[i].filter((rating, j) => j !== i && rating > report.matrix[j][i]).length
      assert.equal(row.wins, wins, row.id)
    }
    assert.equal(json("cup-shields", ["shields", "-"], cup).balances.length, 3)
  },
  "Explain a form": () => {
    const reasons = {
      gardevoir_shadow: "The ban on Gardevoir covers this form.",
      tinkaton: "This form has none of the allowed types (dark, psychic, fighting).",
      mewtwo: "This form is unavailable at 1500 CP.",
      gyarados_mega: "The cup excludes Mega forms.",
      annihilape: "The cup permits this fighting/ghost form at 1500 CP and level cap 50."
    }
    for (const [id, reason] of Object.entries(reasons)) {
      const result = json("explain-" + id, ["explain", "-", id], willpower)
      assert.deepEqual([result.eligible, result.reasons], [id === "annihilape", [reason]], id)
    }
  },
  "Optimize a cup": () => {
    const found = json("optimize", ["optimize", "--max-edits", "3", "--never-ban", "medicham", "-"], willpower)
    assert(found.improved && found.trials.length)
    for (const trial of found.trials) assert(trial.edits <= 3 && !trial.draft.bans.includes("medicham"), trial.id)
    const { report } = json("optimize-check", ["analyze", "-"], found.trials[0].draft)
    assert.deepEqual(report.balance, found.trials[0].balance)
    // A ban on a base form also removes its Shadow form.
    for (const ban of found.trials[0].draft.bans) {
      assert(!report.rows.some(row => row.id === ban || row.id === ban + "_shadow"), ban)
    }
  },
  "Rank each league": () => {
    for (const { name, cp, megas, top } of read("data/official/leagues.json")) {
      const league = { ...willpower, name: "Open cup", cp, megas, types: [], bans: [] }
      const scene = "league-" + name.toLowerCase().replaceAll(" ", "-")
      const { rankings } = json(scene, ["analyze", "-"], league).report
      for (const role of ["overall", "leads", "closers", "switches", "chargers", "attackers", "consistency"]) {
        assert(rankings[role].length > 0, `${name} has no ${role} list`)
      }
      assert.deepEqual(json(scene + "-top", ["quick-add", "-", "--top", "3"], league).bans, top.slice(0, 3))
      // The 500 CP list of PvPRank is Little Cup, which has rules of its own.
      if (cp > 500) assert.deepEqual(rankings.overall.slice(0, top.length).map(entry => entry.id), top, name)
    }
  }
}

try {
  for (const [name, drive] of Object.entries(cases)) {
    drive()
    console.log("Passed: " + name)
  }
  for (const name of changed) assert(summary.some(entry => entry.name === name), "Unknown case: " + name)
  const equal = summary.filter(entry => entry.against === "equal").length
  console.log(`${summary.length} commands.` + (other ? ` ${equal} equal to the other build, ${summary.length - equal} changed as named.` : ""))
} finally {
  writeFileSync(join(proof, "summary.json"), JSON.stringify({ engine: own, against: other?.engine, commands: summary }, null, 2) + "\n")
  rmSync(home, { recursive: true })
}
