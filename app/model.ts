import { Renderer, UiSchema } from "effect/ui"
import { type Elements, type RuneNode } from "@just-be/effect-rune"
import * as S from "effect/Schema"

const strings = S.Array(S.String)
export const MoveSet = S.Struct({ id: S.String, fast: S.String, charged: strings })
export const Draft = S.Struct({
  name: S.String, cp: S.Number, shields: S.Number,
  types: strings, excludedTypes: strings, bans: strings, exceptions: strings,
  shadows: S.Boolean, megas: S.Boolean,
  moves: S.Array(MoveSet), levelCap: S.optionalKey(S.Number),
  advanced: S.optionalKey(S.Record(S.String, S.Unknown))
})
export type Draft = typeof Draft.Type

const Entry = S.Struct({
  id: S.String, name: S.String, types: strings, moves: strings, fastOptions: strings, chargedOptions: strings,
  rating: S.Number, wins: S.Number, hardWins: S.Number, hardLosses: S.Number
})
export type Entry = typeof Entry.Type
const Target = S.Struct({
  value: S.NullOr(S.Number), excellent: S.Number, good: S.Number, reviewAbove: S.Number,
  band: S.Literals(["excellent", "good", "aboveTarget", "needsReview", "unavailable"])
})
const Balance = S.Struct({ hardPairs: Target, pressure: Target, cycleExposure: Target, met: S.Number })
export const Report = S.Struct({
  balance: Balance,
  rows: S.Array(Entry), hardPairs: S.Number, pairs: S.Number,
  forecast: S.Struct({
    state: S.Literals(["stable", "repeating", "unresolved"]), period: S.NullOr(S.Number),
    rounds: S.Array(S.Array(S.Number))
  }),
  hardCycles: S.Number, cycleCount: S.Number, cycleExposure: S.NullOr(S.Number),
  cycles: S.Array(S.Struct({ ids: strings, ratings: S.Array(S.Number) })),
  threats: S.Array(S.Struct({ id: S.String, pressure: S.Number, counters: S.Number })),
  base36Rows: strings
})
export type Report = typeof Report.Type
export const Progress = S.Struct({
  tested: S.Number, edits: S.Number, balance: Balance, backtracks: S.Number, remaining: S.Number
})
export const Suggestions = S.Struct({
  stop: S.Literals(["targetsMet", "missingExposure", "noImprovement", "searchLimit", "stopped"]),
  originalSpecies: S.Number, improved: S.Boolean, backtracks: S.Number, backtrackLimit: S.Number,
  trials: S.Array(S.Struct({
    id: S.String, action: S.String, draft: Draft, edits: S.Number, balance: Balance,
    retainedSpecies: S.Number, species: S.Number
  }))
})
const Saved = S.Struct({ id: S.String, draft: Draft })
export const Revision = S.Struct({ ...Saved.fields, parent: S.NullOr(S.String), created: S.String })
export const Revisions = S.Array(Revision)
export const Community = S.Array(S.Struct({
  id: S.String, author: S.String, source: S.String, snapshot: S.String, draft: Draft
}))
export const DocumentKind = S.Literals(["rankings", "matrix", "rulesheet", "report", "search", "licenses"])
export const ExportKind = S.Literals([...DocumentKind.literals, "project", "pvpoke"])
export const LibraryTab = S.Literals(["Local", "Community", "PvPRank", "Export"])
export const Published = S.Array(S.Struct({ slug: S.String, name: S.String, league: S.Number, levelCap: S.Number }))
const FormatPreview = S.Struct({ draft: Draft, count: S.Number })
export const ImportKind = S.Literals(["project", "pvpoke", "pvprank"])
const ToolTab = S.Literals(["Eligibility", "Roster", "Advanced"])
const ToolFields = S.Struct({
  form: S.String, roster: S.String, selected: S.String, level: S.String, json: S.String
})
const tools = {
  form: "gardevoir", roster: "", selected: "", level: "50", json: ""
}
const Result = S.Struct({ title: S.String, lines: strings, ok: S.Boolean })
const Run = S.Struct({ draft: Draft, report: Report, time: S.String })
export type Run = typeof Run.Type
const Editor = S.Struct({ ...Draft.fields, bans: S.String, exceptions: S.String })
export type Editor = typeof Editor.Type
const UndoStep = S.Struct({ editor: Editor, project: S.optionalKey(S.NullOr(Saved)) })
export type UndoStep = typeof UndoStep.Type

