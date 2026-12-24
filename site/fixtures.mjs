import assert from "node:assert/strict"
import { copyFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { guides } from "./content/guides.ts"

const proof = process.env.STUDIO_PROOF
assert(proof, "Set STUDIO_PROOF to the native replay directory.")
const read = path => JSON.parse(readFileSync(path, "utf8"))
const [first, second] = ["base", "charm"].map(name => read(join(proof, name + "-analysis.json")))
assert.deepEqual(first.source, second.source)
function preview({ draft, report }) {
  // The example shows seven rows. The Gardevoir forms rank below the first seven, so they replace the last rows.
  const ranked = report.rows.map(({ id, name, types, score }, i) => ({ id, name, types, score, rank: i + 1 }))
  const gardevoir = ranked.filter(row => row.id.startsWith("gardevoir"))
  const rows = [...ranked.slice(0, 7 - gardevoir.length), ...gardevoir]
  return { draft, count: report.rows.length, rows }
}
const results = { source: first.source, banned: preview(first), allowed: preview(second) }
const labels = readdirSync(proof).filter(file => file.endsWith(".events")).flatMap(file =>
  read(join(proof, file.replace(".events", ".json"))).elements.map(element => element.text).filter(Boolean))
const source = readdirSync("crates/desktop/src", { recursive: true, encoding: "utf8" }).filter(file => file.endsWith(".rs"))
  .map(file => readFileSync(join("crates/desktop/src", file), "utf8")).join("\n")
for (const guide of guides) {
  for (const [, label] of JSON.stringify(guide).matchAll(/\*\*([^*]+)\*\*/g)) {
    assert(labels.some(text => text.includes(label)) || source.includes(label), guide.slug + ": unknown Studio label " + label)
  }
}
const outcomes = {
  willpower: {
    baseline: ["334"], charm: ["336"], win: ["778  /  221"], flip: ["#155", "248  /  751"],
    unpin: ["New"]
  },
  import: { "local-copy": ["160", "12,720"] },
  roster: {
    roster: ["Illegal roster  ·  Points 8",
      "The selected team must include at least 1 Psychic-type Pokémon. No matches among Muk (Alolan), Annihilape, Annihilape (Shadow)."],
    legal: ["Legal roster  ·  Points 4"]
  },
  optimize: { experiments: ["50.83%", "46.89%", "5.06%", "52.93%", "43.58%", "4.49%"] }
}
for (const [slug, captures] of Object.entries(outcomes)) {
  const guide = guides.find(g => g.slug === "tutorials/" + slug)
  assert(guide, "Missing tutorial: " + slug)
  const instructions = guide.sections.flatMap(section => section.steps ?? []).join(" ").replaceAll("**", "")
  for (const [name, values] of Object.entries(captures)) {
    const text = read(join(proof, name + ".json")).elements.map(e => e.text).filter(Boolean)
    if (name === "unpin") {
      const summary = text.filter(t => /^(Previous  ·|Current  ·|\d+ ranked of \d+ forms  ·)/.test(t)).map(t => t.split("  ·  ")[0])
      assert.deepEqual(summary, ["Previous", "245 ranked of 334 forms", "Current", "247 ranked of 336 forms"])
      for (const pair of ["Previous has 334 forms", "Current has 336 forms"]) {
        assert(instructions.includes(pair), slug + " must explain " + pair)
      }
    }
    for (const value of values) {
      assert(text.includes(value), name + " no longer shows " + value)
      const expected = value.replace("  /  ", " to ").replace("#", "rank ").replace("  ·  ", " · ")
      assert(instructions.includes(expected), slug + " must explain " + expected)
    }
  }
}
const screens = ["setup", "baseline", "dark", "charm", "unpin", "format-preview", "roster", "experiments"]
if (process.argv.includes("--update")) {
  for (const name of screens) copyFileSync(join(proof, name + ".png"), "site/public/screens/" + name + ".png")
  writeFileSync("site/results.json", JSON.stringify(results, null, 2) + "\n")
} else {
  assert.deepEqual(read("site/results.json"), results, "Run the Studio replay and review the changed rankings.")
}
