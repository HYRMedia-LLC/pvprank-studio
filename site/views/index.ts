import type { Html } from "effect/ui/html"
import pkg from "../../package.json" with { type: "json" }
import types from "../../crates/desktop/types.json" with { type: "json" }
// The desktop app's default and smallest window sizes are the screenshot sizes.
import studioWindow from "../../crates/desktop/window.json" with { type: "json" }
import { guides, type Guide } from "../content/guides.ts"
import results from "../results.json" with { type: "json" }
import { icon, topicIcon, typeMark } from "./icons.ts"

type H = Html.H<never>
/** The type colors that Studio draws, from the desktop app's own table. */
const colors: Record<string, string> = Object.fromEntries(types.map(t => [t.type, t.color]))
const title = (word: string) => word.toLowerCase().split("_")
  .map(part => part.charAt(0).toUpperCase() + part.slice(1)).join(" ")
const repo = "https://github.com/HYRMedia-LLC/pvprank-studio"
const release = `v${pkg.version}`
const assets = `${repo}/releases/download/${release}`
export const groups = [
  { path: "/docs", title: "Documentation", summary: "Learn how Studio applies cup rules, ranks Pokémon, and saves your work." },
  { path: "/tutorials", title: "Tutorials", summary: "Follow each example in Studio and check your results after each change." }
].map(group => ({ ...group, guides: guides.filter(guide => ("/" + guide.slug).startsWith(group.path + "/")) }))

function brand(h: H) {
  return h.a.class("brand").attr("href", "/").children(
    h.img.attrs({ src: "/mark.svg", width: "32", height: "32", alt: "" }), "PvPRank Studio"
  )
}

function header(h: H, path: string) {
  return h.header.class("site-header").children(
    h.div.class("wrap navbar").children(
      brand(h),
      h.nav.class("nav-links").id("navigation").attr("aria-label", "Main").children(
        [["/", "Overview"], ["/docs", "Docs"], ["/tutorials", "Tutorials"]].map(([href, name]) =>
          h.a.attrs({ href, "aria-current": path === href || path.startsWith(href + "/") ? "page" : undefined }).children(name)
        )
      ),
      h.div.class("nav-actions").children(
        h.a.class("github").attrs({ href: repo, "aria-label": "GitHub" }).children(icon(h, "github")),
        h.a.class("button primary small").attr("href", "/download").children(icon(h, "download"), "Download"),
        h.button.class("menu").attrs({
          type: "button", "aria-label": "Menu", "aria-controls": "navigation", "aria-expanded": "false"
        }).children(icon(h, "menu"))
      )
    )
  )
}

function footer(h: H) {
  return h.footer.class("site-footer").children(
    h.div.class("wrap").children(
      h.div.class("footer-row").children(
        brand(h),
        h.nav.attr("aria-label", "Footer").children(
          h.a.attr("href", "/docs").children("Docs"),
          h.a.attr("href", "/tutorials").children("Tutorials"),
          h.a.attr("href", repo).children("GitHub"),
          h.a.attr("href", repo + "/blob/main/LICENSE").children("MIT license"),
          h.a.attr("href", "/LICENSE-pvpoke.txt").children("PvPoke credit")
        )
      ),
      h.p("PvPRank Studio is an independent project. It has no affiliation with Niantic, Scopely, Nintendo, or The Pokémon Company.")
    )
  )
}

function ranking(h: H, state: "banned" | "allowed") {
  const { count, rows } = results[state]
  const dropped = results.banned.rows
    .filter(previous => !rows.some(row => row.id === previous.id))
    .map(row => row.name)
  return h.div.class("result").id(state).children(
    h.table.attr("aria-label", `Willpower Cup rankings with Gardevoir ${state}`).children(
      h.thead(h.tr(["Rank", "Pokémon", "Type", "Wins", "Rating"].map(label => h.th.attr("scope", "col").children(label)))),
      h.tbody(rows.map((row, i) => {
        const added = !results.banned.rows.some(previous => previous.id === row.id)
        return h.tr.class(added && "new").children(
          h.td(String(i + 1)),
          h.th.attr("scope", "row").children(row.name, added && h.span.class("change").children(" New")),
          h.td(h.div.class("types").children(row.types.map(type =>
            h.span.class("type").attr("title", title(type)).children(
              h.i.style({ color: colors[type] }).children(typeMark(h, type)), h.span(title(type))
            )
          ))),
          h.td(String(row.wins)), h.td(String(row.rating))
        )
      }))
    ),
    h.p.class("count").children(
      `${count} eligible forms with Gardevoir ${state}. `,
      dropped.length > 0 && h.span(
        new Intl.ListFormat("en").format(dropped),
        dropped.length === 1 ? " leaves the top seven." : " leave the top seven."
      )
    )
  )
}

