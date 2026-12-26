// Drives the real desktop app and CLI. Each scene group makes the state that it needs in its own home folder.
// Usage: npm test [-- [--list] [--shard <number>/<total>] [group ...]]
// --shard runs one part of the groups. The parts together run each group one time.
// STUDIO_PROOF keeps the event files, element trees and images. STUDIO_JOBS sets the number of groups that run together.
import assert from "node:assert/strict"
import { execFileSync, fork } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { availableParallelism, tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { groups } from "./replay/groups.mjs"

const { values, positionals: args } = parseArgs({
  allowPositionals: true, options: { list: { type: "boolean" }, shard: { type: "string", default: "1/1" } }
})
const names = Object.keys(groups)
if (values.list) {
  console.log(names.join("\n"))
  process.exit()
}
const unknown = args.filter(name => !names.includes(name))
if (unknown.length) {
  console.error(`Unknown scene group: ${unknown.join(", ")}. The groups are: ${names.join(", ")}.`)
  process.exit(2)
}
const [, shard, shards] = (values.shard.match(/^(\d+)\/(\d+)$/) ?? []).map(Number)
assert(shard && shards && shard <= shards, "Write --shard as a number and a total, for example 1/3.")
// A scene mostly waits for its own clock, but a small runner draws slowly. Two groups together are safe there.
const jobs = Number(process.env.STUDIO_JOBS || (availableParallelism() <= 4 ? 2 : 6))
assert(Number.isInteger(jobs) && jobs > 0, "STUDIO_JOBS must be a whole number of 1 or more.")

execFileSync("cargo", ["build", "--locked", "--release", "-p", "studio-desktop", "-p", "studio-cli"], { stdio: "inherit" })
const root = mkdtempSync(join(tmpdir(), "pvprank-studio-"))
const child = fileURLToPath(new URL("replay/run.mjs", import.meta.url))
/** @type {Map<string, string>} */
const scenes = new Map()
/** @type {string[]} */
const failed = []

/** @param {string} name */
const runGroup = name => new Promise(done => {
  const home = join(root, name)
  const log = home + ".log"
  mkdirSync(home)
  const start = Date.now()
  const output = []
  /** @type {string[] | null} */
  let captures = null
  const group = fork(child, [name], { env: { ...process.env, STUDIO_REPLAY_HOME: home }, stdio: ["ignore", "pipe", "pipe", "ipc"] })
  group.stdout?.on("data", data => output.push(data))
  group.stderr?.on("data", data => output.push(data))
  group.on("message", message => { captures = /** @type {string[]} */ (message) })
  group.on("error", error => output.push(Buffer.from(String(error))))
  group.on("close", code => {
    const time = ((Date.now() - start) / 1000).toFixed(0) + " s"
    const repeated = (captures ?? []).filter(scene => scenes.has(scene))
    for (const scene of captures ?? []) scenes.set(scene, name)
    if (repeated.length) output.push(Buffer.from(`Another group also has the scene ${repeated.join(", ")}.\n`))
    if (code === 0 && captures && !repeated.length) {
      console.log(`Passed ${name} in ${time}. Scenes: ${captures.length}.`)
      rmSync(home, { recursive: true })
    } else {
      failed.push(name)
      writeFileSync(log, Buffer.concat(output))
      console.error(`\nFailed ${name} after ${time}.\n${readFileSync(log, "utf8")}\nInspect the profile and the captures in ${home}\n`)
    }
    done(undefined)
  })
})

const queue = names.filter(name => !args.length || args.includes(name)).filter((_, i) => i % shards === shard - 1)
const total = queue.length
await Promise.all(Array.from({ length: jobs }, async () => {
  for (let name = queue.shift(); name; name = queue.shift()) await runGroup(name)
}))
if (failed.length) {
  console.error(`${failed.length} of ${total} scene groups failed: ${failed.join(", ")}. The output is in ${root}`)
  process.exit(1)
}
rmSync(root, { recursive: true })
console.log(`Passed ${total} scene groups. Scenes: ${scenes.size}.`)
