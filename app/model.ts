import { Renderer, UiSchema } from "effect/ui"
import { type Elements, type RuneNode } from "@just-be/effect-rune"
import * as S from "effect/Schema"

const strings = S.Array(S.String)
export const MoveSet = S.Struct({ id: S.String, fast: S.String, charged: strings })
export const Draft = S.Struct({
  name: S.String, cp: S.Number, shields: S.Number,
  types: strings, excludedTypes: strings, bans: strings, exceptions: strings,
  shadows: S.Boolean, megas: S.Boolean,
  moves: S.Array(MoveSet)
})
export type Draft = typeof Draft.Type

const Entry = S.Struct({
  id: S.String, name: S.String, types: strings, moves: strings, fastOptions: strings, chargedOptions: strings,
  rating: S.Number, wins: S.Number, hardWins: S.Number, hardLosses: S.Number
})
export type Entry = typeof Entry.Type
export const Report = S.Struct({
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
export const Suggestions = S.Array(S.Struct({
  id: S.String, action: S.String, draft: Draft,
  improvesAll: S.Boolean, hardPairs: S.Number, pairs: S.Number, pressure: S.Number, cycleExposure: S.NullOr(S.Number)
}))
const Revision = S.Struct({ id: S.String, draft: Draft })
export const Revisions = S.Array(Revision)
const Run = S.Struct({ draft: Draft, report: Report, time: S.String })
export type Run = typeof Run.Type
const Editor = S.Struct({ ...Draft.fields, bans: S.String, exceptions: S.String })
export type Editor = typeof Editor.Type

export const willpower: Draft = {
  name: "Willpower Cup", cp: 1500, shields: 1, types: ["dark", "psychic", "fighting"],
  excludedTypes: [], bans: ["gardevoir", "zorua", "zoroark"], exceptions: [],
  shadows: true, megas: false, moves: []
}
export const edit = (draft: Draft): Editor => ({
  ...draft, bans: draft.bans.join(", "), exceptions: draft.exceptions.join(", ")
})
const ids = (text: string) => text.split(",").map(id => id.trim().toLowerCase()).filter(Boolean)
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

const Pane = S.Struct({ width: S.Number, open: S.Boolean })
const Tab = S.Literals(["Rankings", "Balance", "Optimize", "Compare", "Meta"])
const MatchFilter = S.Literals(["All", "Losses", "Wins", "Flips"])
const TypeFilter = S.Literals(["types", "excludedTypes"])
const Job = S.Literals(["analyze", "optimize"])
export const Model = S.Struct({
  editor: Editor, past: S.Array(Editor), future: S.Array(Editor), saved: S.NullOr(Revision),
  version: S.Number, job: S.NullOr(Job), error: S.String,
  run: S.NullOr(Run), baseline: S.NullOr(Run), locked: S.Boolean,
  suggestions: S.NullOr(Suggestions),
  library: S.Literals(["closed", "loading", "open"]), revisions: Revisions, libraryError: S.String,
  saving: S.Boolean, saveError: S.String, exchange: S.String, editingMoves: S.NullOr(MoveSet),
  round: S.Number, page: S.Number, matchPage: S.Number,
  tab: Tab, typeFilter: TypeFilter, query: S.String, selected: S.String,
  matchQuery: S.String, matchFilter: MatchFilter, opponent: S.String,
  sidebar: Pane, inspector: Pane
})
export type Model = typeof Model.Type

export const Msg = UiSchema.TaggedEnum({
  ChooseMoves: { moves: S.NullOr(MoveSet) },
  Import: {}, Export: {}, Exchanged: { message: S.String },
  Edit: { editor: Editor }, Undo: {}, Redo: {},
  Run: {}, Ranked: { version: S.Number, report: Report, time: S.String },
  Optimize: {}, Optimized: { version: S.Number, suggestions: Suggestions },
  Failed: { version: S.Number, message: S.String },
  Save: {}, Saved: { revision: Revision }, SaveFailed: { message: S.String },
  History: {}, Listed: { revisions: Revisions }, ListFailed: { message: S.String },
  Open: { draft: Draft, id: S.NullOr(S.String) }, Close: {},
  Pin: {}, Unpin: {},
  PickTab: { tab: Tab }, FilterTypes: { filter: TypeFilter },
  Round: { round: S.Number }, Page: { page: S.Number }, MatchPage: { page: S.Number },
  Search: { text: S.String }, Find: {}, Focused: {},
  Inspect: { id: S.String }, SearchMatches: { text: S.String }, FilterMatches: { filter: MatchFilter },
  Match: { id: S.String, opponent: S.String },
  Resize: { pane: S.Literals(["sidebar", "inspector"]), width: S.Number, open: S.Boolean }
})
export type H = (Elements & { Msg: typeof Msg.Type })["Tags"]
export const searchField = Renderer.ref<RuneNode>("rank-search")

export const initial: Model = {
  editor: edit(willpower), past: [], future: [], saved: null,
  version: 0, job: "analyze", error: "", run: null, baseline: null, locked: false,
  suggestions: null, library: "closed", revisions: [], libraryError: "", saving: false, saveError: "", exchange: "", editingMoves: null,
  round: 1, page: 0, matchPage: 0,
  tab: "Rankings", typeFilter: "types", query: "", selected: "",
  matchQuery: "", matchFilter: "All", opponent: "",
  sidebar: { width: 316, open: true }, inspector: { width: 334, open: true }
}
