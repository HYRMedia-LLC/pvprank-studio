import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { dirname } from "node:path"
import { Effect, Schema } from "effect"
import { Head } from "effect/ui"
import { Html, HtmlHead, HtmlServer } from "effect/ui/html"
import { guides } from "./content/guides.ts"
import { view } from "./views/index.ts"

const origin = "https://studio.pvprank.win"
const pages = [
  { path: "/", title: "PvPRank Studio", summary: "Design Pokémon GO PvP cups on your desktop. Try a rule change and compare the rankings." },
  { path: "/docs", title: "Documentation", summary: "Learn how to set up Studio, edit cup rules, and interpret the results." },
  { path: "/tutorials", title: "Tutorials", summary: "Follow a cup experiment in Studio with sample formats and expected results." },
  { path: "/download", title: "Download Studio", summary: "Get PvPRank Studio for macOS, Windows, or Linux." },
  { path: "/404", title: "Page not found", summary: "Return to PvPRank Studio." },
  ...guides.map(({ slug, title, summary }) => ({ path: "/" + slug, title, summary }))
]

const output = "dist/site"
rmSync(output, { recursive: true, force: true })
cpSync("site/public", output, { recursive: true })
cpSync("site/views/client.js", output + "/client.js")
cpSync("examples/pvprank.json", output + "/examples/pvprank.json")
cpSync("data/LICENSE-pvpoke.txt", output + "/LICENSE-pvpoke.txt")
for (const { path, title, summary } of pages) {
  const Page = Html.component({
    name: "Studio",
    model: Schema.Struct({}),
    message: Schema.Never
  }).make({
    init: () => ({}),
    update: $ => $.model,
    head: () => [
      Head.title(path === "/" ? title : title + " · PvPRank Studio"),
      HtmlHead.meta({ name: "description", content: summary }),
      HtmlHead.link({ rel: "canonical", href: origin + path })
    ],
    view: h => view(h, path)
  })
  const { head, html, failures } = await Effect.runPromise(HtmlServer.renderToHtml(Page, {}))
  if (failures.length) throw new Error("Failed to render " + path, { cause: failures })
  const file = output + (path === "/" ? "/index" : path) + ".html"
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
${head}
<link rel="icon" href="/favicon.ico" sizes="16x16 32x32 48x48">
<link rel="icon" href="/favicon.svg" type="image/svg+xml" sizes="any">
<link rel="stylesheet" href="/studio.css">
<script defer src="/client.js"></script>
</head>
<body>${html}</body>
</html>\n`)
}
