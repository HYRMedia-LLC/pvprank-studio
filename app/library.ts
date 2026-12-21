import { Command } from "effect/ui"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { RuneFiles, RuneHostFn } from "@just-be/effect-rune"
import { Community, DocumentKind, Draft, ExportKind, ImportKind, LibraryTab, type H, type Model, Msg, Revision, inputs, same, willpower } from "./model.ts"
import { center, label, line, note, scenario } from "./display.ts"

import { previewFile, pvprankPanel } from "./pvprank.ts"

const community = RuneHostFn.make("community", { args: S.Null, success: Community })
const fromSettings = RuneHostFn.make("importPvpoke", { args: S.String, success: Draft })
const toSettings = RuneHostFn.make("exportPvpoke", { args: Draft, success: S.String })
const importProject = RuneHostFn.make("importProject", { args: S.String, success: Revision })
const exportProject = RuneHostFn.make("exportProject", { args: S.String, success: S.String })
const documentArgs = { draft: Draft, kind: DocumentKind, revision: S.NullOr(S.String) }
const exportDocument = RuneHostFn.make("exportDocument", { args: S.Struct(documentArgs), success: S.String })

export const Browse = Command.make("studio/Browse", { args: {} }, () =>
  community(null).pipe(
    Effect.map(cups => Msg.CommunityLoaded({ cups })),
    Effect.catch(e => Effect.succeed(Msg.CommunityFailed({ message: e.message })))
  )
)
const titles = { project: "Import Studio project", pvpoke: "Import PvPoke settings", pvprank: "Import PvPRank format" }
export const Import = Command.make("studio/Import", { args: { kind: ImportKind } }, ({ kind }) =>
  Effect.gen(function*() {
    const path = yield* RuneFiles.openDialog({
      title: titles[kind], filters: [["JSON", ["json"]]]
    })
    if (!path) return Msg.Exchanged({ message: "" })
    const file = yield* RuneFiles.stat(path)
    if (!file?.isFile || file.size > 4 * 1024 * 1024) {
      return Msg.Exchanged({ message: "Import failed. Select a file of 4 MiB or less." })
    }
    const text = yield* RuneFiles.readText(path)
    if (kind === "pvprank") return yield* previewFile(text)
    if (kind === "project") {
      const { draft, id } = yield* importProject(text)
      return Msg.Open({ draft, id })
    }
    return Msg.Open({ draft: yield* fromSettings(text), id: null })
  }).pipe(Effect.catch(e => Effect.succeed(Msg.Exchanged({ message: "Import failed. " + e.message }))))
)

const files = {
  project: ["Studio project", "project.json"],
  pvpoke: ["PvPoke JSON", "cup.json"],
  rankings: ["Rankings CSV", "rankings.csv"],
  matrix: ["Matrix CSV", "matrix.csv"],
  rulesheet: ["Rulesheet", "rulesheet.md"],
  report: ["Balance report", "report.md"],
  search: ["GO search", "search.txt"],
  licenses: ["Save licenses", "licenses.txt"]
} as const
function writeFile(kind: typeof ExportKind.Type, text: string) {
  const [title, fileName] = files[kind]
  return Effect.gen(function*() {
    const path = yield* RuneFiles.saveDialog({
      title: kind === "licenses" ? title : "Export " + title, fileName, filters: [[title, [fileName.split(".")[1]]]]
    })
    if (!path) return Msg.Exchanged({ message: "" })
    yield* RuneFiles.writeText(path, text)
    return Msg.Exchanged({ message: kind === "licenses" ? "Saved licenses." : "Saved " + title + "." })
  })
}
const exportError = (e: { message: string }) => Effect.succeed(Msg.Exchanged({ message: "Export failed. " + e.message }))
export const Export = Command.make("studio/Export", {
  args: { ...documentArgs, kind: ExportKind }
}, ({ draft, kind, revision }) =>
  Effect.gen(function*() {
    if (kind === "project") {
      if (!revision) return Msg.Exchanged({ message: "Save a revision before you export a project." })
      return yield* writeFile(kind, yield* exportProject(revision))
    }
    if (kind === "pvpoke") return yield* writeFile(kind, yield* toSettings(draft))
    const text = yield* exportDocument({ draft, kind, revision })
    return kind === "search" ? Msg.Preview({ text }) : yield* writeFile(kind, text)
  }).pipe(Effect.catch(exportError))
)
export const SaveSearch = Command.make("studio/SaveSearch", { args: { text: S.String } }, ({ text }) =>
  writeFile("search", text).pipe(Effect.catch(exportError))
)

