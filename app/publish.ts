import { RuneHostFn, RuneShell } from "@just-be/effect-rune"
import { Command } from "effect/ui"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { Draft, type H, type Model, Msg, Proposal, PublishAction, Remote, type Run, inputs, same } from "./model.ts"
import { center, count, heading, label, line, note, scenario, title } from "./display.ts"
import { teamSummary } from "./pvprank.ts"

const connect = RuneHostFn.make("connectPvprank", { args: S.Null, success: S.Struct({ url: S.String, code: S.String }) })
const prepare = RuneHostFn.make("preparePvprank", { args: S.Tuple([Draft, S.NullOr(S.String)]), success: Proposal })
const args = { revision: S.NullOr(S.String), command: S.Struct({ action: PublishAction, slug: S.String, setId: S.String }) }
const request = RuneHostFn.make("publication", { args: S.Struct(args), success: Remote })
const failed = (error: { message: string }) => Effect.succeed(Msg.PublishError({ message: error.message }))

export const Prepare = Command.make("studio/Prepare", { args: { draft: Draft, version: S.Number, revision: S.NullOr(S.String) } }, ({ draft, version, revision }) =>
  prepare([draft, revision]).pipe(Effect.map(proposal => Msg.Prepared({ proposal, version })), Effect.catch(failed))
)
export const Connect = Command.make("studio/Connect", { args: {} }, () =>
  connect(null).pipe(
    Effect.flatMap(({ url, code }) => RuneShell.openUrl(url).pipe(Effect.as(Msg.Pairing({ code })))),
    Effect.catch(failed)
  )
)
export const Request = Command.make("studio/Publication", { args }, input =>
  request(input).pipe(Effect.map(remote => Msg.RemoteResult({ remote })), Effect.catch(failed))
)
export const Visit = Command.make("studio/Visit", { args: { path: S.String } }, ({ path }) =>
  RuneShell.openUrl("https://pvprank.win/" + path).pipe(Effect.as(Msg.Focused()), Effect.catch(failed))
)

export function ready(model: Model) {
  const { saved, editor, run, publication: p } = model
  return !!(saved && run && same(inputs(editor), saved.draft) && same(run.draft, saved.draft) &&
    p.proposal && !p.proposal[0] && (!p.staged || p.staged === saved.id))
}

function review(h: H, run: Run, remote: Extract<typeof Remote.Type, { stage: "review" }>) {
  const local = new Map(run.report.rows.map((row, i) => [row.id, { row, rank: i + 1 }]))
  const rows = remote.rankings.map(({ speciesId, moveset }, i) => {
    const { row, rank } = local.get(speciesId)!
    const moves = row.moves.join(", ") === moveset.join(", ") ? "" :
      "  ·  " + row.moves.map(title).join(", ") + " → " + moveset.map(title).join(", ")
    return { name: row.name, rank, official: i + 1, moves }
  })
  const ranked = new Set(remote.rankings.map(row => row.speciesId))
  const omitted = run.report.rows.filter(row => !ranked.has(row.id))
  const differences = rows.filter(row => row.rank !== row.official || row.moves)
  return h.col.style({ w: "full", gap: 8 }).children(
    h.text.style(heading).children("Official lead rankings"),
    note(h, `Same ${count(remote.eligible.length)} eligible forms  ·  ${count(rows.length)} in Leads  ·  ${count(differences.length)} rank or moveset changes  ·  Snapshot ${remote.snapshot}`, { lines: 2, selectable: true }),
    note(h, "Studio Quick → PvPRank Leads. The service selects its own moves and battle settings. Check the official result before publishing.", { lines: 3 }),
    h.kit.button.key("open-official").prop("label", "Preview official rankings").on("press", Msg.Visit({ path: "sets/" + remote.setId + "?category=leads" })),
    omitted.length ? h.kit.textArea.key("omitted").prop("label", `${count(omitted.length)} eligible forms below the Leads cutoff`).prop("rows", 3).prop("maxRows", 5).prop("readOnly", true)
      .prop("value", omitted.map(row => row.name).join(", ")) : null,
    differences.length ? h.kit.textArea.key("rank-diff").prop("label", "Rank and move changes").prop("rows", 5).prop("maxRows", 6).prop("readOnly", true)
      .prop("value", differences.map(row => `${row.name}   #${row.rank} → #${row.official}${row.moves}`).join("\n")) : null
  )
}