function demo(h: H) {
  return h.section.class("demo wrap").children(
    h.div.class("intro").children(
      h.h1("What changes if you allow Gardevoir?"),
      h.p("The original Willpower Cup bans both forms of Gardevoir. Allow them with Charm as their Fast Attack and see which Pokémon leave the top seven."),
      h.a.class("text-link").attr("href", "/tutorials/willpower").children("Try it in Studio", icon(h, "arrow"))
    ),
    h.div.class("example").children(
      h.div.class("example-head").children(
        h.h2("Willpower Cup"),
        h.p("1,500 CP · One shield each")
      ),
      h.div.class("scenario").children(
        h.h3("Lead rankings"),
        h.span.class("sr-only").attr("role", "status"),
        h.div.class("switch").attrs({ hidden: "", role: "radiogroup", "aria-labelledby": "rule" }).children(
          h.span.id("rule").children("Gardevoir"),
          ["banned", "allowed"].map(state => h.label(
            h.input.class("sr-only").attrs({ type: "radio", name: "gardevoir", value: state, "aria-controls": state }).checked(state === "banned"),
            h.span(title(state))
          ))
        )
      ),
      ranking(h, "banned"), ranking(h, "allowed")
    )
  )
}

function guideList(h: H, entries: Guide[], home = false) {
  return h.div.class("guide-list").children(entries.map(guide =>
    h.a.class("guide-row").attr("href", "/" + guide.slug).children(
      !home && topicIcon(h, guide.slug),
      h.div(home ? h.h3(guide.title) : h.h2(guide.title), h.p(guide.summary)),
      icon(h, "chevron")
    )
  ))
}

function overview(h: H) {
  const [width, height] = studioWindow.size
  return h.main.class("overview").id("main").children(
    h.div.class("valley").children(demo(h)),
    h.section.class("studio wrap").children(
      h.div.class("intro").children(
        h.h2("Design a PvP cup"),
        h.p("Build custom Pokémon GO formats, test rule changes, and compare matchups on your desktop."),
        h.a.class("button primary").attr("href", "/download").children(icon(h, "download"), "Download Studio"),
        h.a.class("release").attr("href", "/download").children(`${release} · Development build`)
      ),
      h.figure.class("preview").children(
        h.picture(
          h.source.attrs({ media: "(prefers-color-scheme: dark)", srcset: "/screens/dark.png" }),
          h.img.attrs({
            src: "/screens/baseline.png", width: String(width), height: String(height),
            alt: "Willpower Cup in PvPRank Studio with the eligibility rules and lead rankings."
          })
        ),
        h.figcaption("Compare two saved runs at 1,500 CP with one shield on each side. ", h.a.attr("href", "/tutorials/willpower").children("Start tutorial"))
      )
    ),
    h.section.class("learn wrap").children(h.h2("Tutorials"), guideList(h, groups[1].guides, true))
  )
}

function inline(h: H, text: string) {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\(\/[^)]+\))/g).map((part, i) => {
    if (i % 2 === 0) return part
    if (part.startsWith("**")) return h.strong(part.slice(2, -2))
    if (part.startsWith("`")) return h.code(part.slice(1, -1))
    const [label, href] = part.slice(1, -1).split("](")
    return h.a.attr("href", href).children(label)
  })
}

function screenshot(h: H, { image, alt }: Guide["sections"][number]) {
  if (!image) return
  const src = `/screens/${image}.png`
  const [width, height] = (image === "format-preview" || image === "setup") ? studioWindow.minSize : studioWindow.size
  return h.a.attr("href", src).children(
    h.img.attrs({ src, alt, loading: "lazy", width: String(width), height: String(height) })
  )
}

