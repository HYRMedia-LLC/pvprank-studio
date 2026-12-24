// Rebuild data/official from the PvPoke commit in data/SOURCE.json and the published PvPRank lists.
// Usage: node scripts/update-official.mjs [--latest] [--check]
// --latest first moves data/SOURCE.json and data/gamemaster.json to the data commit of PvPRank.
// --check writes nothing and fails if a file is different.
import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { mkdir, readFile, writeFile } from "node:fs/promises"

const root = new URL("../data/", import.meta.url)
const check = process.argv.includes("--check")
const latest = process.argv.includes("--latest")
const source = JSON.parse(await readFile(new URL("SOURCE.json", root), "utf8"))
const { repository } = source

/** The cups that Studio ranks as a league or an official cup, and the open 500 CP list. */
const inputs = [
  ["all", 500],
  ["little", 500],
  ["all", 1500],
  ["all", 2500],
  ["all", 10000],
  ["mega", 1500],
  ["mega", 2500],
  ["mega", 10000],
  ["mountain", 1500],
  ["gymbreakers", 1500],
  ["euic2027", 1500],
]

/** The league lists of the Top buttons. PvPRank publishes no open list at 500 CP. */
const leagues = [
  { name: "Little Cup", cp: 500, megas: false, page: "little-500" },
  { name: "Great League", cp: 1500, megas: false, page: "great" },
  { name: "Ultra League", cp: 2500, megas: false, page: "ultra" },
  { name: "Master League", cp: 10000, megas: false, page: "master" },
  { name: "Mega Great League", cp: 1500, megas: true, page: "mega-1500" },
  { name: "Mega Ultra League", cp: 2500, megas: true, page: "mega-2500" },
  { name: "Mega Master League", cp: 10000, megas: true, page: "mega-10000" },
]

const request = async (url, method = "GET") => {
  const response = await fetch(url, { method, signal: AbortSignal.timeout(60_000) })
  assert(response.ok, `${url} gave HTTP ${response.status}.`)
  return response
}
const get = async (url) => Buffer.from(await (await request(url)).arrayBuffer())
const dataCommit = async () => {
  const response = await request("https://pvprank.win/data/main/great/overall/rankings-1500.json", "HEAD")
  const commit = response.headers.get("x-pvprank-data-commit")
  assert.match(commit ?? "", /^[0-9a-f]{40}$/, "PvPRank gave no data commit.")
  return commit
}
const commit = latest ? await dataCommit() : source.commit
const pvpoke = async (path) => {
  const bytes = await get(`https://raw.githubusercontent.com/${repository}/${commit}/src/data/${path}`)
  return JSON.parse(bytes.toString("utf8").replace(/^\uFEFF/, ""))
}
const lines = (list) => `[\n${list.map((item) => JSON.stringify(item)).join(",\n")}\n]\n`

// The ranker reads the score, the moveset and the most used moves of an entry.
const trim = ({ speciesId, score, moveset, moves }) => {
  const top = (kind, count) => {
    const list = (moves[kind] ?? []).slice(0, count).map(({ moveId }) => ({ moveId }))
    return list.length ? { [kind]: list } : {}
  }
  return {
    speciesId,
    score,
    moveset,
    moves: { ...top("fastMoves", 1), ...top("chargedMoves", 2), ...top("extraChargedMoves", 1) },
  }
}

/** The new files, by their paths in data. */
const files = new Map()
if (latest) {
  const bytes = await get(`https://raw.githubusercontent.com/${repository}/${commit}/src/data/gamemaster.json`)
  const blob = createHash("sha1").update(`blob ${bytes.length}\0`).update(bytes).digest("hex")
  files.set("gamemaster.json", bytes.toString("utf8"))
  files.set("SOURCE.json", JSON.stringify({ repository, commit, blob }) + "\n")
}
await Promise.all([
  ...inputs.flatMap(([cup, cp]) => [
    pvpoke(`rankings/${cup}/overall/rankings-${cp}.json`).then((list) =>
      files.set(`official/rankings/${cup}-${cp}.json`, lines(list.map(trim)))),
    pvpoke(`overrides/${cup}/${cp}.json`).then((list) => files.set(`official/overrides/${cup}-${cp}.json`, lines(list))),
  ]),
  Promise.all(leagues.map(async ({ page, ...league }) => {
    const bytes = await get(`https://pvprank.win/data/main/${page}/overall/rankings-${league.cp}.json`)
    return {
      ...league,
      source: `https://pvprank.win/rankings/${page}`,
      sha256: createHash("sha256").update(bytes).digest("hex"),
      top: JSON.parse(bytes.toString("utf8")).slice(0, 100).map((entry) => entry.speciesId),
    }
  })).then((list) => files.set("official/leagues.json", lines(list))),
])
// The league lists must come from the same data as the other files.
if (latest) assert.equal(await dataCommit(), commit, "PvPRank changed its data during the download. Try again.")

let changed = 0
for (const [path, text] of files) {
  const file = new URL(path, root)
  if (await readFile(file, "utf8").catch(() => "") === text) continue
  changed++
  console.log(`${check ? "Different" : "Updated"} ${path}`)
  if (check) continue
  await mkdir(new URL(".", file), { recursive: true })
  await writeFile(file, text)
}
console.log(`${files.size} files, ${changed} different.`)
if (check && changed) process.exitCode = 1