const tabs = LibraryTab.literals
function exportsPanel(h: H, model: Model) {
  const { saved, exchanging, preview } = model
  const current = saved && same(saved.draft, inputs(model.editor))
  const button = (kind: typeof ExportKind.Type) =>
    h.kit.button.key("export-" + kind).prop("label", files[kind][0])
      .prop("disabled", exchanging || (kind === "project" && !current)).on("press", Msg.Export({ kind }))
  return h.col.style({ w: "full", grow: 1, minH: 0, scroll: "y", gap: 12 }).children(
    h.text.style(label).children(current ? "Saved revision #" + saved.id : "Current draft"),
    h.row.style(center).children(button("rankings"), button("matrix"), button("rulesheet"), button("report")),
    note(h, "Studio uses the draft rules for CSV and Markdown files. Rankings, matrices and reports run a new analysis."),
    h.row.style(center).children(button("pvpoke"), button("search"), button("licenses")),
    preview ? h.col.style({ w: "full", gap: 8 }).children(
      h.kit.textArea.key("search-preview").prop("value", preview).prop("rows", 6).prop("maxRows", 6).prop("readOnly", true)
        .prop("label", "Copy the first line into Pokémon GO. Check the warnings below it."),
      h.kit.button.key("save-search").prop("label", "Save search and warnings").prop("disabled", exchanging)
        .on("press", Msg.SaveSearch())
    ) : note(h, "Preview search limits before saving. Use a rulesheet for roster restrictions."),
    line(h),
    h.row.style(center).children(button("project"),
      note(h, current ? "Includes all saved branches, rules and game data." : "Save the draft to export its project."))
  )
}

function localPanel(h: H, model: Model) {
  const open = (draft: Draft, id: string | null = null) => Msg.Open({ draft, id })
  const { revisions, libraryError, libraryQuery, exchanging } = model
  const query = libraryQuery.trim().toLowerCase()
  const visible = revisions?.filter(r => r.draft.name.toLowerCase().includes(query) || r.id.includes(query))
  return h.col.style({ w: "full", grow: 1, minH: 0, gap: 10 }).children(
    h.row.style(center).children(
      h.kit.button.key("new").prop("label", "New format").prop("disabled", exchanging)
        .on("press", Msg.NewFormat()),
      h.kit.button.key("willpower").prop("label", "Willpower Cup").prop("disabled", exchanging)
        .on("press", open(willpower)),
      h.kit.button.key("import-project").prop("label", "Import project").prop("disabled", exchanging)
        .on("press", Msg.Import({ kind: "project" }))
    ),
    h.row.style(center).children(
      h.kit.button.key("import").prop("label", "Import PvPoke JSON").prop("disabled", exchanging)
        .on("press", Msg.Import({ kind: "pvpoke" })),
      h.kit.button.key("export").prop("label", "Export PvPoke JSON").prop("disabled", exchanging || model.screen !== "workspace")
        .on("press", Msg.Export({ kind: "pvpoke" }))
    ),
    line(h),
    h.kit.textField.key("project-search").prop("value", libraryQuery).prop("clearButton", true)
      .prop("placeholder", "Find a local cup by name or revision ID").on("change", text => Msg.LibrarySearch({ text })),
    exchanging ? null : libraryError ? note(h, libraryError, { color: "danger" })
      : !visible ? note(h, "Reading local revisions…")
      : !visible.length ? note(h, query ? "No matching revisions." : "Save a revision to keep a copy on this device.")
      : h.col.key("revisions").style({ scroll: "y", grow: 1, minH: 0, gap: 4, w: "full" }).children(
        ...visible.map(({ id, draft, parent, created }, index) =>
          h.kit.listRow.key("revision-" + index).prop("label", draft.name + "  ·  #" + id)
            .prop("subtitle", created + " UTC  ·  " + (parent ? "Parent #" + parent : "First revision"))
            .prop("detail", scenario(draft)).on("select", open(draft, id))
        )
      )
  )
}

