import assert from "node:assert/strict"
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { chromium } from "playwright"
import { unstable_startWorker } from "wrangler"
import pkg from "../package.json" with { type: "json" }
import { guides } from "./content/guides.ts"
import results from "./results.json" with { type: "json" }

const live = process.argv.includes("--live")
const proof = join(process.env.STUDIO_PROOF || ".proof", live ? "live" : "web")
mkdirSync(proof, { recursive: true })
const version = "v" + pkg.version
const origin = "https://studio.pvprank.win"
const file = name => join(proof, name)
const errors = []
const visited = new Set()
const links = new Set()
const downloads = new Set()
const worker = live ? null : await unstable_startWorker({
  config: "wrangler.jsonc",
  dev: { server: { hostname: "127.0.0.1", port: 0 }, inspector: false, remote: false, persist: false }
})
let browser
let context
try {
  const baseURL = worker ? (await worker.url).origin : origin
  const home = await fetch(baseURL)
  assert.equal(home.status, 200)
  const html = await home.text()
  assert(html.includes("PvPRank Studio") && html.includes(version + " · Development build"))
  if (!live) assert.equal(html, readFileSync("dist/site/index.html", "utf8"))
  console.log("Ready:", baseURL, version)
  browser = await chromium.launch()
  context = await browser.newContext({ baseURL, viewport: { width: 1440, height: 1000 } })
  await context.tracing.start({ screenshots: true, snapshots: true })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  page.on("pageerror", error => errors.push(error.message))
  page.on("response", response => {
    if (response.status() >= 400 && !response.url().endsWith("/missing")) errors.push(response.url())
  })
  const link = name => page.getByRole("link", { name, exact: true })
  const icons = page.locator('link[rel="icon"]')
  const capture = async name => {
    await page.screenshot({ path: file(name + ".png") })
    writeFileSync(file(name + ".yml"), await page.locator("body").ariaSnapshot())
  }
  async function checkPage(path) {
    await page.waitForLoadState("load")
    assert.equal(new URL(page.url()).pathname, path)
    assert.equal(await page.getByRole("heading", { level: 1 }).count(), 1, path)
    assert.equal(await page.locator('link[rel="canonical"]').getAttribute("href"), origin + path)
    assert.deepEqual(await icons.evaluateAll(links => links.map(link => link.getAttribute("href"))),
      ["/favicon.ico", "/favicon.svg"])
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "Page overflows: " + path)
    for (const href of await page.locator("a").evaluateAll(as => as.map(a => a.getAttribute("href")))) {
      if (href.startsWith("/")) links.add(href)
      else if (href.includes("/releases/download/")) downloads.add(href)
      else if (href.startsWith("#")) assert.equal(await page.locator(href).count(), 1)
      else assert.match(href, /^https:\/\/github.com\/HYRMedia-LLC\/pvprank-studio(\/|$)/)
    }
    for (const image of await page.locator("img").all()) {
      await image.evaluate(img => { img.loading = "eager"; return img.decode() })
      assert.notEqual(await image.getAttribute("alt"), null)
    }
    visited.add(path)
  }

  await page.goto("/")
  await checkPage("/")
  const notice = await page.getByRole("contentinfo").getByRole("paragraph").textContent()
  for (const company of ["Niantic", "Scopely", "Nintendo", "Creatures", "GAME FREAK", "The Pokémon Company"]) {
    assert(notice.includes(company), "The notice does not name " + company)
  }
  if (!live) assert(readFileSync("README.md", "utf8").includes(notice), "README.md has a different notice")
  for (const icon of await icons.all()) await icon.evaluate(link => {
    const image = new Image()
    image.src = link.href
    return image.decode()
  })
  await capture("overview")
  assert(await page.getByRole("radio", { name: "Allowed" }).evaluate(el =>
    el.parentElement.getBoundingClientRect().bottom <= innerHeight), "Rule change is below the first screen")
  for (const name of [version + " · Development build", "Download Studio", "Try it in Studio"]) {
    await link(name).click()
    assert.equal(new URL(page.url()).pathname, name === "Try it in Studio" ? "/tutorials/willpower" : "/download")
    await page.goBack()
  }
  for (const state of ["allowed", "banned"]) {
    const label = state === "banned" ? "Banned" : "Allowed"
    await page.getByText(label, { exact: true }).click()
    assert(await page.getByRole("radio", { name: label }).isChecked())
    const table = page.getByRole("table")
    const { count, rows } = results[state]
    assert.equal(await table.count(), 1)
    assert.match(await page.getByRole("status").textContent(), new RegExp(count + " eligible forms"))
    for (const [i, row] of rows.entries()) {
      const cells = await table.getByRole("row").nth(i + 1).locator("th,td").allTextContents()
      const added = state === "allowed" && !results.banned.rows.some(previous => previous.id === row.id)
      assert.deepEqual([cells[0], cells[1], cells.at(-1)],
        [String(row.rank), row.name + (added ? " New" : ""), row.score.toFixed(1)])
    }
    await capture(state)
  }
  await link("Start tutorial").click()
  await checkPage("/tutorials/willpower")
  await capture("willpower")
  await link("Download").click()
  await checkPage("/download")
  await capture("download")
  assert.equal(downloads.size, 10)
  const notes = "https://github.com/HYRMedia-LLC/pvprank-studio/releases/tag/" + version
  assert.equal(await link("Release notes").getAttribute("href"), notes)
  for (const href of downloads) assert(href.includes("/releases/download/" + version + "/"), href)
  if (process.argv.includes("--release")) {
    const headers = { Accept: "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28" }
    if (process.env.GITHUB_TOKEN) headers.Authorization = "Bearer " + process.env.GITHUB_TOKEN
    const response = await fetch("https://api.github.com/repos/HYRMedia-LLC/pvprank-studio/releases/tags/" + version, { headers })
    assert.equal(response.status, 200, "Cannot verify GitHub release " + version)
    const release = await response.json()
    assert.equal(release.html_url, notes)
    for (const href of downloads) assert(release.assets.some(a => a.browser_download_url === href && a.size > 0), href)
  }
  await link("Installation guide").click()
  await checkPage("/docs/install")
  for (const section of ["Docs", "Tutorials"]) {
    await page.getByRole("navigation", { name: "Footer" }).getByRole("link", { name: section }).click()
    await checkPage("/" + section.toLowerCase())
  }
  for (const entry of ["/", "/tutorials"]) {
    await page.goto(entry)
    for (const guide of guides.filter(guide => guide.slug.startsWith("tutorials/"))) {
      await page.getByRole("link", { name: guide.title }).click()
      assert.equal(new URL(page.url()).pathname, "/" + guide.slug)
      await page.goBack()
    }
  }
  await page.setViewportSize({ width: 320, height: 640 })
  await page.goto("/")
  await checkPage("/")
  const brand = page.locator("header .brand")
  assert(await brand.evaluate(el => el.offsetHeight < 2 * parseFloat(getComputedStyle(el).lineHeight)), "Brand wraps on a narrow phone")
  const banned = page.getByRole("radio", { name: "Banned" })
  await banned.focus()
  await page.keyboard.press("ArrowRight")
  assert(await page.getByRole("radio", { name: "Allowed" }).isChecked())
  const added = results.allowed.rows.filter(row => !results.banned.rows.some(previous => previous.id === row.id))
  assert.equal(added.length, 2)
  for (const row of added) assert((await page.getByRole("status").textContent()).includes(`${row.name} at rank ${row.rank}`))
  await checkPage("/")
  await page.setViewportSize({ width: 390, height: 844 })
  await page.emulateMedia({ colorScheme: "dark" })
  await page.goto("/")
  await checkPage("/")
  const types = page.locator("table:visible .type span")
  assert(await types.evaluateAll(labels => labels.length > 0 && labels.every(el =>
    el.clientWidth > 0 && el.clientWidth >= el.scrollWidth)), "Type labels are clipped on mobile")
  assert((await page.locator("picture img").evaluate(img => img.currentSrc)).endsWith("/screens/dark.png"))
  await capture("mobile")
  const menu = page.getByRole("button", { name: "Menu" })
  await menu.click()
  await page.keyboard.press("Escape")
  assert.equal(await menu.getAttribute("aria-expanded"), "false")
  for (const name of ["Docs", "Tutorials"]) {
    await menu.click()
    await page.getByRole("navigation", { name: "Main" }).getByRole("link", { name }).click()
    await checkPage("/" + name.toLowerCase())
  }
  for (const guide of guides) {
    const path = "/" + guide.slug
    assert(links.has(path), "Unlinked guide: " + path)
    await page.goto(path)
    await checkPage(path)
    assert.equal(await page.locator("h1").textContent(), guide.title)
    const text = await page.locator("article").innerText()
    assert.doesNotMatch(text, /\*\*|\]\(\/|\bundefined\b/)
    if (guide.slug === "docs/install") assert(text.includes("Studio " + pkg.version))
    if (guide.slug === "tutorials/import") {
      const [download] = await Promise.all([page.waitForEvent("download"), link("Nightfall Cup JSON file").click()])
      assert.equal(download.suggestedFilename(), "pvprank.json")
      await download.saveAs(file("pvprank.json"))
      assert.deepEqual(JSON.parse(readFileSync(file("pvprank.json"), "utf8")), JSON.parse(readFileSync("examples/pvprank.json", "utf8")))
    }
  }
  for (const href of links) {
    if (visited.has(href)) continue
    const response = await fetch(new URL(href, baseURL))
    assert.equal(response.status, 200, href)
  }
  assert.equal((await page.goto("/docs/missing")).status(), 404)
  assert.equal(await page.locator("h1").textContent(), "Page not found")
  await link("Go to overview").click()
  await checkPage("/")
  assert.deepEqual(errors, [])
  writeFileSync(file("links.json"), JSON.stringify({ baseURL, version, pages: [...visited], downloads: [...downloads] }, null, 2))
  console.log("Verified Studio guides, downloads, navigation, and rankings. Evidence:", proof)
} finally {
  try {
    await context?.tracing.stop({ path: file("trace.zip") })
  } finally {
    await Promise.all([browser?.close(), worker?.dispose()])
  }
}