export function publish(h: H, model: Model, run: Run) {
  const { publication: p, saved, editor } = model
  const { remote, busy, proposal } = p
  const draft = inputs(editor)
  const current = saved && same(saved.draft, draft)
  const ranked = same(run.draft, draft)
  const valid = ready(model)
  const button = h.kit.button.prop("disabled", busy)
  const action = (key: typeof PublishAction.Type, text: string) => button.key("pvprank-" + key)
    .prop("label", text).on("press", Msg.RemoteAction({ action: key }))
  const text = (s: string) => note(h, s, { lines: 4, selectable: true })
  const summary = (name: string, values: readonly string[]) => values.length ?
    note(h, name + "   " + values.join(", "), { lines: Math.ceil(values.join(", ").length / 50) + 1, selectable: true }) : null
  return h.col.key("publish").style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 12 }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Publish to PvPRank"), h.spacer,
      remote.stage !== "disconnected" ? note(h, remote.account, { truncate: true, shrink: true }) : null,
      remote.stage !== "disconnected" || p.code ? action("disconnect", "Disconnect") :
        button.key("connect-discord").prop("label", "Sign in with Discord").on("press", Msg.Connect())
    ),
    busy ? note(h, "Working…", { role: "status" }) : null,
    p.error ? note(h, p.error, { role: "alert", color: "danger", lines: 5, selectable: true }) : null,
    p.code ? h.col.style({ w: "full", gap: 8 }).children(
      text("Enter this code in the PvPRank browser window. Approve Studio, then check your connection here."),
      h.row.style(center).children(h.text.style({ ...heading, selectable: true }).children(p.code), action("status", "Check connection"))
    ) : remote.stage === "disconnected" ? text("Sign in through your browser with a PvPRank Editor account. Access lasts 30 minutes for one new format. You can check rules offline.") : null,
    remote.stage === "published" ? h.col.style({ w: "full", gap: 8 }).children(
      h.text.style(heading).children("Published revision #" + p.staged),
      text("https://pvprank.win/f/" + remote.slug),
      button.key("open-public").prop("label", "Open public page").on("press", Msg.Visit({ path: "f/" + remote.slug }))
    ) : null,
    remote.stage === "connected" && p.staged ? action("status", "Check draft status") : null,
    "formatId" in remote ? h.row.style(center).children(
      button.key("open-destination").prop("label", "Manage format on PvPRank").on("press", Msg.Visit({ path: "formats/" + remote.formatId })),
      remote.stage !== "published" ? action("status", "Refresh status") : null
    ) : null,
    p.staged && (!current || p.staged !== saved?.id) ? text("Reopen revision #" + p.staged + " to continue. Disconnect to prepare another format.") : null,
    remote.stage === "ranking" ? text("PvPRank is running the official rankings. The draft stays private. Refresh the status to review the result.") : null,
    remote.stage === "draft" ? text(remote.message) : null,
    line(h),
    h.row.style(center).children(
      h.text.style(label).children(current ? "Local revision #" + saved.id : "Unsaved draft"), h.spacer,
      !proposal ? button.key("prepare").prop("label", "Check rules").on("press", Msg.Prepare()) : null
    ),
    current && proposal?.[2] && remote.stage !== "published" ? text("Last published at https://pvprank.win/f/" + proposal[2]) : null,
    text("Only the cup name, eligibility and roster rules go to PvPRank. Notes, history, simulation settings and local rankings stay on this device."),
    proposal ? h.col.style({ w: "full", gap: 7, pad: 12, radius: 8, fill: "layer01" }).children(
      h.text.style({ ...label, size: 14 }).children(draft.name),
      text(scenario(draft) + "  ·  Local simulation"),
      text(draft.types.length ? "Allowed types   " + draft.types.map(title).join(", ") : "All types"),
      summary("Excluded types", draft.excludedTypes), summary("Exceptions", draft.exceptions), summary("Banned", draft.bans),
      text([draft.shadows ? "Shadows allowed" : "No Shadows", draft.megas ? "Megas allowed" : "No Megas",
        draft.advanced?.statProductFloor ? "League stat minimum" : "Low stat product allowed"].join("  ·  ")),
      ...teamSummary(proposal[1]).map(text),
      proposal[0] ? note(h, "PvPRank requires these roster rules. Apply them to your draft before you save the revision.", { color: "warning", lines: 3 }) : null
    ) : null,
    proposal && remote.stage !== "published" ? proposal[0] ?
      button.key("adopt").prop("label", "Apply roster rules & rank").prop("disabled", busy || !!model.job).on("press", Msg.Adopt()) :
      !current ? button.key("save-for-publish").prop("disabled", model.saving || busy).prop("label", "Save revision locally").on("press", Msg.Save({ asNew: false })) :
      !ranked ? text("Run the local rankings for this revision before staging.") :
      valid && (remote.stage === "connected" || remote.stage === "draft") ?
        h.row.style(center).children(action("stage", "Stage private draft & rank"), note(h, "Uses one ranking run from your quota.")) : null : null,
    remote.stage === "review" && valid && !p.error ? h.col.style({ w: "full", gap: 10 }).children(
      review(h, run, remote),
      h.kit.textField.key("public-slug").prop("label", "Public URL ending").prop("value", p.slug)
        .prop("disabled", busy).on("change", text => Msg.Slug({ text })),
      text("https://pvprank.win/f/" + p.slug),
      p.confirming ? h.col.style({ w: "full", gap: 8 }).children(
        text(`Publish revision #${saved?.id} with ranking set ${remote.setId} as ${remote.account}? Everyone will be able to view and download it.`),
        h.row.style(center).children(action("publish", "Confirm publication"),
          button.key("cancel-publication").prop("label", "Cancel").on("press", Msg.Confirm({ open: false })))
      ) : button.key("review-publication").prop("disabled", busy || !p.slug).prop("label", "Review publication").on("press", Msg.Confirm({ open: true }))
    ) : null
  )
}
