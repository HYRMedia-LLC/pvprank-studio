// Makes the release of the version in package.json. Each step first checks its result, so a second run continues after a stop.
// Usage: node scripts/release.mjs [--status | --dry-run] [--publish --notes <file>] [--deploy]
// --status shows each step and changes nothing. --dry-run prints the commands of the steps that are not done.
// Without --publish and --deploy, the script stops before the step that changes something public.
// APPLE_SIGN_IDENTITY and ASC_PROFILE select the signing identity and the notarization profile of this Mac.
import { execFile, spawn } from "node:child_process"
import { fileURLToPath } from "node:url"
import { parseArgs, promisify } from "node:util"
import { createRelease, Refusal } from "./release/steps.mjs"

const root = fileURLToPath(new URL("../", import.meta.url))
const execute = promisify(execFile)
const io = {
  root, env: process.env, log: line => console.log(line),
  sleep: ms => new Promise(done => setTimeout(done, ms)),
  gh: async args => (await execute("gh", args, { cwd: root, encoding: "buffer", maxBuffer: 64 * 1024 * 1024 })).stdout,
  git: async args => (await execute("git", args, { cwd: root, encoding: "utf8" })).stdout,
  fetch: async url => {
    const response = await fetch(url, { signal: AbortSignal.timeout(20_000) })
    return { status: response.status, text: await response.text() }
  },
  // The output of a quiet command can show account data.
  run: (file, args, { env, quiet }) => new Promise((done, fail) => {
    const child = spawn(file, args, { cwd: root, env: { ...process.env, ...env }, stdio: ["inherit", "pipe", "pipe"] })
    let output = ""
    const keep = stream => data => { output += data; if (!quiet) stream.write(data) }
    child.stdout.on("data", keep(process.stdout))
    child.stderr.on("data", keep(process.stderr))
    child.on("error", fail)
    child.on("close", code => done({ code, output }))
  })
}

const { values } = parseArgs({
  options: {
    status: { type: "boolean" }, "dry-run": { type: "boolean" }, publish: { type: "boolean" }, deploy: { type: "boolean" },
    notes: { type: "string" }
  }
})
try {
  const release = createRelease(io)
  if (values.status) {
    const { tag, now, states, note } = await release.status()
    console.log(`Release ${tag} at commit ${now.commit}`)
    for (const { step, done, detail } of states) console.log(`${done ? "done    " : "not done"} ${step.name}: ${detail}`)
    if (note) console.log("Note: " + note)
  } else {
    const flags = [values.publish && "--publish", values.deploy && "--deploy"].filter(flag => typeof flag === "string")
    const next = await release.run({ flags, notes: values.notes, dryRun: values["dry-run"] })
    if (next) console.log(`Stopped before ${next}. Check the results, and then run the script again with --${next}.`)
  }
} catch (error) {
  if (!(error instanceof Refusal) && !(error instanceof Error && "stderr" in error)) throw error
  console.error("Stopped: " + error.message.trim())
  process.exitCode = 1
}
