import { Command, Subscription } from "effect/ui"
import * as Stream from "effect/Stream"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { component, RuneCommand, RuneHostFn, RunePrefs } from "@just-be/effect-rune"
import {
  Draft, type Editor, type UndoStep, Model, Msg, Progress, Report, Revisions, Suggestions, disconnected, edit, projectRoots, fitsBothPanes, gardevoirExample, initial, inputs, same, searchField, Appearance, Pokemon, ids, named, blank
} from "./model.ts"
import { CheckUpdates, ReleaseNotes, RestartStudio, installing, updateBusy, installBlock } from "./updates.ts"
import { Connect, Prepare, Request, Visit, ready } from "./publish.ts"
import { BrowsePublished, FetchFormat } from "./pvprank.ts"
import { Browse, Export, Import, SaveSearch } from "./library.ts"
import { CheckRules, applied, validate } from "./tools.ts"
import { focusRule } from "./rules.ts"
import { view } from "./view.ts"

const applyTheme = RuneHostFn.make("appearance", { args: Appearance, success: S.Null })
const SetTheme = Command.make("studio/SetTheme", { args: { choice: S.NullOr(Appearance) } }, ({ choice }) =>
  Effect.gen(function*() {
    const theme = choice ?? (yield* RunePrefs.get("appearance", Appearance)) ?? "System"
    yield* applyTheme(theme)
    if (choice) yield* RunePrefs.set("appearance", choice)
    return Msg.Themed({ theme, error: "" })
  }).pipe(Effect.catch(e => Effect.succeed(Msg.Themed({ theme: choice ?? "System", error: e.message }))))
)
const pokemon = RuneHostFn.make("pokemon", { args: S.Null, success: Pokemon })
const LoadPokemon = Command.make("studio/LoadPokemon", { args: {} }, () =>
  pokemon(null).pipe(
    Effect.map(pokemon => Msg.PokemonLoaded({ pokemon })),
    Effect.catch(() => Effect.succeed(Msg.PokemonLoaded({ pokemon: [] })))
  )
)
const Eligibility = Command.make("studio/Eligibility", { args: { draft: Draft, id: S.Number } }, ({ draft, id }) =>
  validate(named(draft)).pipe(
    Effect.map(count => Msg.Eligible({ id, count, error: "" })),
    Effect.catch(e => Effect.succeed(Msg.Eligible({ id, count: null, error: e.message })))
  )
)
const analyze = RuneHostFn.make("analyze", { args: Draft, success: Report })
const optimize = RuneHostFn.stream("optimize", {
  args: S.Struct({ draft: Draft, version: S.Number }),
  item: S.Union([Progress, S.Tuple([Report, Suggestions])]), error: S.String
})
const stopSearch = RuneHostFn.make("stopSearch", { args: S.Number, success: S.Null })
const saveInput = { draft: Draft, parent: S.NullOr(S.String) }
const save = RuneHostFn.make("save", { args: S.Struct(saveInput), success: S.String })
const history = RuneHostFn.make("history", { args: S.Null, success: Revisions })
const deleteProject = RuneHostFn.make("deleteProject", { args: S.String, success: S.Number })

const args = { draft: Draft, version: S.Number }
const Rank = Command.make("studio/Rank", { args }, ({ draft, version }) =>
  analyze(draft).pipe(
    Effect.map(report => Msg.Ranked({ version, report, suggestions: null, time: new Date().toTimeString().slice(0, 8) })),
    Effect.catch(e => Effect.succeed(Msg.Failed({ version, message: e.message })))
  )
)
const search = (draft: Draft, version: number) =>
  optimize({ draft, version }).pipe(
    Stream.map(item => "tested" in item
      ? Msg.SearchProgress({ version, progress: item })
      : Msg.Ranked({ version, report: item[0], suggestions: item[1], time: new Date().toTimeString().slice(0, 8) })),
    Stream.catch(e => Stream.succeed(Msg.Failed({ version, message: typeof e === "string" ? e : e.message })))
  )
