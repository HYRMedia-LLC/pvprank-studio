import { Command } from "effect/ui"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { component, RuneCommand, RuneHostFn, RuneFiles } from "@just-be/effect-rune"
import {
  Draft, type Editor, Model, Msg, Report, Revisions, Suggestions, edit, initial, inputs, same, searchField, willpower
} from "./model.ts"
import { view } from "./view.ts"

const analyze = RuneHostFn.make("analyze", { args: Draft, success: Report })
const optimize = RuneHostFn.make("optimize", { args: Draft, success: Suggestions })
const saveInput = { draft: Draft, parent: S.NullOr(S.String) }
const save = RuneHostFn.make("save", { args: S.Struct(saveInput), success: S.String })
const fromSettings = RuneHostFn.make("importPvpoke", { args: S.String, success: Draft })
const toSettings = RuneHostFn.make("exportPvpoke", { args: Draft, success: S.String })
const history = RuneHostFn.make("history", { args: S.Null, success: Revisions })

const args = { draft: Draft, version: S.Number }
const Rank = Command.make("studio/Rank", { args }, ({ draft, version }) =>
  analyze(draft).pipe(
    Effect.map(report => Msg.Ranked({ version, report, time: new Date().toTimeString().slice(0, 8) })),
    Effect.catch(e => Effect.succeed(Msg.Failed({ version, message: e.message })))
  )
)
const Optimize = Command.make("studio/Optimize", { args }, ({ draft, version }) =>
  optimize(draft).pipe(
    Effect.map(suggestions => Msg.Optimized({ version, suggestions })),
    Effect.catch(e => Effect.succeed(Msg.Failed({ version, message: e.message })))
  )
)
const Save = Command.make("studio/Save", { args: saveInput }, ({ draft, parent }) =>
  save({ draft, parent }).pipe(
    Effect.map(id => Msg.Saved({ revision: { id, draft } })),
    Effect.catch(e => Effect.succeed(Msg.SaveFailed({ message: e.message })))
  )
)
const History = Command.make("studio/History", { args: {} }, () =>
  history(null).pipe(
    Effect.map(revisions => Msg.Listed({ revisions })),
    Effect.catch(e => Effect.succeed(Msg.ListFailed({ message: e.message })))
  )
)

const filters = [["JSON", ["json"]]] as const
const Import = Command.make("studio/Import", { args: {} }, () =>
  Effect.gen(function*() {
    const path = yield* RuneFiles.openDialog({ title: "Import PvPoke settings", filters })
    if (!path) return Msg.Exchanged({ message: "" })
    const draft = yield* fromSettings(yield* RuneFiles.readText(path))
    return Msg.Open({ draft, id: null })
  }).pipe(Effect.catch(e => Effect.succeed(Msg.Exchanged({ message: "Import failed. " + e.message }))))
)
const Export = Command.make("studio/Export", { args: { draft: Draft } }, ({ draft }) =>
  Effect.gen(function*() {
    const json = yield* toSettings(draft)
    const path = yield* RuneFiles.saveDialog({ title: "Export PvPoke settings", fileName: "cup.json", filters })
    if (!path) return Msg.Exchanged({ message: "" })
    yield* RuneFiles.writeText(path, json)
    return Msg.Exchanged({ message: "Saved PvPoke settings." })
  }).pipe(Effect.catch(e => Effect.succeed(Msg.Exchanged({ message: "Export failed. " + e.message }))))
)

function change(model: Model, editor: Editor): Model {
  return {
    ...model, editor, editingMoves: null, exchange: "", past: [...model.past.slice(-99), model.editor], future: [],
    version: model.version + 1, job: null, suggestions: null, error: "", saveError: ""
  }
}