function reader(h: H, guide: Guide, group: typeof groups[number]) {
  const next = guides[guides.indexOf(guide) + 1]
  return h.main.class("wrap reader").id("main").children(
    h.aside.class("sidebar").children(
      h.nav.attr("aria-label", "Guides").children(groups.flatMap(group => [
        h.h2(group.title),
        ...group.guides.map(entry =>
          h.a.attrs({ href: "/" + entry.slug, "aria-current": entry === guide ? "page" : undefined }).children(entry.title)
        )
      ]))
    ),
    h.article(
      h.a.class("text-link").attr("href", group.path).children(icon(h, "book"), group.title),
      h.h1(guide.title), h.p.class("lead").children(guide.summary),
      guide.sections.map(section => h.section(
        h.h2(section.title),
        section.text && h.p(inline(h, section.text)),
        section.steps && h.ol(section.steps.map(step => h.li(inline(h, step)))),
        section.code && h.pre(h.code(section.code)),
        section.note && h.p.class("note").children(inline(h, section.note)),
        screenshot(h, section)
      )),
      h.a.class("next").attr("href", next ? "/" + next.slug : group.path)
        .children(next ? "Next · " + next.title : "All tutorials", icon(h, "arrow"))
    )
  )
}

const packages = [
  { os: "macOS", processors: "Apple Silicon", platform: "macos-arm64", format: "zip" },
  { os: "Windows", processors: "x64", platform: "windows-x64", format: "msi" },
  { os: "Linux", processors: "x64", platform: "linux-x64", format: "AppImage" },
  { os: "Linux", processors: "ARM64", platform: "linux-arm64", format: "AppImage" }
]

function download(h: H) {
  return h.main.class("wrap page").id("main").children(
    h.div.class("page-heading").children(
      h.h1("Download Studio"),
      h.p(`Get the ${release} development build for your computer. The command-line interface (CLI) comes in a separate archive.`)
    ),
    h.div.class("packages").children(packages.map(({ os, processors, platform, format }) => {
      const base = `${assets}/PvPRank-Studio-${release}-${platform}`
      const archive = os === "Linux" ? "tar.gz" : "zip"
      const suffix = format === "AppImage" ? format : format.toUpperCase()
      const label = os + " " + processors
      return h.div.class("package").children(
        h.div(h.h2(os), h.p(processors)),
        h.a.class("button primary").attrs({ href: base + "." + format, "aria-label": `Download Studio ${suffix} for ${label}` })
          .children(icon(h, "download"), suffix),
        h.a.class("text-link").attrs({ href: base + "-cli." + archive, "aria-label": "Download CLI for " + label }).children("CLI", icon(h, "download"))
      )
    })),
    h.p.class("note").children("The Windows installer is unsigned. Check the SHA-256 checksum of each package before you install it."),
    h.div.class("actions").children(
      h.a.class("text-link").attr("href", "/docs/install").children("Installation guide", icon(h, "arrow")),
      h.a.class("text-link").attr("href", assets + "/SHA256SUMS").children("SHA256SUMS"),
      h.a.class("text-link").attr("href", assets + "/SHA256SUMS.sig").children("Signature"),
      h.a.class("text-link").attr("href", `${repo}/releases/tag/${release}`).children("Release notes")
    )
  )
}

function page(h: H, path: string) {
  if (path === "/") return overview(h)
  if (path === "/download") return download(h)
  for (const group of groups) {
    if (group.path === path) return h.main.class("wrap page").id("main").children(
      h.div.class("page-heading").children(h.h1(group.title), h.p(group.summary)),
      guideList(h, group.guides)
    )
    const guide = group.guides.find(guide => "/" + guide.slug === path)
    if (guide) return reader(h, guide, group)
  }
  return h.main.class("wrap page").id("main").children(
    h.div.class("page-heading").children(h.h1("Page not found"), h.p("Check the address or return to the overview.")),
    h.a.class("button primary").attr("href", "/").children("Go to overview", icon(h, "arrow"))
  )
}

export function view(h: Html.H<never>, path: string) {
  return h.div(
    h.a.class("skip").attr("href", "#main").children("Skip to content"),
    header(h, path), page(h, path), footer(h)
  )
}
