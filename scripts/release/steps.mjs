// The decisions of scripts/release.mjs. `io` does all external work, so the test can use local fixtures.
import assert from "node:assert/strict"
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  checksumFile, checkPlatform, ciPlatforms, macPlatform, packageNames, packagesOf, readManifest, releaseFiles, sha256
} from "./packages.mjs"

export const repository = "HYRMedia-LLC/pvprank-studio"
const site = "https://studio.pvprank.win"
const api = "repos/" + repository
const app = "PvPRank Studio.app"
// The packages do not contain the site screenshots. A commit that changes only these files needs no new packages.
const outsidePackages = "site/public/screens/"
const short = commit => commit.slice(0, 7)
// GitHub gives 422 for the files of an unknown commit, and 404 for its contents.
const unknownCommit = /HTTP 4(04|22)/
const notPushed = commit => `GitHub does not have commit ${short(commit)}. Push it first.`

/** A result that must not become a release. The script stops and does not try to repair it. */
export class Refusal extends Error {}
const refuse = message => { throw new Refusal(message) }
/** The reason that a check fails, or null. */
const reason = check => {
  try { check(); return null } catch (/** @type {any} */ error) { return error.code === "ENOENT" ? "Not present: " + error.path : error.message.split("\n")[0] }
}

/** Reads each fact again when a step needs it. Only the files of a commit are kept, because they cannot change. */
export function createRelease(io) {
  const version = JSON.parse(readFileSync(join(io.root, "package.json"), "utf8")).version
  const tag = "v" + version
  const dir = join(io.root, "dist", tag)
  const recordFile = join(dir, "sources.json")
  const text = async args => (await io.gh(args)).toString("utf8")
  const json = async args => JSON.parse(await text(args))
  const orNull = async (request, absent) => {
    try { return await request } catch (/** @type {any} */ error) {
      if (absent.test(String(error.stderr ?? ""))) return null
      throw error
    }
  }
  const trees = new Map()
  const tree = commit => {
    if (!trees.has(commit)) trees.set(commit, (async () => {
      const found = await orNull(json(["api", `${api}/git/trees/${commit}?recursive=1`]), unknownCommit)
      if (!found) refuse(notPushed(commit))
      assert(!found.truncated, "GitHub sent an incomplete file list.")
      return new Map(found.tree.filter(file => file.type !== "tree").map(file => [file.path, file.sha]))
    })())
    return trees.get(commit)
  }
  /** The paths that differ between two commits. */
  const changedPaths = async (one, two) => {
    if (one === two) return []
    const [a, b] = await Promise.all([tree(one), tree(two)])
    return [...new Set([...a.keys(), ...b.keys()])].filter(path => a.get(path) !== b.get(path))
  }
  const samePackages = async (one, two) => (await changedPaths(one, two)).every(path => path.startsWith(outsidePackages))

  const tagCommit = async () => {
    const ref = await orNull(json(["api", `${api}/git/ref/tags/${tag}`]), /HTTP 404/)
    if (!ref || ref.object.type === "commit") return ref?.object.sha ?? null
    return (await json(["api", `${api}/git/tags/${ref.object.sha}`])).object.sha
  }
  const publicRelease = () => orNull(
    json(["release", "view", tag, "--repo", repository, "--json", "tagName,targetCommitish,isDraft,isPrerelease,assets"]), /release not found/)
  const asset = name => io.gh(["release", "download", tag, "--repo", repository, "--pattern", name, "--output", "-"])
  const publicHex = () => readFileSync(join(io.root, "crates/desktop/update-key.hex"), "utf8")
  // Before 1.0, each release is a development build.
  const prerelease = version.startsWith("0.") || version.includes("-")

  /** The files that repeat the version must agree with it in the release commit. */
  async function checkVersion(commit) {
    const file = async path =>
      await orNull(text(["api", "-H", "Accept: application/vnd.github.raw", `${api}/contents/${path}?ref=${commit}`]), unknownCommit) ?? refuse(notPushed(commit))
    const [pkg = "", lock = "", cargo = "", cargoLock = "", readme = "", projects = ""] = await Promise.all(
      ["package.json", "package-lock.json", "Cargo.toml", "Cargo.lock", "README.md", "PROJECTS.md"].map(file))
    const npmLock = JSON.parse(lock)
    const found = {
      "package.json": JSON.parse(pkg).version,
      "package-lock.json": npmLock.version === npmLock.packages[""].version ? npmLock.version : "two versions",
      "Cargo.toml": cargo.match(/\[workspace\.package\][^[]*?\nversion = "([^"]+)"/)?.[1],
      "Cargo.lock": cargoLock.match(/name = "studio-desktop"\nversion = "([^"]+)"/)?.[1],
      "README.md": readme.match(/^Version (\S+) is /m)?.[1],
      "PROJECTS.md": projects.match(/^# Projects in Studio (\S+)$/m)?.[1]
    }
    const other = Object.entries(found).filter(([, value]) => value !== version)
    if (other.length) refuse(`The release is ${version}, but commit ${short(commit)} has ${other.map(([name, value]) => `${value} in ${name}`).join(", ")}.`)
  }

  /** Compares the GitHub release with the tag, the commit and the signed list. Gives the checksums of its packages. */
  async function checkPublished(release, commit) {
    if (release.targetCommitish !== commit) refuse(`Release ${tag} is for ${release.targetCommitish}, and not for commit ${commit}.`)
    if (release.isPrerelease !== prerelease) refuse(`Release ${tag} has the wrong prerelease setting.`)
    const names = release.assets.map(file => file.name)
    const absent = releaseFiles(version).filter(name => !names.includes(name))
    const extra = names.filter(name => !releaseFiles(version).includes(name))
    if (absent.length || extra.length) refuse(`Release ${tag} has the wrong files. Absent: ${absent.join(", ") || "none"}. Unknown: ${extra.join(", ") || "none"}.`)
    const [manifest, signature] = await Promise.all([asset("SHA256SUMS"), asset("SHA256SUMS.sig")])
    let hashes = {}
    const problem = reason(() => { hashes = readManifest({ manifest, signature, publicHex: publicHex(), version }) })
    if (problem) refuse(`Release ${tag}: ${problem}`)
    const all = { ...hashes, SHA256SUMS: sha256(manifest), "SHA256SUMS.sig": sha256(signature) }
    for (const file of release.assets) {
      if (file.state !== "uploaded" || file.digest !== "sha256:" + all[file.name]) refuse(`Release ${tag} has a different file: ${file.name}.`)
    }
    return all.SHA256SUMS
  }

  const record = () => existsSync(recordFile) ? JSON.parse(readFileSync(recordFile, "utf8")) : {}
  const remember = change => writeFileSync(recordFile, JSON.stringify({ ...record(), ...change }, null, 2) + "\n")
  /** Why the local packages of a platform cannot go into this release, or null. */
  async function platformProblem(platform, commit) {
    const problem = reason(() => checkPlatform(dir, version, platform))
    if (problem) return problem
    const from = record()[platform]
    if (!from) return `Nothing shows which commit made the ${platform} packages.`
    if (JSON.stringify(from.packages) !== JSON.stringify(checkPlatform(dir, version, platform))) return `The ${platform} packages changed after their check.`
    return await samePackages(from.commit, commit) ? null : `The ${platform} packages are from commit ${short(from.commit)}, which has other files.`
  }
  const localManifest = () => {
    const manifest = readFileSync(join(dir, "SHA256SUMS"))
    const hashes = readManifest({ manifest, signature: readFileSync(join(dir, "SHA256SUMS.sig")), publicHex: publicHex(), version })
    for (const [name, hash] of Object.entries(hashes)) {
      assert.equal(sha256(readFileSync(join(dir, name))), hash, "The signed list has another checksum for " + name)
    }
    return sha256(manifest)
  }
  async function findRun(commit) {
    const { workflow_runs: runs } = await json(["api",
      `${api}/actions/workflows/binaries.yml/runs?branch=release/${tag}&status=success&per_page=20`])
    for (const run of runs) {
      if (run.conclusion === "success" && await samePackages(run.head_sha, commit)) return run
    }
    return null
  }
  async function probeSite(count = 10) {
    const get = async path => { const page = await io.fetch(site + path); return page.status === 200 ? page.text : "" }
    const homes = await Promise.all(Array.from({ length: count }, () => get("/")))
    const current = homes.filter(html => html.includes(tag + " · Development build")).length
    const [download = "", install = ""] = await Promise.all([get("/download"), get("/docs/install")])
    const links = [...new Set([...download.matchAll(/\/releases\/download\/([^"]+)"/g)].map(match => match[1]))].sort()
    const wanted = releaseFiles(version).map(name => tag + "/" + name).sort()
    return { count, current, pages: JSON.stringify(links) === JSON.stringify(wanted) && install.includes("Studio " + version) }
  }

  /** @typedef {{ file: string, args: string[], show?: string, quiet?: boolean, hint?: string, env?: Record<string, string>, expect?: RegExp, github?: boolean }} Command */
  /** @typedef {{ title: string, run: () => unknown }} Check */
  /** @returns {Command} */
  const command = (file, args, more = {}) => ({ file, args, ...more })
  /** @returns {Check} */
  const check = (title, run) => ({ title, run })
  const download = join(dir, "ci")
  const unpacked = join(dir, "check")

  /**
   * `state` reads the result of a step. `actions` gives the commands and the checks that make the result.
   * @type {{ name: string, title: string, checkout?: boolean, flag?: string, repeat?: boolean, env?: Record<string, string>,
   *   state: (now: any) => Promise<{ done: boolean, detail: string, run?: any }>,
   *   actions: (now: any, state: any, options: { notes?: string | undefined }) => (Command | Check)[] }[]}
   */
  const steps = [
    {
      name: "collect", title: "Collect the CI packages",
      async state({ commit, published }) {
        const run = await findRun(commit)
        const from = run ? `CI run ${run.id} has the same source.` : "No successful CI run has the source of this commit."
        if (published) return { done: true, detail: "The packages are public. " + from }
        for (const platform of ciPlatforms) {
          const problem = await platformProblem(platform, commit)
          if (problem) return { done: false, detail: problem + " " + from, run }
        }
        return { done: true, detail: `6 packages agree with their checksums and with commit ${short(commit)}.` }
      },
      actions(_, { run }) {
        if (!run) refuse(`No successful Native binaries run has the source of this commit. Push release/${tag} and wait for the run.`)
        return [
          check("Empty " + download, () => { rmSync(download, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }) }),
          command("gh", ["run", "download", String(run.id), "--repo", repository, "--dir", download, "--pattern", "pvprank-studio-*"]),
          check("Check the packages and copy them to dist/" + tag, () => {
            for (const platform of ciPlatforms) {
              const from = join(download, "pvprank-studio-" + platform)
              const packages = checkPlatform(from, version, platform)
              for (const name of [...packagesOf(version, platform), checksumFile(version, platform)]) copyFileSync(join(from, name), join(dir, name))
              remember({ [platform]: { commit: run.head_sha, run: run.id, packages } })
            }
            rmSync(download, { recursive: true })
          })
        ]
      }
    },
    {
      name: "macos", title: "Build, sign and notarize the macOS packages", checkout: true,
      async state({ commit, published }) {
        if (published) return { done: true, detail: "The packages are public." }
        const problem = await platformProblem(macPlatform, commit)
        return { done: !problem, detail: problem ?? `2 packages agree with their checksums and with commit ${short(commit)}.` }
      },
      env: { APPLE_SIGN_IDENTITY: "the Developer ID Application identity", ASC_PROFILE: "the App Store Connect profile for the notarization" },
      actions({ head }) {
        return [
          command("asc", ["--profile", io.env.ASC_PROFILE, "auth", "status", "--validate"], {
            show: 'asc --profile "$ASC_PROFILE" auth status --validate', quiet: true,
            hint: "The notarization profile is not available. After an update of asc, macOS asks for the keychain again: "
              + "run `asc auth status --validate` in Terminal and select Always Allow."
          }),
          command("scripts/package-macos.sh", []),
          check("Record the commit of the macOS packages", () =>
            remember({ [macPlatform]: { commit: head, packages: checkPlatform(dir, version, macPlatform) } }))
        ]
      }
    },
    {
      name: "sign", title: "Sign the checksums",
      async state({ published }) {
        if (published) return { done: true, detail: "The public list has a correct signature." }
        const problem = reason(localManifest)
        return { done: !problem, detail: problem ?? "The signature agrees with the public key and the 8 packages." }
      },
      actions: () => [command("node", ["scripts/sign-release.mjs"])]
    },
    {
      name: "verify", title: "Verify each package and signature", checkout: true,
      async state({ published }) {
        if (published) return { done: true, detail: "The 10 public files agree with the signed list." }
        const problem = reason(() => assert.equal(record().verified, localManifest(), "The packages of this list are not verified."))
        return { done: !problem, detail: problem ?? "The macOS checks and the updater test passed for this list." }
      },
      actions() {
        const [cli = "", desktop = ""] = packagesOf(version, macPlatform)
        const path = join(unpacked, app)
        return [
          check("Empty " + unpacked, () => rmSync(unpacked, { recursive: true, force: true })),
          command("ditto", ["-x", "-k", join(dir, desktop), unpacked]),
          command("ditto", ["-x", "-k", join(dir, cli), join(unpacked, "cli")]),
          command("codesign", ["--verify", "--strict", "--deep", path]),
          command("codesign", ["--verify", "--strict", join(unpacked, "cli/pvprank-studio")]),
          command("xcrun", ["stapler", "validate", path]),
          command("spctl", ["--assess", "--type", "execute", path]),
          command("node", ["scripts/test-package.mjs", path, join(unpacked, "cli/pvprank-studio")]),
          // Cargo passes when no test has the name. Read the count.
          command("cargo", ["test", "--locked", "--release", "-p", "studio-desktop", "verify_macos_release", "--", "--ignored"],
            { env: { STUDIO_UPDATE_DIR: dir }, expect: /test result: ok\. 1 passed/ }),
          check("Record the verified list", () => { rmSync(unpacked, { recursive: true, force: true }); remember({ verified: localManifest() }) })
        ]
      }
    },
    {
      name: "publish", title: "Publish the GitHub release", flag: "--publish", checkout: true,
      async state({ release, published }) {
        if (published) return { done: true, detail: `${tag} is public with 10 correct files.` }
        return { done: false, detail: release ? "The release is a draft." : "There is no release." }
      },
      actions({ commit, release }, _, { notes }) {
        const files = releaseFiles(version).map(name => join(dir, name))
        const edit = ["release", "edit", tag, "--repo", repository]
        const about = ["--title", "Studio " + version, "--notes-file", notes ?? "<notes file>", "--target", commit, "--prerelease=" + prerelease]
        return [
          check("Check the release notes and the commit", async () => {
            if (!notes) return refuse("Pass the release notes with --notes <file>. Use the text of the previous release as the model.")
            checkNotes(readFileSync(notes, "utf8"))
            const { status } = await json(["api", `${api}/compare/${commit}...main`])
            if (!["ahead", "identical"].includes(status)) refuse(`Commit ${short(commit)} is not on main. Merge the release pull request and update the checkout.`)
          }),
          // A draft has no tag, so a stop before the last command leaves nothing public.
          ...(release
            ? [command("gh", [...edit, ...about]), command("gh", ["release", "upload", tag, ...files, "--repo", repository, "--clobber"])]
            : [command("gh", ["release", "create", tag, ...files, "--repo", repository, "--draft", ...about])]),
          check("Compare the uploaded files with the signed list", async () => {
            const uploaded = await checkPublished(await publicRelease(), commit)
            if (uploaded !== localManifest()) refuse("The draft has another list than dist/" + tag + ".")
          }),
          command("gh", [...edit, "--draft=false"])
        ]
      }
    },
    {
      name: "deploy", title: "Deploy the site", flag: "--deploy", checkout: true,
      async state() {
        const { count, current } = await probeSite()
        return { done: current > 0, detail: `${current} of ${count} requests gave the site of ${tag}.` }
      },
      actions: () => [command("npm", ["run", "site:deploy"], { github: true })]
    },
    {
      name: "live", title: "Check the live site", repeat: true,
      async state() {
        const { count, current, pages } = await probeSite()
        return {
          done: current === count && pages,
          detail: `${current} of ${count} requests gave the site of ${tag}. The download and installation pages are ${pages ? "correct" : "not correct"}.`
        }
      },
      actions: () => [
        check("Wait until all servers give the new site", async () => {
          for (let turn = 0; turn < 40; turn++) {
            const { count, current, pages } = await probeSite(30)
            if (current === count && pages) return
            await io.sleep(10_000)
          }
          refuse("Some servers still give the old site.")
        }),
        command("node", ["site/check.mjs", "--live", "--release"], { github: true })
      ]
    }
  ]

  /** Each download link must be a file of this release, and each package must have a link. */
  function checkNotes(notes) {
    const links = [...notes.matchAll(/\/releases\/download\/([^/)\s]+)\/([^)\s]+)/g)]
    const wrong = links.filter(([, link = "", name = ""]) => link !== tag || !releaseFiles(version).includes(name)).map(([link]) => link)
    if (wrong.length) refuse("The release notes link to other files: " + wrong.join(", "))
    const absent = packageNames(version).filter(name => !links.some(([, , link]) => link === name))
    if (absent.length) refuse("The release notes have no link for " + absent.join(", "))
  }

  const checkoutCommit = async () => (await io.git(["rev-parse", "HEAD"])).trim()

  async function facts() {
    const head = await checkoutCommit()
    const [tagged, release] = await Promise.all([tagCommit(), publicRelease()])
    const commit = tagged ?? head
    await checkVersion(commit)
    if (release && !release.isDraft && !tagged) refuse(`Release ${tag} is public, but the tag does not exist.`)
    const published = release && !release.isDraft ? await checkPublished(release, commit) : null
    if (published && existsSync(join(dir, "SHA256SUMS")) && sha256(readFileSync(join(dir, "SHA256SUMS"))) !== published) {
      refuse(`dist/${tag} has other packages than the public release ${tag}. Change the version for a new release.`)
    }
    return { head, commit, tagged, release, published }
  }

  /** Why a step that uses the checkout cannot start, or null. */
  async function checkoutProblem({ head, commit }) {
    if ((await io.git(["status", "--porcelain"])).trim()) return "The checkout has changes that are not in a commit."
    const changed = await changedPaths(head, commit)
    return changed.length ? `The checkout has other files than ${tag} (${changed.length} files). Check out ${short(commit)}, or change the version for a new release.` : null
  }

  async function status() {
    const now = await facts()
    // A step can be done only after the steps before it. The site is the exception, because each request shows its version.
    const states = await Promise.all(steps.map(async step => ({ step, ...await step.state(now) })))
    const note = await checkoutProblem(now).catch(error => {
      if (error instanceof Refusal) return error.message
      throw error
    })
    return { version, tag, now, states, note }
  }

  const quote = arg => /^[\w@%+=:,./-]+$/.test(arg) ? arg : "'" + arg.replaceAll("'", "'\\''") + "'"
  /** @param {Command} action */
  const shown = ({ file, args, show, env, github }) => show ?? [
    ...(github ? ["GITHUB_TOKEN=$(gh auth token)"] : []),
    ...Object.entries(env ?? {}).map(([name, value]) => name + "=" + quote(value)), ...[file, ...args].map(quote)
  ].join(" ")

  /** @param {Command | Check} action */
  const line = action => "run" in action ? "  # " + action.title : "  $ " + shown(action)

  /** @param {Command | Check} action */
  async function execute(action) {
    io.log(line(action))
    if ("run" in action) return action.run()
    /** @type {Record<string, string>} */
    const env = { ...action.env }
    if (action.github) env.GITHUB_TOKEN = io.env.GITHUB_TOKEN || (await text(["auth", "token"])).trim()
    const { code, output } = await io.run(action.file, action.args, { env, quiet: action.quiet })
    if (code !== 0) refuse(action.hint ?? `${action.file} stopped with exit code ${code}.`)
    if (action.expect && !action.expect.test(output)) refuse(`${action.file} did not give the expected result.`)
  }

  /** Does each step that is not done. Gives the name of the step that needs a flag, or null. */
  async function run(/** @type {{ flags?: string[], notes?: string | undefined, dryRun?: boolean | undefined }} */ { flags = [], notes, dryRun = false } = {}) {
    const start = await facts()
    // The steps before a move checked the packages against another commit.
    const checkMove = head => {
      if (head !== start.head) refuse(`The checkout moved from ${short(start.head)} to ${short(head)} during the release. Run the script again to check each step for one commit.`)
    }
    // The version is already public. Other files need a new version.
    const other = start.tagged ? await checkoutProblem(start) : null
    if (other && !dryRun) refuse(other)
    if (other) io.log("Note: " + other)
    for (const step of steps) {
      let now = await facts()
      checkMove(now.head)
      const before = await step.state(now)
      if (before.done && !(step.repeat && !dryRun)) {
        io.log(`done     ${step.name}: ${before.detail}`)
        continue
      }
      const blocked = step.flag && !flags.includes(step.flag)
      io.log(`${blocked ? "needs " + step.flag : dryRun ? "would do" : "start   "} ${step.name}: ${step.title}. ${before.detail}`)
      if (dryRun) {
        for (const action of step.actions(now, before, { notes })) io.log(line(action))
        continue
      }
      if (blocked) return step.name
      const absent = Object.entries(step.env ?? {}).filter(([name]) => !io.env[name])
      if (absent.length) refuse(absent.map(([name, use]) => `Set ${name} to ${use}.`).join(" "))
      const problem = step.checkout ? await checkoutProblem(now) : null
      if (problem) refuse(problem)
      for (const action of step.actions(now, before, { notes })) {
        checkMove(await checkoutCommit())
        await execute(action)
      }
      now = await facts()
      checkMove(now.head)
      const after = await step.state(now)
      if (!after.done) refuse(`Step ${step.name} did not give the expected result. ${after.detail}`)
      io.log(`done     ${step.name}: ${after.detail}`)
    }
    return null
  }

  return { status, run }
}
