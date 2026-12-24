// Apply the GitHub settings in .github/settings, or report drift with --check. Requires gh with admin access.
// Usage: node scripts/github-settings.mjs [--check] [owner/repo]
import { execFileSync } from "node:child_process"
import { readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

const dir = fileURLToPath(new URL("../.github/settings/", import.meta.url))
const read = name => JSON.parse(readFileSync(join(dir, name), "utf8"))
const check = process.argv.includes("--check")
const repo = process.argv.slice(2).find(arg => !arg.startsWith("--")) ?? "HYRMedia-LLC/pvprank-studio"
const base = `repos/${repo}`

const gh = (method, path, /** @type {unknown} */ body = undefined, /** @type {"inherit" | "ignore"} */ stderr = "inherit") => {
  const args = ["api", "-X", method, path, ...(body === undefined ? [] : ["--input", "-"])]
  const input = body === undefined ? undefined : JSON.stringify(body)
  const out = execFileSync("gh", args, { input, encoding: "utf8", stdio: ["pipe", "pipe", stderr] })
  return out.trim() ? JSON.parse(out) : null
}
const sleep = ms => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)
// GitHub answers 409 for the allowed actions until the repository selects them. Drift reports it as missing.
const get = path => { try { return gh("GET", path, undefined, "ignore") } catch { return null } }

// Lists each value in `want` that `have` does not match. `have` can hold other fields. Array order is ignored.
const drift = (want, have, at) => {
  const fail = [`${at}: want ${JSON.stringify(want)}, have ${JSON.stringify(have)}`]
  if (Array.isArray(want)) {
    const same = Array.isArray(have) && have.length === want.length &&
      want.every(item => have.some(other => drift(item, other, at).length === 0))
    return same ? [] : fail
  }
  if (want !== null && typeof want === "object") {
    if (have === null || typeof have !== "object") return fail
    return Object.entries(want).flatMap(([key, value]) => drift(value, have[key], `${at}.${key}`))
  }
  return want === have ? [] : fail
}

const repository = read("repository.json")
const actions = read("actions.json")
// These features have no fields. PUT turns one on, and DELETE turns it off.
const toggle = (name, path, enabled) => ({
  name, path: `${base}/${path}`, want: { enabled }, apply: () => gh(enabled ? "PUT" : "DELETE", `${base}/${path}`)
})
const settings = [
  { name: "repository", path: base, want: repository.repository, apply: want => gh("PATCH", base, want) },
  { name: "topics", path: `${base}/topics`, want: { names: repository.topics }, apply: want => gh("PUT", `${base}/topics`, want) },
  toggle("private vulnerability reporting", "private-vulnerability-reporting", repository.private_vulnerability_reporting),
  toggle("Dependabot security updates", "automated-security-fixes", repository.dependabot_security_updates),
  // GitHub rejects the results of .github/workflows/codeql.yml while default setup is on.
  // The change runs as a job, so the apply waits for the new state.
  {
    name: "CodeQL default setup", path: `${base}/code-scanning/default-setup`, want: { state: repository.codeql_default_setup },
    apply: want => {
      gh("PATCH", `${base}/code-scanning/default-setup`, want)
      for (let wait = 0; wait < 30 && get(`${base}/code-scanning/default-setup`)?.state !== want.state; wait++) sleep(2000)
      // Stop before the rulesets. The code_scanning rule needs results that default setup blocks.
      if (get(`${base}/code-scanning/default-setup`)?.state !== want.state) throw new Error("CodeQL default setup did not change to " + want.state)
    }
  },
  // The allowed actions require the "selected" policy, so the permissions come first.
  ...[
    ["actions permissions", "actions/permissions", actions.permissions],
    ["allowed actions", "actions/permissions/selected-actions", actions.selected_actions],
    ["workflow token", "actions/permissions/workflow", actions.workflow],
    ["fork pull request approval", "actions/permissions/fork-pr-contributor-approval", actions.fork_pr_contributor_approval]
  ].map(([name, path, want]) => ({ name, path: `${base}/${path}`, want, apply: want => gh("PUT", `${base}/${path}`, want) }))
]

const problems = []
const applied = []

for (const { name, path, want, apply } of settings) {
  let found = drift(want, get(path), name)
  if (found.length && !check) {
    apply(want)
    applied.push(name)
    found = drift(want, get(path), name)
  }
  problems.push(...found)
}

const rulesets = readdirSync(join(dir, "rulesets")).sort().map(file => read(`rulesets/${file}`))
const liveRulesets = () => gh("GET", `${base}/rulesets?includes_parents=false&per_page=100`)
for (const want of rulesets) {
  const id = liveRulesets().find(ruleset => ruleset.name === want.name)?.id
  const at = `ruleset "${want.name}"`
  let found = id ? drift(want, gh("GET", `${base}/rulesets/${id}`), at) : [`${at}: missing`]
  if (found.length && !check) {
    const saved = id ? gh("PUT", `${base}/rulesets/${id}`, want) : gh("POST", `${base}/rulesets`, want)
    applied.push(at)
    found = drift(want, saved, at)
  }
  problems.push(...found)
}
const names = new Set(rulesets.map(ruleset => ruleset.name))
for (const extra of liveRulesets().filter(ruleset => !names.has(ruleset.name))) {
  problems.push(`ruleset "${extra.name}": not in .github/settings/rulesets`)
}

const labels = read("labels.json")
const key = name => name.toLowerCase()
// Groups the drift by label, so each label gets one fix.
const labelDrift = live => [
  ...labels.map(want => {
    const have = live.find(label => key(label.name) === key(want.name))
    const at = `label "${want.name}"`
    return have
      ? { problems: drift(want, have, at), fix: () => gh("PATCH", `${base}/labels/${encodeURIComponent(have.name)}`, { new_name: want.name, color: want.color, description: want.description }) }
      : { problems: [`${at}: missing`], fix: () => gh("POST", `${base}/labels`, want) }
  }),
  ...live.filter(label => !labels.some(want => key(want.name) === key(label.name))).map(label => ({
    problems: [`label "${label.name}": not in labels.json`],
    fix: () => gh("DELETE", `${base}/labels/${encodeURIComponent(label.name)}`)
  }))
].filter(item => item.problems.length)
const liveLabels = () => gh("GET", `${base}/labels?per_page=100`)
let labelProblems = labelDrift(liveLabels())
if (labelProblems.length && !check) {
  for (const { fix } of labelProblems) fix()
  applied.push("labels")
  labelProblems = labelDrift(liveLabels())
}
problems.push(...labelProblems.flatMap(item => item.problems))

for (const name of applied) console.log(`applied: ${name}`)
for (const problem of problems) console.log(`drift: ${problem}`)
if (problems.length) process.exit(1)
console.log(`The settings of ${repo} match .github/settings.`)