function communityPanel(h: H, model: Model) {
  if (model.communityError) return note(h, model.communityError, { color: "danger" })
  if (!model.community) return note(h, "Reading bundled cups…")
  return h.col.style({ w: "full", grow: 1, minH: 0, gap: 12, scroll: "y" }).children(
    note(h, "Choose a cup to open an unsaved local copy."),
    ...model.community.map(({ id, author, source, snapshot, draft }, i) =>
      h.col.key("cup-" + i).style({ w: "full", gap: 4 }).children(
        h.kit.listRow.key("community-" + i).prop("label", draft.name).prop("subtitle", author + "  ·  " + id)
          .prop("detail", scenario(draft)).on("select", Msg.Open({ draft, id: null })),
        note(h, source, { selectable: true }), note(h, "Snapshot  " + snapshot, { selectable: true })
      )
    )
  )
}

export function deleteFormat(h: H, model: Model) {
  const deletion = model.deletion
  if (!deletion) return null
  const { name, ids, busy, error } = deletion
  const revisions = ids.length === 1 ? "its only revision" : "all " + ids.length + " revisions and branches"
  const unsaved = !!model.saved && ids.includes(model.saved.id) && !same(model.saved.draft, inputs(model.editor))
  return h.kit.sheet.key("delete-sheet").prop("open", true).prop("title", "Delete " + (name || "Untitled cup") + "?")
    .prop("description", "Studio removes " + revisions + " from this device. You cannot undo this.")
    .prop("width", 420).on("close", Msg.DeleteFormat({ id: null })).children(
      error ? note(h, error, { role: "alert", color: "danger", lines: 3, selectable: true }) : null,
      unsaved ? note(h, "Your unsaved rule changes are also lost. An export contains only saved revisions.", { color: "warning", lines: 2 }) : null,
      note(h, "To keep a copy, export the project first.", { lines: 2 }),
      h.row.style(center).children(
        h.spacer,
        h.kit.button.key("cancel-delete").prop("label", "Cancel").prop("variant", "ghost").prop("size", "large")
          .prop("disabled", busy).on("press", Msg.DeleteFormat({ id: null })),
        h.kit.button.key("confirm-delete").prop("label", busy ? "Deleting…" : "Delete format").prop("variant", "danger")
          .prop("size", "large").prop("disabled", busy).on("press", Msg.ConfirmDelete())
      )
    )
}

export function library(h: H, model: Model) {
  if (!model.library) return null
  if (model.library === "Import") {
    return h.kit.sheet.key("import-sheet").prop("open", true).prop("title", "Import rules")
      .prop("width", 440).on("close", Msg.Close()).children(
        ...ImportKind.literals.map(kind =>
          h.kit.button.key("from-" + kind).prop("label", titles[kind] + "…").prop("size", "large")
            .prop("disabled", model.exchanging).on("press", Msg.Import({ kind }))
        ),
        model.exchange ? note(h, model.exchange, { role: "status", lines: 4 }) : null
      )
  }
  return h.kit.sheet.key("library").prop("open", true).prop("title", "Formats and history")
    .prop("description", model.library === "PvPRank"
      ? "Import rules into a local copy. Studio calculates new rankings with its own game data."
      : "Open a revision and save your changes as a new branch. Run rankings to compare.")
    .prop("width", 650).on("close", Msg.Close()).children(
      h.kit.tabs.key("library-tabs").prop("label", "Formats and history").prop("fit", true).prop("value", model.library)
        .prop("options", tabs.map(value => ({ value, label: value, disabled: model.exchanging || (value === "Export" && model.screen !== "workspace") })))
        .on("change", value => Msg.LibraryTab({ tab: tabs.find(t => t === value) ?? "Local" })),
      // Keep the tab targets stationary while lists load and previews change height.
      h.col.key("library-panel-" + model.library).style({
        w: "full", h: 352, gap: 12, enter: "fade:0.3 spring:0.16", exit: "none"
      }).children(
        model.library === "Local" ? localPanel(h, model) :
          model.library === "Community" ? communityPanel(h, model) :
          model.library === "PvPRank" ? pvprankPanel(h, model) : exportsPanel(h, model),
        model.exchange ? note(h, model.exchange, { role: "status", selectable: true, lines: 4, help: model.exchange }) : null
      )
    )
}