const StopSearch = Command.make("studio/StopSearch", { args: { version: S.Number } }, ({ version }) =>
  stopSearch(version).pipe(
    Effect.as(Msg.StopSent()),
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

const Delete = Command.make("studio/Delete", { args: { id: S.String } }, ({ id }) =>
  deleteProject(id).pipe(
    Effect.as(Msg.Deleted()),
    Effect.catch(e => Effect.succeed(Msg.DeleteFailed({ message: e.message })))
  )
)

function cannotSwitch(model: Model) {
  return model.saving || model.exchanging || model.updates.open || model.tool || model.editingMoves ||
    model.publication.busy || model.job === "optimize"
}

function previousRun({ run, previous }: Model, draft: Draft) {
  return run && !same(run.draft, draft) ? run : previous
}

function currentRevision({ saved, editor }: Model) {
  return saved && same(saved.draft, inputs(editor)) ? saved.id : null
}

function step(model: Model, crossProject: boolean): UndoStep {
  return crossProject ? { editor: model.editor, project: model.saved } : { editor: model.editor }
}

function invalidate(model: Model, editor: Editor): Model {
  const ruleSection = model.ruleSection === "gardevoir" && !gardevoirExample(inputs(editor).types)
    ? null : model.ruleSection
  return {
    ...model, publication: { ...model.publication, proposal: null, confirming: false, error: "" },
    editor, appliedTrial: null, editingMoves: null, exchange: "", ruleSection,
    version: model.version + 1, job: null, suggestions: null, progress: null, stopping: false, error: "", saveError: ""
  }
}

function change(model: Model, editor: Editor, crossProject = false): Model {
  return {
    ...invalidate(model, editor),
    past: [...model.past.slice(-99), step(model, crossProject)], future: []
  }
}

export const Studio = component({ name: "Studio", model: Model, message: Msg }).make({
  init: $ => $.set(initial).run(History.make({})).run(Browse.make({}))
    .run(LoadPokemon.make({})).run(SetTheme.make({ choice: null })),
  update: {
    NewFormat: $ => cannotSwitch($.model)
      ? $.model : $.evolve({ screen: "league", sidebar: { ...$.model.sidebar, open: true }, library: null, setup: blank, setupError: "", eligible: null }),
    BackLeague: $ => $.evolve({ screen: "league" }),
    Resume: $ => $.model.hasCup ? $.evolve({ screen: "workspace" }) : $.model,
    Setup: ($, { draft }) => {
      const id = $.model.setupId + 1
      return $.evolve({ screen: "setup", setup: draft, setupId: id, eligible: null, setupError: "" })
        .run(Eligibility.make({ draft, id }))
    },
    SetupName: ($, { name }) => $.evolve({ setup: { ...$.model.setup, name } }),
    Eligible: ($, { id, count, error }) => id === $.model.setupId
      ? $.evolve({ eligible: count, setupError: error }) : $.model,
    Theme: ($, { theme }) => $.run(SetTheme.make({ choice: theme })),
    Themed: ($, { theme, error }) => $.evolve({ theme, themeError: error }),
    SidebarSearch: ($, { text }) => $.evolve({ sidebarQuery: text }),
    PokemonLoaded: ($, { pokemon }) => {
      const counts = new Map<string, number>()
      for (const p of pokemon) counts.set(p.name, (counts.get(p.name) ?? 0) + 1)
      return $.evolve({ pokemon: pokemon.map(p =>
        counts.get(p.name) === 1 ? p : { ...p, name: p.name + " (" + p.id + ")" }
      ) })
    },
    SpeciesKind: ($, { kind }) => $.evolve({ speciesKind: kind, speciesQuery: "", speciesIndex: 0 }),
    SpeciesQuery: ($, { text }) => $.evolve({ speciesQuery: text, speciesIndex: 0 }),
    SpeciesIndex: ($, { index }) => $.evolve({ speciesIndex: index }),
    ToggleSpecies: ({ model }, { id }) => {
      const { speciesKind, editor } = model
      const list = ids(editor[speciesKind])
      const next = list.includes(id) ? list.filter(item => item !== id) : [...list, id]
      return { ...change(model, { ...editor, [speciesKind]: next.join(", ") }), speciesQuery: "", speciesIndex: 0 }
    },
    Updates: ({ model }, { open }) => model.updates.stage === "installing" || model.library || model.tool || model.editingMoves ? model :
      { ...model, updates: { ...model.updates, open } },
    Previews: ({ model }, { include }) => updateBusy(model) ? model :
      { ...model, updates: { ...initial.updates, open: true, previews: include } },
    CheckUpdates: $ => {
      const u = $.model.updates
      if (updateBusy($.model)) return $.model
      return $.evolve({ updates: { ...u, stage: "checking", offer: null, message: "" } })
        .run(CheckUpdates.make({ previews: u.previews }))
    },
    CheckedUpdates: ({ model }, { offer }) => ({
      ...model, updates: { ...model.updates, offer, stage: offer ? "available" : "current" }
    }),
    ReleaseNotes: $ => $.run(ReleaseNotes.make({ version: $.model.updates.offer?.version ?? "" })),
    InstallUpdate: ({ model }) => model.updates.stage !== "available" || !model.updates.offer?.supported || installBlock(model)
      ? model : { ...model, updates: { ...model.updates, stage: "installing", percent: 0 } },
    Downloaded: ({ model }, { percent }) => ({ ...model, updates: { ...model.updates, percent } }),
    Installed: ({ model }, { message }) => ({ ...model, updates: { ...model.updates, stage: "installed", message } }),
    RestartStudio: $ => $.model.mac && $.model.updates.stage === "installed" && !installBlock($.model)
      ? $.run(RestartStudio.make({})) : $.model,
    RestartFailed: ({ model }, { message }) => ({ ...model, updates: { ...model.updates, stage: "restartFailed", message } }),
    UpdateFailed: ({ model }, { message }) => ({ ...model, updates: { ...model.updates, stage: "error", message } }),
    Prepare: $ => {
      const { publication, editor, version } = $.model
      if (publication.busy) return $.model
      return $.evolve({ publication: { ...publication, busy: true, error: "", confirming: false, proposal: null } })
        .run(Prepare.make({ draft: inputs(editor), version, revision: currentRevision($.model) }))
    },
    Prepared: ({ model }, { proposal, version }) => ({
      ...model, publication: { ...model.publication, busy: false, proposal: version === model.version ? proposal : null }
    }),
    Adopt: $ => {
      const { proposal, busy } = $.model.publication
      if (!proposal?.[0] || busy || $.model.job) return $.model
      const next = change($.model, edit(proposal[1]))
      return $.set({ ...next, job: "analyze", publication: { ...next.publication, proposal: [false, proposal[1], null] } })
        .run(Rank.make({ draft: proposal[1], version: next.version }))
    },
    Connect: $ => {
      const p = $.model.publication
      if (p.busy || p.remote.stage !== "disconnected") return $.model
      return $.evolve({ publication: { ...p, error: "", busy: true } }).run(Connect.make({}))
    },
    Pairing: ({ model }, { code }) => ({ ...model, publication: { ...model.publication, code, busy: false } }),
    RemoteAction: ($, { action }) => {
      const { publication: p, saved } = $.model
      const { remote, slug } = p
      if (p.busy || (action === "stage" && (!ready($.model) || !["connected", "draft"].includes(remote.stage))) ||
        (action === "publish" && (!p.confirming || !ready($.model) || remote.stage !== "review"))) return $.model
      const staged = action === "stage" ? saved!.id : p.staged
      const setId = remote.stage === "review" ? remote.setId : ""
      return $.evolve({ publication: { ...p, staged, error: "", busy: true, confirming: false } })
        .run(Request.make({ revision: staged, command: { action, slug, setId } }))
    },
    RemoteResult: ({ model }, { remote }) => {
      const p = model.publication
      const proposal = remote.stage === "published" && p.proposal && p.staged === model.saved?.id ?
        [p.proposal[0], p.proposal[1], remote.slug] as const : p.proposal
      return { ...model, publication: remote.stage === "disconnected" ? { ...disconnected, proposal: p.proposal } :
        { ...p, proposal, remote, busy: false, code: "", confirming: false } }
    },
    PublishError: ({ model }, { message }) => ({
      ...model, publication: { ...model.publication, busy: false, error: message, confirming: false }
    }),
    Slug: ({ model }, { text }) => ({ ...model, publication: { ...model.publication, slug: text, confirming: false } }),
    Confirm: ({ model }, { open }) => ({ ...model, publication: { ...model.publication, confirming: open } }),
    Visit: ($, { path }) => $.run(Visit.make({ path })),
    ChooseMoves: ({ model }, { moves }) => ({ ...model, editingMoves: moves }),
    ImportRules: $ => $.evolve({ library: "Import", exchange: "", formatPreview: null }),
    Import: ($, { kind }) => $.evolve({ exchanging: true, exchange: "Select a file." }).run(Import.make({ kind })),
    BrowsePublished: $ => $.evolve({ exchanging: true, exchange: "Loading public formats…" }).run(BrowsePublished.make({})),
    PublishedLoaded: ({ model }, { entries }) => ({ ...model, published: entries, exchanging: false, exchange: "" }),
    Link: ({ model }, { text }) => ({ ...model, link: text, exchange: "" }),
    FetchFormat: ($, { link }) => $.evolve({ exchanging: true, exchange: "Loading format…" }).run(FetchFormat.make({ link })),
    FormatLoaded: ($, { preview }) => $.evolve({ library: "PvPRank", formatPreview: preview, exchanging: false, exchange: "" }),
    BackToFormats: ({ model }) => ({ ...model, formatPreview: null, exchange: "" }),
    Export: ($, { kind }) => {
      const draft = inputs($.model.editor)
      const revision = currentRevision($.model)
      return $.evolve({ exchanging: true, exchange: "Preparing export…", preview: "" })
        .run(Export.make({ draft, kind, revision }))
    },
    Preview: ({ model }, { text }) => ({ ...model, preview: text, exchange: "", exchanging: false }),
    SaveSearch: $ => $.evolve({ exchanging: true, exchange: "Choose a location." })
      .run(SaveSearch.make({ text: $.model.preview })),
    Exchanged: ({ model }, { message }) => ({ ...model, exchange: message, exchanging: false }),
    Tools: ({ model }) => model.updates.open || model.library || model.editingMoves || model.tool ? model : {
      ...model, tool: "Eligibility" as const, result: null, fields: {
        ...model.fields, level: String(model.editor.levelCap ?? 50), json: JSON.stringify(model.editor.advanced ?? {}, null, 2)
      }
    },
    ToolTab: ({ model }, { tab }) => model.checking ? model : { ...model, tool: tab, result: null },
    ToolFields: ({ model }, { fields }) => ({ ...model, fields, result: null }),
    CheckRules: $ => {
      const { tool, editor, fields, checking } = $.model
      return !tool || checking ? $.model :
        $.evolve({ checking: true, result: null }).run(CheckRules.make({ tool, editor, fields }))
    },
    Checked: ({ model }, { result }) => ({ ...model, result, checking: false }),
    Applied: ({ model }, { editor, count }) => ({
      ...(same(inputs(editor), inputs(model.editor)) ? model : change(model, editor)),
      result: applied(count), checking: false
    }),
    Edit: ({ model }, { editor }) => model.updates.open ? model : change(model, editor),
    Undo: ({ model }) => {
      const target = model.past.at(-1)
      if (!target || model.updates.open || model.saving || model.library || model.tool) return model
      const crossing = target.project !== undefined
      return {
        ...invalidate(model, target.editor), saved: crossing ? target.project : model.saved,
        past: model.past.slice(0, -1), future: [step(model, crossing), ...model.future]
      }
    },
    Redo: ({ model }) => {
      const target = model.future[0]
      if (!target || model.updates.open || model.saving || model.library || model.tool) return model
      return {
        ...change(model, target.editor, target.project !== undefined),
        saved: target.project === undefined ? model.saved : target.project, future: model.future.slice(1)
      }
    },
    Run: $ => {
      if ($.model.job) return $.model
      const version = $.model.version + 1
      return $.evolve({ version, job: "analyze", error: "" })
        .run(Rank.make({ draft: inputs($.model.editor), version }))
    },
    Ranked: ({ model }, { version, report, time, suggestions }) => {
      if (model.version !== version) return model
      const draft = inputs(model.editor)
      const previous = previousRun(model, draft)
      const selected = report.rows.find(row => row.id === model.selected) ?? report.rows[0]
      return {
        ...model, suggestions, progress: null, stopping: false, round: 1, page: 0, matchPage: 0, job: null, run: { draft, report, time }, previous, selected: selected?.id ?? "",
        opponent: "", matchQuery: "", matchFilter: "All" as const
      }
    },
    Optimize: $ => {
      if ($.model.job) return $.model
      const version = $.model.version + 1
      return $.evolve({ version, tab: "Optimize", job: "optimize", error: "", suggestions: null,
        progress: null, stopping: false, trialIndex: 0, appliedTrial: null, showTargets: false })
    },
    SearchProgress: ($, { version, progress }) => $.model.version === version && $.model.job === "optimize"
      ? $.evolve({ progress }) : $.model,
    StopSearch: $ => $.model.job === "optimize" && !$.model.stopping
      ? $.evolve({ stopping: true }).run(StopSearch.make({ version: $.model.version })) : $.model,
    StopSent: ({ model }) => model,
    ToggleTargets: $ => $.evolve({ showTargets: !$.model.showTargets }),
    SelectTrial: ($, { index }) => $.evolve({ trialIndex: index }),
    TryEdit: ($, { index }) => {
      const suggestions = $.model.suggestions
      const trial = suggestions?.trials[index]
      if ($.model.job || !trial || !suggestions) return $.model
      const next = change($.model, edit(trial.draft))
      const { edits, retainedSpecies, species } = trial
      const appliedTrial = { edits, retainedSpecies, species, originalSpecies: suggestions.originalSpecies }
      return $.set({ ...next, tab: "Balance", job: "analyze", query: "", appliedTrial })
        .run(Rank.make({ draft: trial.draft, version: next.version }))
    },
    Failed: ({ model }, { version, message }) =>
      model.version !== version ? model : {
        ...model, job: null, progress: null, stopping: false,
        error: (model.job === "optimize" ? "Optimization failed. " : "Analysis failed. ") + message
      },
    Save: ($, { asNew }) => $.model.saving || $.model.library || $.model.tool ? $.model : $.evolve({ saving: true, saveError: "" })
      .run(Save.make({ draft: inputs($.model.editor), parent: asNew ? null : $.model.saved?.id ?? null })),
    Saved: ($, { revision }) => $.evolve({ saved: revision, saving: false }).run(History.make({})),
    SaveFailed: ({ model }, { message }) => ({ ...model, saving: false, saveError: message }),
    History: $ => cannotSwitch($.model) || $.model.library ? $.model :
      $.evolve({ library: "Local", formatPreview: null, link: "", libraryError: "", revisions: null, libraryQuery: "", exchange: "", preview: "" })
        .run(History.make({})),
    Listed: ({ model }, { revisions }) => ({ ...model, revisions }),
    DeleteFormat: ({ model }, { id }) => {
      if (!id) return model.deletion?.busy ? model : { ...model, deletion: null }
      const { revisions } = model
      const revision = revisions?.find(r => r.id === id)
      if (!revisions || !revision || model.deletion || cannotSwitch(model) || model.library) return model
      const roots = projectRoots(revisions)
      const root = roots.get(id)
      const ids = revisions.filter(r => roots.get(r.id) === root).map(r => r.id)
      return { ...model, deletion: { id, name: revision.draft.name, ids, busy: false, error: "" } }
    },
    ConfirmDelete: $ => {
      const deletion = $.model.deletion
      if (!deletion || deletion.busy) return $.model
      return $.evolve({ deletion: { ...deletion, busy: true, error: "" } }).run(Delete.make({ id: deletion.id }))
    },
    Deleted: $ => {
      const { deletion, saved } = $.model
      const open = saved && deletion?.ids.includes(saved.id)
      const closed = open ? {
        ...invalidate($.model, edit(blank)), screen: "league" as const, hasCup: false, saved: null,
        past: [], future: [], run: null, previous: null, pinned: null, setup: blank,
        sidebar: { ...$.model.sidebar, open: true }
      } : $.model
      const revisions = $.model.revisions?.filter(r => !deletion?.ids.includes(r.id)) ?? null
      return $.set({ ...closed, deletion: null, revisions }).run(History.make({}))
    },
    DeleteFailed: ({ model }, { message }) => model.deletion
      ? { ...model, deletion: { ...model.deletion, busy: false, error: "Delete failed. " + message } } : model,
    ListFailed: ({ model }, { message }) => ({ ...model, libraryError: message }),
    LibraryTab: ($, { tab }) => {
      if ($.model.exchanging) return $.model
      const next = $.evolve({ library: tab, exchange: "", communityError: "" })
      return tab === "Community" && !$.model.community ? next.run(Browse.make({})) : next
    },
    LibrarySearch: ({ model }, { text }) => ({ ...model, libraryQuery: text }),
    CommunityLoaded: ({ model }, { cups }) => ({ ...model, community: cups }),
    CommunityFailed: ({ model }, { message }) => ({ ...model, communityError: message }),
    Open: ($, { draft, id }) => {
      const model = $.model
      if (model.saving || model.job === "optimize") return model
      const next = change(model, edit(draft), true)
      const opening = $.set({
        ...next, screen: "workspace", hasCup: true, past: model.hasCup ? next.past : [],
        library: null, exchanging: false, tab: "Rankings", query: "", page: 0, selected: "",
        run: null, previous: id ? previousRun(model, draft) : null, pinned: id ? model.pinned : null,
        job: "analyze", details: false,
        inspector: { ...model.inspector, open: true }, speciesKind: "bans", speciesQuery: "", speciesIndex: 0,
        typeFilter: "types", ruleSection: null, saved: id ? { draft, id } : null
      }).run(Rank.make({ draft, version: next.version }))
      return id ? opening.run(History.make({})) : opening
    },
    Close: ({ model }) => model.checking || model.exchanging ? model : { ...model, library: null, tool: null },
    Pin: ({ model }) => ({ ...model, pinned: model.run }),
    Unpin: ({ model }) => ({
      ...model, pinned: null,
      ...(model.matchFilter === "Flips" && !model.previous?.report.rows.some(row => row.id === model.selected)
        ? { matchFilter: "All" as const, matchPage: 0 } : {})
    }),
    PickTab: ($, { tab }) => {
      const { editor, version, publication: p } = $.model
      if (tab !== "Publish" || p.busy || p.proposal) return $.evolve({ tab, page: 0 })
      return $.evolve({ tab, page: 0, publication: { ...p, busy: true, error: "" } })
        .run(Prepare.make({ draft: inputs(editor), version, revision: currentRevision($.model) }))
    },
    RuleSection: ($, { section }) => $.evolve({ ruleSection: section }).run(focusRule($.model.ruleSection, section)),
    FilterTypes: ({ model }, { filter }) => ({ ...model, typeFilter: filter }),
    Round: ({ model }, { round }) => ({ ...model, round }),
    Page: ({ model }, { page }) => ({ ...model, page }),
    MatchPage: ({ model }, { page }) => ({ ...model, matchPage: page, opponent: "" }),
    Search: ({ model }, { text }) => ({ ...model, query: text, page: 0 }),
    Find: $ => $.evolve({ tab: "Rankings" }).run(RuneCommand.focus(searchField, () => Msg.Focused())),
    Focused: ({ model }) => model,
    Inspect: ({ model }, { id }) => ({
      ...model, details: true, selected: id, opponent: "", matchPage: 0, matchQuery: "", matchFilter: "All" as const,
      inspector: { ...model.inspector, open: true }
    }),
    SearchMatches: ({ model }, { text }) => ({ ...model, matchQuery: text, matchPage: 0, opponent: "" }),
    FilterMatches: ({ model }, { filter }) => ({ ...model, matchFilter: filter, matchPage: 0, opponent: "" }),
    Match: ({ model }, { id, opponent }) => ({
      ...model, details: true, selected: id, opponent, inspector: { ...model.inspector, open: true },
      ...(model.tab === "Balance" ? { matchPage: 0, matchQuery: "", matchFilter: "All" as const } : {})
    }),
    Window: ({ model }, { width, mac }) => ({ ...model, width, mac }),
    HideDetails: $ => $.evolve({ details: false }),
    Resize: ({ model }, { pane, width, open }) => {
      const next = { ...model, [pane]: { width, open }, details: model.details && (pane !== "inspector" || open) }
      return pane === "sidebar" && open && !fitsBothPanes(next)
        ? { ...next, details: false, inspector: { ...model.inspector, open: false } }
        : next
    }
  },
  subscriptions: ({ model }) => [
    model.updates.stage === "installing" && model.updates.offer !== null &&
      Subscription.make("install-update", installing(model.updates.offer)),
    model.job === "optimize" && Subscription.make(`optimize-${model.version}`, search(inputs(model.editor), model.version))
  ],
  view
})
