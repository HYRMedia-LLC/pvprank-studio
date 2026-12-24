import assert from "node:assert/strict"
import {
  cli, click, render, type
} from "./harness.mjs"

export function publish() {
  const original = "examples/willpower.json"
  const nightfall = cli(["import-pvprank", "examples/pvprank.json"])
  // Make a project whose latest revision has rules that PvPRank cannot hold.
  const first = { id: cli(["save", original]) }
  cli(["save", "examples/roster.json", "--parent", first.id])
  const projectKey = "recent-" + first.id
  const previewRules = cli(["prepare-pvprank", original])
  assert.deepEqual(Object.keys(previewRules.format).sort(), ["name", "rules"])
  assert.deepEqual(cli(["prepare-pvprank", "-"], JSON.stringify(nightfall)).draft, nightfall)
  const publish = render("publish", [click(1.6, "tabs/segment6")], 2.6, { size: "1080x740" })
  publish.has("Publish to PvPRank", "Sign in with Discord", "Apply team rules", "Use each species one time.", "Mega or Primal: at most 1.")
  assert(!publish.element("pvprank-publish"))
  const blocked = render("publish-blocked", [
    click(0.6, projectKey), { t: 1, type: "move", key: "tabs/segment6", wait_s: 90 }, click(1.4, "tabs/segment6"),
    { t: 1.8, type: "move", key: "blocked-rulesheet", wait_s: 90 }
  ], 2.3, { fresh: true })
  blocked.has("PvPRank cannot hold this cup", "PvPRank cannot hold rules for the selected three. Psychic: at least 1.")
  assert(!blocked.element("connect-discord"))
  const prepared = render("prepare", [
    click(1.6, "tabs/segment6"), click(2.2, "adopt"), click(3.6, "save-for-publish")
  ], 4.6, { theme: "dark" })
  prepared.has("Complete", "Sign in with Discord")
  assert(!prepared.element("adopt"))
  assert(!prepared.element("pvprank-stage"))
  assert(prepared.element("local-revision").focused)
  assert.deepEqual(cli(["history"])[0].draft, previewRules.draft)
}
