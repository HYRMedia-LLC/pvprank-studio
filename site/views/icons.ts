import type { Html } from "effect/ui/html"

const typeMarks: Record<string, string> = {
  dark: "M17 2A10.5 10.5 0 1 0 22 16 9 9 0 0 1 17 2",
  flying: "M2 20 5 9Q6 5 11 4L23 2l-3 6-9 3 8-1-4 5-7 1.5 5 .5-4 3Z",
  fighting: "M3 6h4v6h1V3h4v8h1V4h4v7h1V6h3v10l-5 6H8l-5-7zm2 7v2h7l-2 4h2l3-6Z",
  ghost: "M3 22V11a9 9 0 0 1 18 0v11l-5-3-4 3-4-3Zm4-12v4h3v-4zm7 0v4h3v-4Z",
  steel: "M6 2h12l6 10-6 10H6L0 12Zm2 10a4 4 0 1 0 8 0 4 4 0 1 0-8 0",
  psychic: "M0 12Q12-5 24 12 12 29 0 12M6.5 12a5.5 5.5 0 1 0 11 0 5.5 5.5 0 1 0-11 0M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
  electric: "M12 1h9l-7 9h7L5 24l5-10H3Z",
  poison: "M2 16a6 6 0 1 0 12 0 6 6 0 1 0-12 0M12 6a5 5 0 1 0 10 0 5 5 0 1 0-10 0M16 17a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
  fairy: "m10 3 3 7 7 3-7 3-3 7-3-7-7-3 7-3Zm9-3 1.5 4L24 5l-3.5 1.5L19 10l-1.5-3.5L14 5l3.5-1Z"
}

export function typeMark(h: Html.H<never>, type: string) {
  return h.svg.attrs({ viewBox: "0 0 24 24", width: "16", height: "16", fill: "currentColor", "aria-hidden": "true" })
    .children(h.path.attrs({ d: typeMarks[type] ?? "M4 12a8 8 0 1 0 16 0 8 8 0 1 0-16 0", "fill-rule": "evenodd" }))
}

const paths = {
  download: "M12 3v12m-5-5 5 5 5-5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4",
  arrow: "M4 12h16m-7-7 7 7-7 7",
  chevron: "m9 6 6 6-6 6",
  menu: "M3 6h18M3 12h18M3 18h18",
  github: "M9 22v-3c-4 1.3-4-2-6-2.5m12 5.5v-4a3.5 3.5 0 0 0-1-2.7c3.3-.4 6.7-1.6 6.7-7A5 5 0 0 0 19.3 5a4.8 4.8 0 0 0-.1-3.4S18 1.2 15.5 3a12.7 12.7 0 0 0-7 0C6 1.2 4.8 1.6 4.8 1.6A4.8 4.8 0 0 0 4.7 5a5 5 0 0 0-1.4 3.3c0 5.4 3.4 6.6 6.7 7A3.5 3.5 0 0 0 9 18v1",
  book: "M12 6C10 4 6 3 2 4v15c4-1 8 0 10 2 2-2 6-3 10-2V4c-4-1-8 0-10 2v15",
  rules: "M3 6h6m4 0h8M3 12h12m4 0h2M3 18h3m4 0h11M9 4v4h4V4zm6 6v4h4v-4zm-9 6v4h4v-4z",
  rankings: "M3 20V10h6v10m0 0V4h6v16m0 0v-7h6v7H3",
  balance: "M12 3v17M7 21h10M4 6h16M5 6l-4 9a5 5 0 0 0 8 0L5 6m14 0-4 9a5 5 0 0 0 8 0l-4-9",
  projects: "M2 7V5a1 1 0 0 1 1-1h6l3 3h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1Zm0 3h20",
  publish: "M12 16V3m-6 6 6-6 6 6M4 14v6h16v-6",
  cli: "m4 6 6 6-6 6m9 0h7",
  willpower: "M3 7h17m-4-4 4 4-4 4m5 6H4m4-4-4 4 4 4",
  import: "M13 3h6a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-6M3 12h12m-5-5 5 5-5 5",
  roster: "M15 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M8.5 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM16 3a4 4 0 0 1 0 8m1 3a5 5 0 0 1 5 5v2",
  optimize: "M3 18l7-7 4 4 7-8m-7 0h7v7"
}

export function icon(h: Html.H<never>, name: keyof typeof paths) {
  return h.svg.class("icon").attrs({
    viewBox: "0 0 24 24", width: "20", height: "20", fill: "none", stroke: "currentColor",
    "stroke-width": "1.8", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true"
  }).children(h.path.attr("d", paths[name]))
}

export function topicIcon(h: Html.H<never>, slug: string) {
  const name = slug.split("/")[1]
  return icon(h, name === "install" ? "download" : Object.hasOwn(paths, name) ? name as keyof typeof paths : "book")
}
