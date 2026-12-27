// Tests the decisions of the release script with local files. It uses no network, and nothing leaves this computer.
import assert from "node:assert/strict"
import { generateKeyPairSync, sign } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, dirname, join } from "node:path"
import { test } from "node:test"
import {
  checksumFile, checkPlatform, ciPlatforms, macPlatform, manifestText, packageNames, packagesOf, platforms, releaseFiles, sha256
} from "./packages.mjs"
import { createRelease, Refusal } from "./steps.mjs"

const version = "0.9.1", tag = "v0.9.1"
const branch = "a".repeat(40), merged = "b".repeat(40), screens = "c".repeat(40), other = "d".repeat(40)
const source = { "Cargo.toml": "1", "site/public/screens/dark.png": "1" }
const trees = {
  [branch]: source, [merged]: source,
  [screens]: { ...source, "site/public/screens/dark.png": "2" }, [other]: { ...source, "Cargo.toml": "2" }
}
const { privateKey, publicKey } = generateKeyPairSync("ed25519")
const publicHex = Buffer.from(publicKey.export({ format: "jwk" }).x ?? "", "base64url").toString("hex")
const notes = tag => packageNames(version).map(name => `[Get it](https://github.com/o/r/releases/download/${tag}/${name})`).join("\n")

/** A computer, a GitHub repository and a site in memory. The commands change them as the real commands do. */
function world(t, change = {}) {
  const root = mkdtempSync(join(tmpdir(), "studio-release-"))
  t.after(() => rmSync(root, { recursive: true }))
  const put = (path, data) => { mkdirSync(dirname(join(root, path)), { recursive: true }); writeFileSync(join(root, path), data) }
  const dir = join(root, "dist", tag)
  /** @type {Record<string, any>} */
  const w = {
    root, dir, put, commands: [], log: [], head: branch, main: [merged], dirty: "", tagCommit: null, site: "v0.9.0", stopAt: null, moveAt: null,
    runs: [{ id: 7, head_sha: branch, conclusion: "success" }], release: null, files: {}, corrupt: null, authCode: 0,
    versions: { cargo: version }, env: { APPLE_SIGN_IDENTITY: "identity", ASC_PROFILE: "private-profile" }, ...change
  }
  put("package.json", JSON.stringify({ version }))
  put("crates/desktop/update-key.hex", publicHex + "\n")
  put("notes.md", notes(tag))
  const build = (folder, platform) => {
    mkdirSync(folder, { recursive: true })
    const lines = packagesOf(version, platform).map(name => { writeFileSync(join(folder, name), "bytes of " + name); return sha256("bytes of " + name) + "  " + name })
    writeFileSync(join(folder, checksumFile(version, platform)), lines.join("\n") + "\n")
  }
  const contents = {
    "package.json": () => JSON.stringify({ version }),
    "package-lock.json": () => JSON.stringify({ version, packages: { "": { version } } }),
    "Cargo.toml": () => `[workspace]\n\n[workspace.package]\nedition = "2024"\nversion = "${w.versions.cargo}"\n`,
    "Cargo.lock": () => `[[package]]\nname = "studio-desktop"\nversion = "${version}"\n`,
    "README.md": () => `# Studio\n\nVersion ${version} is a development build.\n`,
    "PROJECTS.md": () => `# Projects in Studio ${version}\n`
  }
  const absent = message => Object.assign(new Error(message), { stderr: Buffer.from(message) })
  const upload = paths => { for (const path of paths) w.files[basename(path)] = basename(path) === w.corrupt ? Buffer.from("damaged") : readFileSync(path) }
  const api = path => {
    if (path.includes("/git/ref/tags/")) { if (!w.tagCommit) throw absent("gh: Not Found (HTTP 404)"); return { object: { type: "commit", sha: w.tagCommit } } }
    if (path.includes("/runs?")) { assert(path.includes("branch=release/" + tag)); return { workflow_runs: w.runs } }
    if (path.includes("/compare/")) return { status: w.main.includes(path.match(/compare\/(\w+)/)?.[1] ?? "") ? "ahead" : "diverged" }
    const found = trees[path.match(/git\/trees\/(\w+)/)?.[1] ?? ""]
    if (!found) throw absent("gh: Invalid object requested. (HTTP 422)")
    return { truncated: false, tree: Object.entries(found).map(([path, sha]) => ({ path, sha, type: "blob" })) }
  }
  const io = {
    root, env: w.env, log: line => w.log.push(line), sleep: async () => {},
    git: async args => args[0] === "status" ? w.dirty : w.head + "\n",
    gh: async args => {
      const file = args.at(-1).match(/\/contents\/([^?]+)/)?.[1]
      if (file) {
        if (!trees[args.at(-1).split("?ref=")[1]]) throw absent("gh: No commit found for the ref (HTTP 404)")
        return Buffer.from(contents[file]())
      }
      if (args[0] === "api") return Buffer.from(JSON.stringify(api(args[1])))
      if (args[0] === "auth") return Buffer.from("secret-token\n")
      if (!w.release) throw absent("release not found")
      if (args[1] === "download") return w.files[args[args.indexOf("--pattern") + 1]]
      const assets = Object.entries(w.files).map(([name, bytes]) => ({ name, state: "uploaded", digest: "sha256:" + sha256(bytes) }))
      return Buffer.from(JSON.stringify({ tagName: tag, ...w.release, assets }))
    },
    fetch: async url => {
      const links = releaseFiles(version).map(name => `<a href="https://github.com/o/r/releases/download/${w.site}/${name}">`).join("")
      return { status: 200, text: `${w.site} · Development build ${links} Studio ${w.site.slice(1)} is a development build` }
    },
    run: async (file, args, { env }) => {
      const line = [file, ...args].join(" ")
      w.commands.push(line)
      if (w.stopAt && line.includes(w.stopAt)) return { code: 1, output: "" }
      if (w.moveAt && line.includes(w.moveAt)) w.head = other
      if (line.startsWith("gh run download")) for (const p of ciPlatforms) build(join(args[args.indexOf("--dir") + 1], "pvprank-studio-" + p), p)
      if (file === "asc") return { code: w.authCode, output: "" }
      if (file === "scripts/package-macos.sh") build(dir, macPlatform)
      if (line === "node scripts/sign-release.mjs") {
        const list = Buffer.from(manifestText(Object.assign({}, ...Object.keys(platforms).map(p => checkPlatform(dir, version, p)))))
        writeFileSync(join(dir, "SHA256SUMS"), list)
        writeFileSync(join(dir, "SHA256SUMS.sig"), sign(null, list, privateKey))
      }
      if (line.startsWith("gh release create") || line.startsWith("gh release upload")) upload(args.filter(arg => arg.startsWith(dir)))
      if (line.startsWith("gh release create")) {
        assert(args.includes("--draft"))
        w.release = { isDraft: true, isPrerelease: args.includes("--prerelease=true"), targetCommitish: args[args.indexOf("--target") + 1] }
      }
      if (line.endsWith("--draft=false")) { w.release.isDraft = false; w.tagCommit = w.release.targetCommitish }
      if (line === "npm run site:deploy") { assert.equal(env.GITHUB_TOKEN, "secret-token"); w.site = tag }
      return { code: 0, output: file === "cargo" ? "test result: ok. 1 passed; 0 failed" : "" }
    }
  }
  const all = { flags: ["--publish", "--deploy"], notes: join(root, "notes.md") }
  Object.assign(w, {
    run: options => createRelease(io).run(options),
    all: () => createRelease(io).run(all),
    status: async () => Object.fromEntries((await createRelease(io).status()).states.map(({ step, done }) => [step.name, done]))
  })
  return w
}
const count = (w, text) => w.commands.filter(line => line.includes(text)).length
const refused = (work, pattern) => assert.rejects(work, error => error instanceof Refusal && pattern.test(error.message))