export const willpower: Draft = {
  name: "Willpower Cup", cp: 1500, shields: 1, types: ["dark", "psychic", "fighting"],
  excludedTypes: [], bans: ["gardevoir", "zorua", "zoroark"], exceptions: [],
  shadows: true, megas: false, moves: []
}
export function gardevoirExample(types: readonly string[]) {
  return types.length === willpower.types.length && willpower.types.every(type => types.includes(type))
}
export const edit = (draft: Draft): Editor => ({
  ...draft, bans: draft.bans.join(", "), exceptions: draft.exceptions.join(", ")
})
export const ids = (text: string) => text.split(",").map(id => id.trim().toLowerCase()).filter(Boolean)
export const inputs = (editor: Editor): Draft => ({
  ...editor, name: editor.name.trim(), bans: ids(editor.bans), exceptions: ids(editor.exceptions)
})
export const same = (a: Draft, b: Draft) => JSON.stringify(a) === JSON.stringify(b)

export function gardevoirBan(editor: Editor, choice: string): Editor {
  const bans = ids(editor.bans).filter(id => id !== "gardevoir" && id !== "gardevoir_shadow")
  if (choice === "ban") bans.unshift("gardevoir")
  if (choice === "regular") bans.unshift("gardevoir_shadow")
  return { ...editor, bans: bans.join(", ") }
}

export function gardevoirMove(editor: Editor, fast: string): Editor {
  const forms = ["gardevoir", "gardevoir_shadow"]
  const moves = editor.moves.filter(move => !forms.includes(move.id))
  if (fast !== "auto") {
    for (const id of forms) moves.push({ id, fast, charged: ["SYNCHRONOISE", "TRIPLE_AXEL"] })
  }
  return { ...editor, moves }
}

const account = { account: S.String }
const destination = { ...account, formatId: S.String }
export const Remote = S.Union([
  S.Struct({ stage: S.Literal("connected"), ...account }),
  S.Struct({ stage: S.Literal("draft"), ...destination, message: S.String }),
  S.Struct({ stage: S.Literal("ranking"), ...destination, runId: S.String }),
  S.Struct({ stage: S.Literal("review"), ...destination, setId: S.String, snapshot: S.String,
    eligible: strings, rankings: S.Array(S.Struct({ speciesId: S.String, moveset: strings })) }),
  S.Struct({ stage: S.Literal("published"), ...destination, slug: S.String }),
  S.Struct({ stage: S.Literal("disconnected") })
])
export const Proposal = S.Tuple([S.Boolean, Draft, S.NullOr(S.String)])
export const PublishAction = S.Literals(["status", "stage", "publish", "disconnect"])
const Publication = S.Struct({
  code: S.String, busy: S.Boolean, error: S.String, slug: S.String, confirming: S.Boolean,
  remote: Remote, staged: S.NullOr(S.String), proposal: S.NullOr(Proposal)
})
export const disconnected: typeof Publication.Type = {
  code: "", busy: false, error: "", slug: "", confirming: false,
  remote: { stage: "disconnected" }, staged: null, proposal: null
}

export const UpdateOffer = S.Struct({ version: S.String, prerelease: S.Boolean, size: S.Number, supported: S.Boolean })
const Updates = S.Struct({
  open: S.Boolean, previews: S.Boolean, offer: S.NullOr(UpdateOffer), percent: S.Number, message: S.String,
  stage: S.Literals(["idle", "checking", "current", "available", "installing", "installed", "error"])
})

const Pane = S.Struct({ width: S.Number, open: S.Boolean })
const Tab = S.Literals(["Rankings", "Balance", "Optimize", "Compare", "Meta", "Publish"])
const MatchFilter = S.Literals(["All", "Losses", "Wins", "Flips"])
const RuleSection = S.Literals(["types", "bans", "gardevoir"])
const TypeFilter = S.Literals(["types", "excludedTypes"])
const Job = S.Literals(["analyze", "optimize"])
export const Model = S.Struct({
  editor: Editor, past: S.Array(UndoStep), future: S.Array(UndoStep), saved: S.NullOr(Saved),
  version: S.Number, job: S.NullOr(Job), error: S.String,
  run: S.NullOr(Run), previous: S.NullOr(Run), pinned: S.NullOr(Run),
  updates: Updates, publication: Publication, suggestions: S.NullOr(Suggestions),
  progress: S.NullOr(Progress), stopping: S.Boolean, trialLimit: S.Number,
  library: S.NullOr(LibraryTab), revisions: S.NullOr(Revisions), libraryError: S.String,
  community: S.NullOr(Community), communityError: S.String, libraryQuery: S.String,
  exchanging: S.Boolean, preview: S.String,
  published: S.NullOr(Published), link: S.String, formatPreview: S.NullOr(FormatPreview),
  tool: S.NullOr(ToolTab), fields: ToolFields, checking: S.Boolean, result: S.NullOr(Result),
  saving: S.Boolean, saveError: S.String, exchange: S.String, editingMoves: S.NullOr(MoveSet),
  round: S.Number, page: S.Number, matchPage: S.Number,
  tab: Tab, typeFilter: TypeFilter, ruleSection: S.NullOr(RuleSection), query: S.String, selected: S.String,
  matchQuery: S.String, matchFilter: MatchFilter, opponent: S.String,
  width: S.Number, mac: S.Boolean, sidebar: Pane, inspector: Pane
})
export type Model = typeof Model.Type

