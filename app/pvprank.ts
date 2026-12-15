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

function review(h: H, { draft, count: size }: NonNullable<Model["formatPreview"]>) {
  const list = (name: string, entries: readonly string[]) => entries.length
    ? note(h, name + "   " + entries.map(title).join(", "), { selectable: true, lines: Math.max(3, entries.length) }) : null
  return h.col.style({ w: "full", gap: 12 }).children(
    h.text.style({ ...heading, lines: 2 }).children(draft.name),
    note(h, scenario({ ...draft, levelCap: draft.levelCap ?? 50 }) + "  ·  " + count(size) + " eligible forms"),
    line(h),
    h.col.style({ w: "full", maxH: 180, scroll: "y", gap: 8 }).children(
      h.text.style(label).children(draft.types.length ? draft.types.map(title).join("  ·  ") : "All types"),
      list("Excluded types", draft.excludedTypes), list("Exceptions", draft.exceptions), list("Banned", draft.bans),
      note(h, (draft.shadows ? "Shadows allowed" : "No Shadows") + "  ·  " + (draft.megas ? "Megas allowed" : "No Megas")),
      note(h, "Check team restrictions in Rule tools → Roster.")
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
  return h.col.style({ w: "full", gap: 12 }).children(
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
      h.col.style({ w: "full", maxH: 190, scroll: "y", gap: 4 }).children(
        ...published.map(({ slug, name, league, levelCap }) =>
          h.kit.listRow.key("published-" + slug).prop("label", name).prop("subtitle", slug)
            .prop("detail", cap(league) + "  ·  Level " + levelCap).on("select", Msg.FetchFormat({ link: slug }))
        )
      )
  )
}
