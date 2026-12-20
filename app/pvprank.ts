import { Command } from "effect/ui"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { RuneHostFn } from "@just-be/effect-rune"
import { Draft, type H, type Model, Msg, Published } from "./model.ts"
import { cap, center, count, heading, label, line, note, scenario, title } from "./display.ts"
import { validate } from "./tools.ts"

const published = RuneHostFn.make("published", { args: S.Null, success: Published })
const fromLink = RuneHostFn.make("importPublished", { args: S.String, success: Draft })
const fromFile = RuneHostFn.make("importPvprank", { args: S.String, success: Draft })

const preview = (draft: Draft) => validate(draft).pipe(
  Effect.map(count => Msg.FormatLoaded({ preview: { draft, count } }))
)
export const previewFile = (text: string) => fromFile(text).pipe(Effect.flatMap(preview))
const failed = (e: { message: string }) => Effect.succeed(Msg.Exchanged({ message: e.message }))

export const BrowsePublished = Command.make("studio/BrowsePublished", { args: {} }, () =>
  published(null).pipe(Effect.map(entries => Msg.PublishedLoaded({ entries })), Effect.catch(failed))
)
export const FetchFormat = Command.make("studio/FetchFormat", { args: { link: S.String } }, ({ link }) =>
  fromLink(link).pipe(Effect.flatMap(preview), Effect.catch(failed))
)

// PvPRank pools become a list of base forms, types or tags in the imported draft.
const pool = S.Array(S.Record(S.String, S.String))
const isRoster = S.is(S.Struct({
  noSharedTypes: S.optionalKey(S.Boolean), factionNames: S.optionalKey(S.Array(S.String)),
  factions: S.optionalKey(S.Array(S.Array(S.String))),
  limits: S.Array(S.Struct({
    name: S.String, min: S.optionalKey(S.Number), max: S.Number,
    filter: S.Struct({ or: S.optionalKey(pool) })
  })),
  budget: S.optionalKey(S.Number), floor: S.optionalKey(S.Number),
  points: S.optionalKey(S.Array(S.Struct({ filter: S.Struct({ or: pool }), cost: S.Number })))
}))

export function teamSummary(draft: Draft) {
  const team = draft.advanced?.roster
  if (!isRoster(team)) return []
  const names = (entries: typeof pool.Type) => entries.flatMap(item => Object.values(item)).map(title).join(", ")
  const lines = ["One form per Pokédex number" + (team.noSharedTypes ? "  ·  No shared types" : "")]
  for (const { name, min, max, filter } of team.limits) {
    lines.push(name + "   " + (min ? min + " to " + max : "Maximum " + max) +
      (filter.or ? "  ·  " + names(filter.or) : ""))
  }
  team.factions?.forEach((types, i) =>
    lines.push("Faction   " + team.factionNames?.[i] + "  ·  " + types.map(title).join(", ")))
  if (team.budget !== undefined) {
    lines.push("Team budget   " + team.budget + " points  ·  Default cost " + team.floor)
    for (const price of team.points ?? []) lines.push("Cost " + price.cost + "   " + names(price.filter.or))
  }
  return lines
}

function review(h: H, { draft, count: size }: NonNullable<Model["formatPreview"]>) {
  const list = (name: string, entries: readonly string[]) => entries.length
    ? note(h, name + "   " + entries.map(title).join(", "), { selectable: true, lines: Math.max(3, entries.length) }) : null
  return h.col.style({ w: "full", grow: 1, minH: 0, gap: 12 }).children(
    h.text.style({ ...heading, lines: 2 }).children(draft.name),
    note(h, scenario({ ...draft, levelCap: draft.levelCap ?? 50 }) + "  ·  " + count(size) + " eligible forms"),
    line(h),
    h.col.style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 7 }).children(
      h.text.style(label).children(draft.types.length ? draft.types.map(title).join("  ·  ") : "All types"),
      list("Excluded types", draft.excludedTypes), list("Exceptions", draft.exceptions), list("Banned", draft.bans),
      note(h, (draft.shadows ? "Shadows allowed" : "No Shadows") + "  ·  " + (draft.megas ? "Megas allowed" : "No Megas")),
      note(h, draft.advanced?.statProductFloor ? "League stat product minimum applies" : "Low stat product allowed"),
      h.text.style(label).children("Roster of six"),
      ...teamSummary(draft).map(text => note(h, text, { selectable: true, lines: Math.ceil(text.length / 60) + 1 }))
    ),
    h.row.style(center).children(
      h.kit.button.key("open-pvprank").prop("label", "Open local copy").prop("variant", "submit")
        .on("press", Msg.Open({ draft, id: null })),
      h.kit.button.key("back-pvprank").prop("label", "Back").on("press", Msg.BackToFormats())
    )
  )
}

export function pvprankPanel(h: H, { link, exchanging, published, formatPreview }: Model) {
  if (formatPreview) return review(h, formatPreview)
  return h.col.style({ w: "full", grow: 1, minH: 0, gap: 12 }).children(
    h.text.style(label).children("Public format link or slug"),
    h.row.style(center).children(
      h.kit.textField.key("pvprank-link").style({ grow: 1 }).prop("value", link).prop("clearButton", true)
        .prop("placeholder", "https://pvprank.win/f/…").prop("disabled", exchanging)
        .on("change", text => Msg.Link({ text })),
      h.kit.button.key("fetch-pvprank").prop("label", "Preview").prop("variant", "submit")
        .prop("disabled", exchanging || !link.trim()).on("press", Msg.FetchFormat({ link }))
    ),
    h.row.style(center).children(
      h.kit.button.key("browse-pvprank").prop("label", published ? "Refresh formats" : "Browse public formats")
        .prop("disabled", exchanging).on("press", Msg.BrowsePublished()),
      h.kit.button.key("import-pvprank").prop("label", "Import PvPRank JSON")
        .prop("disabled", exchanging).on("press", Msg.Import({ kind: "pvprank" }))
    ),
    !published || exchanging ? null : !published.length ? note(h, "No published formats.") :
      h.col.style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 4 }).children(
        ...published.map(({ slug, name, league, levelCap }) =>
          h.kit.listRow.key("published-" + slug).prop("label", name).prop("subtitle", slug)
            .prop("detail", cap(league) + "  ·  Level " + levelCap).on("select", Msg.FetchFormat({ link: slug }))
        )
      )
  )
}