test("a release stops before each public step and continues after the merge", async t => {
  const w = world(t)
  assert.equal(await w.run(), "publish")
  assert.equal(count(w, "gh release"), 0)
  assert.deepEqual(await w.status(), { collect: true, macos: true, sign: true, verify: true, publish: false, deploy: false, live: false })
  await refused(w.run({ flags: ["--publish"], notes: join(w.root, "notes.md") }), /not on main/)
  // The squashed commit on main has the same files, so the packages stay valid.
  w.head = merged
  assert.equal(await w.run({ flags: ["--publish"], notes: join(w.root, "notes.md") }), "deploy")
  assert.equal(w.tagCommit, merged)
  assert.equal(count(w, "site:deploy"), 0)
  assert.equal(await w.run({ flags: ["--deploy"] }), null)
  for (const once of ["run download", "package-macos", "sign-release", "release create", "site:deploy", "check.mjs --live"]) assert.equal(count(w, once), 1, once)
  assert(Object.values(await w.status()).every(Boolean))
})

test("a second run continues after a stop at each command", async t => {
  for (const stopAt of ["run download", "package-macos", "sign-release", "stapler", "cargo test", "release create", "--draft=false", "site:deploy", "check.mjs --live"]) {
    const w = world(t, { head: merged, stopAt })
    await refused(w.all(), /exit code 1/)
    const before = [...w.commands]
    w.stopAt = null
    assert.equal(await w.all(), null, stopAt)
    for (const line of before.slice(0, -1).filter(line => /run download|package-macos|sign-release|release create/.test(line))) {
      assert.equal(w.commands.filter(other => other === line).length, 1, `${stopAt} repeats ${line}`)
    }
  }
})

