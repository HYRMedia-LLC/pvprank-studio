import { Command, Subscription } from "effect/ui"
import * as Stream from "effect/Stream"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { component, RuneCommand, RuneHostFn } from "@just-be/effect-rune"
import {
  Draft, type Editor, type UndoStep, Model, Msg, Progress, Report, Revisions, Suggestions, disconnected, edit, fitsBothPanes, gardevoirExample, initial, inputs, same, searchField, willpower
} from "./model.ts"
import { CheckUpdates, ReleaseNotes, installing, updateBusy, installBlock } from "./updates.ts"
import { Connect, Prepare, Request, Visit, ready } from "./publish.ts"
import { BrowsePublished, FetchFormat } from "./pvprank.ts"
import { Browse, Export, Import, SaveSearch } from "./library.ts"
import { CheckRules, applied } from "./tools.ts"
import { focusRule } from "./rules.ts"
import { view } from "./view.ts"

const analyze = RuneHostFn.make("analyze", { args: Draft, success: Report })
const optimize = RuneHostFn.stream("optimize", {
  args: S.Struct({ draft: Draft, version: S.Number }),
  item: S.Union([Progress, S.Tuple([Report, Suggestions])]), error: S.String
})
const stopSearch = RuneHostFn.make("stopSearch", { args: S.Number, success: S.Null })
const saveInput = { draft: Draft, parent: S.NullOr(S.String) }
const save = RuneHostFn.make("save", { args: S.Struct(saveInput), success: S.String })
const history = RuneHostFn.make("history", { args: S.Null, success: Revisions })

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
    editor, editingMoves: null, exchange: "", ruleSection,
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
  init: $ => $.set(initial).run(Rank.make({ draft: willpower, version: initial.version })),
  update: {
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
    Import: ($, { kind }) => $.evolve({ exchanging: true, exchange: "Select a file." }).run(Import.make({ kind })),
    BrowsePublished: $ => $.evolve({ exchanging: true, exchange: "Loading public formats…" }).run(BrowsePublished.make({})),
    PublishedLoaded: ({ model }, { entries }) => ({ ...model, published: entries, exchanging: false, exchange: "" }),
    Link: ({ model }, { text }) => ({ ...model, link: text, exchange: "" }),
    FetchFormat: ($, { link }) => $.evolve({ exchanging: true, exchange: "Loading format…" }).run(FetchFormat.make({ link })),
    FormatLoaded: ({ model }, { preview }) => ({ ...model, formatPreview: preview, exchanging: false, exchange: "" }),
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
      const { run } = model
      const previous = run && !same(run.draft, draft) ? run : model.previous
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
        progress: null, stopping: false, trialLimit: 10 })
    },
    SearchProgress: ($, { version, progress }) => $.model.version === version && $.model.job === "optimize"
      ? $.evolve({ progress }) : $.model,
    StopSearch: $ => $.model.job === "optimize" && !$.model.stopping
      ? $.evolve({ stopping: true }).run(StopSearch.make({ version: $.model.version })) : $.model,
    StopSent: ({ model }) => model,
    MoreTrials: $ => $.evolve({ trialLimit: $.model.trialLimit + 10 }),
    TryEdit: ($, { index }) => {
      const trial = $.model.suggestions?.trials[index]
      if ($.model.job || !trial) return $.model
      const next = change($.model, edit(trial.draft))
      return $.set({ ...next, tab: "Balance", job: "analyze", query: "" })
        .run(Rank.make({ draft: trial.draft, version: next.version }))
    },
    Failed: ({ model }, { version, message }) =>
      model.version !== version ? model : {
        ...model, job: null, progress: null, stopping: false,
        error: (model.job === "optimize" ? "Optimization failed. " : "Analysis failed. ") + message
      },
    Save: ($, { asNew }) => $.model.saving || $.model.library || $.model.tool ? $.model : $.evolve({ saving: true, saveError: "" })
      .run(Save.make({ draft: inputs($.model.editor), parent: asNew ? null : $.model.saved?.id ?? null })),
    Saved: ({ model }, { revision }) => ({ ...model, saved: revision, saving: false }),
    SaveFailed: ({ model }, { message }) => ({ ...model, saving: false, saveError: message }),
    History: $ => $.model.updates.open || $.model.saving || $.model.tool || $.model.editingMoves || $.model.library ? $.model :
      $.evolve({ library: "Local", formatPreview: null, link: "", libraryError: "", revisions: null, libraryQuery: "", exchange: "", preview: "" })
        .run(History.make({})),
    Listed: ({ model }, { revisions }) => ({ ...model, revisions }),
    ListFailed: ({ model }, { message }) => ({ ...model, libraryError: message }),
    LibraryTab: ($, { tab }) => {
      if ($.model.exchanging) return $.model
      const next = $.evolve({ library: tab, exchange: "", communityError: "" })
      return tab === "Community" && !$.model.community ? next.run(Browse.make({})) : next
    },
    LibrarySearch: ({ model }, { text }) => ({ ...model, libraryQuery: text }),
    CommunityLoaded: ({ model }, { cups }) => ({ ...model, community: cups }),
    CommunityFailed: ({ model }, { message }) => ({ ...model, communityError: message }),
    Open: ({ model }, { draft, id }) => ({
      ...change(model, edit(draft), true), library: null, exchanging: false, tab: "Rankings" as const, query: "", page: 0,
      inspector: { ...model.inspector, open: false },
      typeFilter: "types" as const, ruleSection: null, saved: id ? { draft, id } : null
    }),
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
      ...model, selected: id, opponent: "", matchPage: 0, matchQuery: "", matchFilter: "All" as const,
      inspector: { ...model.inspector, open: true }
    }),
    SearchMatches: ({ model }, { text }) => ({ ...model, matchQuery: text, matchPage: 0, opponent: "" }),
    FilterMatches: ({ model }, { filter }) => ({ ...model, matchFilter: filter, matchPage: 0, opponent: "" }),
    Match: ({ model }, { id, opponent }) => ({
      ...model, selected: id, opponent, inspector: { ...model.inspector, open: true },
      ...(model.tab === "Balance" ? { matchPage: 0, matchQuery: "", matchFilter: "All" as const } : {})
    }),
    Window: ({ model }, { width, mac }) => ({ ...model, width, mac }),
    HideDetails: ({ model }) => ({ ...model, inspector: { ...model.inspector, open: false } }),
    Resize: ({ model }, { pane, width, open }) => {
      const next = { ...model, [pane]: { width, open } }
      return pane === "sidebar" && open && !fitsBothPanes(next)
        ? { ...next, inspector: { ...model.inspector, open: false } }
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
