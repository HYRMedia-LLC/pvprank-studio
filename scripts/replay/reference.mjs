import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  cli, proof, rankOf, read
} from "./harness.mjs"

// The CLI alone: the reference analyses, the PvPoke exchange and the comparison.
export function reference() {
  const original = "examples/willpower.json"
  const revised = "examples/charm.json"
  const base = cli(["analyze", original, "--matrix"])
  const charm = cli(["analyze", revised, "--matrix"])
  if (proof) {
    for (const [name, result] of Object.entries({ base, charm })) {
      writeFileSync(join(proof, name + "-analysis.json"), JSON.stringify(result))
    }
  }
  const digest = createHash("sha256").update(readFileSync("data/gamemaster.json")).digest("hex")
  assert.equal(base.source.dataSha256, digest)
  assert(readFileSync("Cargo.toml", "utf8").includes(base.source.engine))
  assert.equal(base.report.rows.length, 334)
  assert.equal(charm.report.rows.length, 336)
  const [murkrow, shadow] = ["murkrow_shadow", "gardevoir_shadow"].map(id => rankOf(charm.report, id))
  assert.deepEqual([murkrow, shadow], [6, 19])
  assert.equal(rankOf(charm.report, "gardevoir"), 31)
  assert.equal(charm.report.matrix[shadow][murkrow], 778)
  assert.equal(charm.report.matrix[murkrow][shadow], 221)
  assert.deepEqual(cli(["analyze", original, "--matrix"]), base)
  assert.deepEqual(cli(["analyze", revised, "--matrix"]), charm)
  const settings = cli(["export-pvpoke", revised])
  // PvPoke always applies its stat product floor, so the import turns it on.
  assert.deepEqual(cli(["import-pvpoke", "-"], JSON.stringify(settings)), { ...read(revised), advanced: { statProductFloor: true } })
  const comparison = cli(["compare", original, revised])
  assert.equal(comparison.changes.find(c => c.id === "gardevoir_shadow").newRank, 20)
}