test("status and a dry run change nothing", async t => {
  const w = world(t)
  await w.status()
  await w.run({ dryRun: true })
  assert.deepEqual(w.commands, [])
  assert.throws(() => readFileSync(join(w.dir, "sources.json")), /ENOENT/)
  const text = w.log.join("\n")
  for (const part of ["gh run download 7", "scripts/package-macos.sh", "needs --publish publish", "needs --deploy deploy"]) assert(text.includes(part), part)
  assert(!text.includes("private-profile") && !text.includes("secret-token"))
})

test("a missing signing setting stops the macOS build", async t => {
  const w = world(t, { env: { ASC_PROFILE: "private-profile" } })
  await refused(w.run(), /^Set APPLE_SIGN_IDENTITY to the Developer ID Application identity\.$/)
  assert.equal(count(w, "package-macos"), 0)
  await refused(world(t, { authCode: 3 }).run(), /Always Allow/)
})

test("the version, the tag, the commit and the packages must agree", async t => {
  await refused(world(t, { versions: { cargo: "0.9.0" } }).run(), /0\.9\.0 in Cargo\.toml/)
  await refused(world(t, { runs: [{ id: 8, head_sha: other, conclusion: "success" }] }).run(), /No successful Native binaries run/)
  await refused(world(t, { dirty: " M Cargo.toml\n" }).run(), /not in a commit/)
  await refused(world(t, { head: "e".repeat(40) }).run(), /Push it first/)
  // The screenshots of the site are not in the packages.
  assert.equal(await world(t, { head: screens }).run(), "publish")

  const w = world(t)
  await w.run()
  const name = packageNames(version)[0] ?? ""
  writeFileSync(join(w.dir, name), "changed")
  assert.deepEqual(await w.status(), { collect: false, macos: true, sign: false, verify: false, publish: false, deploy: false, live: false })
  // Packages of another commit are not the packages of this release.
  const moved = world(t)
  await moved.run()
  moved.head = other
  assert.equal((await moved.status()).macos, false)
  await refused(moved.run(), /No successful Native binaries run/)
})

test("a checkout that moves to another commit during a run stops the release", async t => {
  for (const moveAt of ["cargo test", "run download", "package-macos", "sign-release", "release create"]) {
    const w = world(t, { head: merged, main: [merged, other], moveAt })
    await refused(w.all(), /The checkout moved from b{7} to d{7}/)
    assert.equal(w.tagCommit, null, moveAt)
    assert.notEqual(w.release?.isDraft, false, moveAt)
  }
  // The files of two commits can be in packages that the build made during the move.
  const w = world(t, { head: merged, moveAt: "package-macos" })
  await refused(w.run(), /The checkout moved/)
  Object.assign(w, { head: merged, moveAt: null })
  assert.equal((await w.status()).macos, false)
  assert.equal(await w.run(), "publish")
  assert.equal(count(w, "package-macos"), 2)
})

test("a damaged upload does not become public", async t => {
  const w = world(t, { head: merged, corrupt: packageNames(version)[3] ?? "" })
  await refused(w.all(), /different file/)
  assert.equal(w.release?.isDraft, true)
  w.corrupt = null
  assert.equal(await w.all(), null)
  assert.equal(count(w, "release upload"), 1)
})

test("a public release that does not agree stops the script", async t => {
  const w = world(t, { head: merged })
  await w.all()
  const list = w.files["SHA256SUMS"]
  w.files["SHA256SUMS"] = Buffer.from(String(list).replace(/^./, "0"))
  await refused(w.status(), /signature/)
  w.files["SHA256SUMS"] = list
  w.tagCommit = other
  await refused(w.status(), /is for b+, and not for commit d+/)
  w.tagCommit = merged
  w.head = other
  await refused(w.run(), /change the version for a new release/)
  // Status also works in a checkout whose commit is not on GitHub.
  w.head = "e".repeat(40)
  assert((await w.status()).live)
  await refused(w.run(), /Push it first/)
  w.head = merged
  writeFileSync(join(w.dir, "SHA256SUMS"), "another list")
  await refused(w.status(), /other packages than the public release/)
})

test("the release notes must link to the packages of this version", async t => {
  const w = world(t, { head: merged })
  await refused(w.run({ flags: ["--publish"] }), /--notes/)
  w.put("notes.md", notes("v0.9.0"))
  await refused(w.all(), /link to other files/)
  w.put("notes.md", "No links")
  await refused(w.all(), /no link for/)
  assert.equal(w.release, null)
})