export const Studio = component({ name: "Studio", model: Model, message: Msg }).make({
  init: $ => $.set(initial).run(Rank.make({ draft: willpower, version: initial.version })),
  update: {
    ChooseMoves: ({ model }, { moves }) => ({ ...model, editingMoves: moves }),
    Import: $ => $.evolve({ exchange: "Select a PvPoke settings file." }).run(Import.make({})),
    Export: $ => $.evolve({ exchange: "Preparing PvPoke settings…" }).run(Export.make({ draft: inputs($.model.editor) })),
    Exchanged: ({ model }, { message }) => ({ ...model, exchange: message }),
    Edit: ({ model }, { editor }) => change(model, editor),
    Undo: ({ model }) => {
      const editor = model.past.at(-1)
      return !editor ? model : {
        ...change(model, editor), past: model.past.slice(0, -1), future: [model.editor, ...model.future]
      }
    },
    Redo: ({ model }) => {
      const editor = model.future[0]
      return !editor ? model : { ...change(model, editor), future: model.future.slice(1) }
    },
    Run: $ => {
      if ($.model.job) return $.model
      const version = $.model.version + 1
      return $.evolve({ version, job: "analyze", error: "" })
        .run(Rank.make({ draft: inputs($.model.editor), version }))
    },
    Ranked: ({ model }, { version, report, time }) => {
      if (model.version !== version) return model
      const draft = inputs(model.editor)
      const { run } = model
      const baseline = model.locked || !run || same(run.draft, draft) ? model.baseline : run
      const selected = report.rows.find(row => row.id === model.selected) ?? report.rows[0]
      return {
        ...model, round: 1, page: 0, matchPage: 0, job: null, run: { draft, report, time }, baseline, selected: selected?.id ?? "",
        opponent: "", matchQuery: "", matchFilter: "All" as const
      }
    },
    Optimize: $ => {
      if ($.model.job) return $.model
      const version = $.model.version + 1
      return $.evolve({ version, job: "optimize", error: "", suggestions: null })
        .run(Optimize.make({ draft: inputs($.model.editor), version }))
    },
    Optimized: ({ model }, { version, suggestions }) =>
      model.version === version ? { ...model, suggestions, job: null } : model,
    Failed: ({ model }, { version, message }) =>
      model.version !== version ? model : {
        ...model, job: null,
        error: (model.job === "optimize" ? "Optimization failed. " : "Analysis failed. ") + message
      },
    Save: $ => $.model.saving ? $.model : $.evolve({ saving: true, saveError: "" })
      .run(Save.make({ draft: inputs($.model.editor), parent: $.model.saved?.id ?? null })),
    Saved: ({ model }, { revision }) => ({ ...model, saved: revision, saving: false }),
    SaveFailed: ({ model }, { message }) => ({ ...model, saving: false, saveError: message }),
    History: $ => $.evolve({ library: "loading", libraryError: "" }).run(History.make({})),
    Listed: ({ model }, { revisions }) => model.library === "closed" ? model :
      { ...model, revisions, library: "open" as const },
    ListFailed: ({ model }, { message }) => model.library === "closed" ? model :
      { ...model, library: "open" as const, libraryError: message },
    Open: ({ model }, { draft, id }) => ({
      ...change(model, edit(draft)), library: "closed" as const, tab: "Rankings" as const, query: "", page: 0,
      typeFilter: "types" as const, saved: id ? { draft, id } : null
    }),
    Close: ({ model }) => ({ ...model, library: "closed" as const }),
    Pin: ({ model }) => ({ ...model, baseline: model.run, locked: true }),
    Unpin: ({ model }) => ({ ...model, locked: false }),
    PickTab: ({ model }, { tab }) => ({ ...model, tab, page: 0 }),
    FilterTypes: ({ model }, { filter }) => ({ ...model, typeFilter: filter }),
    Round: ({ model }, { round }) => ({ ...model, round }),
    Page: ({ model }, { page }) => ({ ...model, page }),
    MatchPage: ({ model }, { page }) => ({ ...model, matchPage: page, opponent: "" }),
    Search: ({ model }, { text }) => ({ ...model, query: text, page: 0 }),
    Find: $ => $.evolve({ tab: "Rankings" }).run(RuneCommand.focus(searchField, () => Msg.Focused())),
    Focused: ({ model }) => model,
    Inspect: ({ model }, { id }) => ({
      ...model, selected: id, opponent: "", matchPage: 0, matchQuery: "", matchFilter: "All" as const,
      inspector: { ...model.inspector, open: true }
    }),
    SearchMatches: ({ model }, { text }) => ({ ...model, matchQuery: text, matchPage: 0, opponent: "" }),
    FilterMatches: ({ model }, { filter }) => ({ ...model, matchFilter: filter, matchPage: 0, opponent: "" }),
    Match: ({ model }, { id, opponent }) => ({
      ...model, selected: id, opponent, inspector: { ...model.inspector, open: true },
      ...(model.tab === "Balance" ? { matchPage: 0, matchQuery: "", matchFilter: "All" as const } : {})
    }),
    Resize: ({ model }, { pane, width, open }) => ({ ...model, [pane]: { width, open } })
  },
  view
})
