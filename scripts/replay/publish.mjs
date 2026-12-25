import assert from "node:assert/strict"
import {
  cli, click, press, render, type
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
  // A limit with a name that PvPRank keeps stops the publication before the connection. Another name permits it.
  const limit = name => [
    click(1.5, "edit-team"), click(2, "limit-add"), click(2.4, "team-search"), type(2.6, "steel"), press(3.2, "Enter"),
    { t: 3.6, type: "move", key: "team-name", wait_s: 30 }, click(4.2, "team-name"), type(4.4, name),
    click(5.6, "tabs/segment6")
  ]
  const kept = render("publish-kept-name", [...limit("restricted"), { t: 6, type: "move", key: "blocked-rulesheet", wait_s: 90 }], 6.6)
  kept.has("restricted: at most 1", "PvPRank cannot hold this cup",
    'PvPRank keeps the limit name "restricted" for its own rules. Give the limit another name.')
  assert(!kept.element("connect-discord") && !kept.element("adopt"))
  const free = render("publish-free-name", [...limit("restricted picks"), { t: 6, type: "move", key: "adopt", wait_s: 90 }], 6.6)
  free.has("restricted picks: at most 1", "Apply team rules", "Sign in with Discord")
  assert(!free.element("blocked-rulesheet"))
  const prepared = render("prepare", [
    click(1.6, "tabs/segment6"), click(2.2, "adopt"), click(3.6, "save-for-publish")
  ], 4.6, { theme: "dark" })
  prepared.has("Complete", "Sign in with Discord")
  assert(!prepared.element("adopt"))
  assert(!prepared.element("pvprank-stage"))
  assert(prepared.element("local-revision").focused)
  assert.deepEqual(cli(["history"])[0].draft, previewRules.draft)
}
