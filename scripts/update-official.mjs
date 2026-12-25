// Rebuild the built-in copy of the game data in data from the commit in data/SOURCE.json and the published PvPRank lists.
// The download of the app gives the files (crates/exchange/src/live.rs). This script only writes them.
// Usage: node scripts/update-official.mjs [--latest] [--check]
// --latest first moves the copy to the data commit of PvPRank.
// --check writes nothing and fails if a file is different.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

const root = new URL("../data/", import.meta.url)
const check = process.argv.includes("--check")
const latest = process.argv.includes("--latest") ? ["--", "--latest"] : []
const json = execFileSync("cargo", ["run", "--quiet", "--locked", "-p", "studio-exchange", "--example", "built_in_files", ...latest], {
  cwd: fileURLToPath(root), encoding: "utf8", maxBuffer: 2 ** 28, stdio: ["ignore", "pipe", "inherit"]
})
const bundle = JSON.parse(json)
const lines = (list) => `[\n${list.map((item) => JSON.stringify(item)).join(",\n")}\n]\n`
const { repository, commit } = JSON.parse(bundle.source)
const master = Buffer.from(bundle.gameMaster)
const blob = createHash("sha1").update(`blob ${master.length}\0`).update(master).digest("hex")

/** The new files, by their paths in data. */
const files = new Map([
  ["gamemaster.json", bundle.gameMaster],
  ["SOURCE.json", JSON.stringify({ repository, commit, blob }) + "\n"],
  ["official/leagues.json", lines(bundle.leagues)],
])
for (const [path, text] of Object.entries(bundle.files)) {
  const name = path.replace(/^(\w+)\/(\w+)\/(?:overall\/rankings-)?(\d+)\.json$/, "official/$1/$2-$3.json")
  files.set(name, lines(JSON.parse(text)))
}

let changed = 0
for (const [path, text] of files) {
  const file = new URL(path, root)
  if (existsSync(file) && readFileSync(file, "utf8") === text) continue
  changed++
  console.log(`${check ? "Different" : "Updated"} ${path}`)
  if (!check) writeFileSync(file, text)
}
console.log(`${files.size} files, ${changed} different.`)
if (check && changed) process.exitCode = 1

for (const kind of ["rankings", "overrides"]) {
  for (const name of readdirSync(new URL(`official/${kind}/`, root))) {
    if (files.has(`official/${kind}/${name}`)) continue
    console.error(`PvPoke removed official/${kind}/${name}. Remove its cup from crates/formats/src/data.rs, then delete the file.`)
    process.exitCode = 1
  }
}