export const Msg = UiSchema.TaggedEnum({
  Updates: { open: S.Boolean }, Previews: { include: S.Boolean }, CheckUpdates: {},
  CheckedUpdates: { offer: S.NullOr(UpdateOffer) }, ReleaseNotes: {}, InstallUpdate: {},
  Downloaded: { percent: S.Number }, Installed: { message: S.String }, UpdateFailed: { message: S.String },
  Prepare: {}, Prepared: { proposal: Proposal, version: S.Number }, Adopt: {},
  Connect: {}, Pairing: { code: S.String }, RemoteAction: { action: PublishAction }, RemoteResult: { remote: Remote },
  PublishError: { message: S.String }, Slug: { text: S.String }, Confirm: { open: S.Boolean },
  Visit: { path: S.String },
  ChooseMoves: { moves: S.NullOr(MoveSet) },
  BrowsePublished: {}, PublishedLoaded: { entries: Published }, Link: { text: S.String },
  FetchFormat: { link: S.String }, FormatLoaded: { preview: FormatPreview }, BackToFormats: {},
  Import: { kind: ImportKind }, Export: { kind: ExportKind }, Exchanged: { message: S.String },
  Preview: { text: S.String }, SaveSearch: {},
  LibraryTab: { tab: LibraryTab }, LibrarySearch: { text: S.String },
  CommunityLoaded: { cups: Community }, CommunityFailed: { message: S.String },
  Tools: {}, ToolTab: { tab: ToolTab }, ToolFields: { fields: ToolFields },
  CheckRules: {}, Checked: { result: Result }, Applied: { editor: Editor, count: S.Number },
  Edit: { editor: Editor }, Undo: {}, Redo: {},
  Run: {}, Ranked: { version: S.Number, report: Report, time: S.String, suggestions: S.NullOr(Suggestions) },
  Optimize: {}, SearchProgress: { version: S.Number, progress: Progress },
  StopSearch: {}, StopSent: {}, MoreTrials: {}, TryEdit: { index: S.Number },
  Failed: { version: S.Number, message: S.String },
  Save: { asNew: S.Boolean }, Saved: { revision: Saved }, SaveFailed: { message: S.String },
  History: {}, Listed: { revisions: Revisions }, ListFailed: { message: S.String },
  Open: { draft: Draft, id: S.NullOr(S.String) }, Close: {},
  Pin: {}, Unpin: {},
  RuleSection: { section: S.NullOr(RuleSection) },
  PickTab: { tab: Tab }, FilterTypes: { filter: TypeFilter },
  Round: { round: S.Number }, Page: { page: S.Number }, MatchPage: { page: S.Number },
  Search: { text: S.String }, Find: {}, Focused: {},
  Inspect: { id: S.String }, SearchMatches: { text: S.String }, FilterMatches: { filter: MatchFilter },
  Match: { id: S.String, opponent: S.String },
  Window: { width: S.Number, mac: S.Boolean }, HideDetails: {},
  Resize: { pane: S.Literals(["sidebar", "inspector"]), width: S.Number, open: S.Boolean }
})
export type H = (Elements & { Msg: typeof Msg.Type })["Tags"]
export const searchField = Renderer.ref<RuneNode>("rank-search")

export const initial: Model = {
  editor: edit(willpower), past: [], future: [], saved: null,
  version: 0, job: "analyze", error: "", run: null, previous: null, pinned: null,
  progress: null, stopping: false, trialLimit: 10,
  updates: { open: false, previews: true, offer: null, percent: 0, message: "", stage: "idle" },
  publication: disconnected, suggestions: null, library: null, revisions: null, libraryError: "", community: null, communityError: "",
  published: null, link: "", formatPreview: null,
  libraryQuery: "", saving: false, saveError: "", exchange: "", exchanging: false, preview: "", editingMoves: null,
  tool: null, fields: tools, checking: false, result: null,
  round: 1, page: 0, matchPage: 0,
  tab: "Rankings", typeFilter: "types", ruleSection: null, query: "", selected: "",
  matchQuery: "", matchFilter: "All", opponent: "",
  width: 1360, mac: true, sidebar: { width: 304, open: true }, inspector: { width: 348, open: false }
}

export const baseline = (model: Model) => model.pinned ?? model.previous

export const fitsBothPanes = (model: Model) =>
  model.width >= model.sidebar.width + model.inspector.width + 580

export const sidebarVisible = (model: Model) =>
  model.sidebar.open && (!model.inspector.open || fitsBothPanes(model))
