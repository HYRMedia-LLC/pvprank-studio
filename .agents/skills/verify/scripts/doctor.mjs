#!/usr/bin/env node
// Read-only check of the builds that the verification drives: the site build, and the release CLI and desktop app.
// Usage: .agents/skills/verify/scripts/doctor.mjs
import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { accessSync, constants, readFileSync } from "node:fs"
import { join, resolve } from "node:path"

const { version } = JSON.parse(readFileSync("package.json", "utf8"))
const html = readFileSync("dist/site/index.html", "utf8")
assert(html.includes("PvPRank Studio") && html.includes(`v${version} · Development build`), "Run pnpm run site:build.")

const bin = name => join(resolve(process.env.CARGO_TARGET_DIR || "target"), "release", name)
accessSync(bin("studio-desktop"), constants.X_OK)
const cli = args => execFileSync(bin("pvprank-studio"), args, {
  encoding: "utf8", env: { ...process.env, PVPRANK_STUDIO_OFFLINE: "1" }
})
assert(cli(["--version"]).includes(version), "The CLI has another version. Build it again.")
const data = JSON.parse(cli(["data"]))
assert(readFileSync("Cargo.toml", "utf8").includes(data.engine), "The CLI has another engine. Build it again.")
const digest = createHash("sha256").update(readFileSync("data/gamemaster.json")).digest("hex")
assert.equal(data.sha256, digest, "The CLI has other game data. Build it again.")
console.log(`Studio ${version} is ready. Engine ${data.engine}. Game data ${data.commit}.`)
