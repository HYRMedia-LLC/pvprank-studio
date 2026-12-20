import { Renderer } from "effect/ui"
import { defineRuneContainer, RuneCommand, type RuneNode } from "@just-be/effect-rune"
import { type Editor, type H, type Model, Msg, gardevoirBan, gardevoirMove, inputs, same, willpower } from "./model.ts"
import { center, colors, heading, label, line, note, title, typeName } from "./display.ts"

const types = Object.keys(colors)
const sections = { types: "Type filters", gardevoir: "Gardevoir example" }
const change = (editor: Editor, patch: Partial<Editor>) => Msg.Edit({ editor: { ...editor, ...patch } })

const focus = {
  done: Renderer.ref<RuneNode>("rules-done"),
  types: Renderer.ref<RuneNode>("edit-types"),
  name: Renderer.ref<RuneNode>("edit-name"),
  nameField: Renderer.ref<RuneNode>("cup-name"),
  gardevoir: Renderer.ref<RuneNode>("edit-gardevoir")
}

export function focusRule(previous: Model["ruleSection"], section: Model["ruleSection"]) {
  const target = section === "name" ? focus.nameField : section || !previous ? focus.done : focus[previous]
  return RuneCommand.focus(target, () => Msg.Focused())
}

const group = { gap: 8, w: "full" } as const
const checkbox = { w: "50%", h: 32 } as const
const panel = { ...group, pad: 12, radius: 12, border: 1, borderColor: "borderMuted" } as const
const Row = defineRuneContainer<{ selected: boolean, enabled: boolean }, null>("TableRow")

export function typeSummary({ types, excludedTypes }: Editor) {
  const allowed = types.length ? "Allow " + types.map(title).join(", ") : "All types"
  const excluded = excludedTypes.length ? "  ·  " + excludedTypes.length + " excluded" : ""
  if ((allowed + excluded).length <= 30) return allowed + excluded
  return types.length + " types allowed" + excluded
}

export function typeEditor(h: H, { editor, typeFilter }: Model) {
  const allowed = typeFilter === "types"
  const selected = editor[typeFilter]
  const other = allowed ? "excludedTypes" : "types"
  return h.col.style({ w: "full", gap: 14 }).children(
    h.kit.segmented.key("type-filter").prop("fit", true).prop("label", "Type filter").prop("value", typeFilter)
      .prop("options", [
        { value: "types", label: "Allow  " + (editor.types.length || "all") },
        { value: "excludedTypes", label: "Exclude  " + editor.excludedTypes.length }
      ]).on("change", value => Msg.FilterTypes({ filter: value === "types" ? "types" : "excludedTypes" })),
    note(h, !allowed ? "Exclude any form that has a selected type." :
      "Match at least one selected type. Leave all boxes empty to allow any type.", { minH: 28 }),
    h.col.style({ w: "full" }).children(
      ...Array.from({ length: Math.ceil(types.length / 2) }, (_, i) => h.row.key("types-" + i).style({ w: "full" }).children(
        ...types.slice(i * 2, i * 2 + 2).map(type =>
          h.kit.checkbox.key("type-" + type).style(checkbox).prop("label", title(type))
            .prop("checked", selected.includes(type)).on("change", on => change(editor, {
              [typeFilter]: on ? [...selected, type] : selected.filter(t => t !== type),
              [other]: on ? editor[other].filter(t => t !== type) : editor[other]
            }))
        )
      ))
    ),
    h.kit.button.key("clear-types").prop("variant", "outline").prop("size", "large")
      .prop("label", allowed ? "Clear allowed types" : "Clear exclusions").prop("disabled", !selected.length)
      .on("press", change(editor, { [typeFilter]: [] }))
  )
}

function speciesMatches(model: Model, selected: readonly string[]) {
  const query = model.speciesQuery.trim().toLowerCase().replaceAll("_", " ")
  if (!query) return []
  const skip = new Set(selected)
  const matches = model.pokemon.filter(p => !skip.has(p.id) && (
    p.name.toLowerCase().includes(query) || p.id.replaceAll("_", " ").includes(query)
  ))
  return matches.sort((a, b) =>
    Number(b.name.toLowerCase().startsWith(query)) - Number(a.name.toLowerCase().startsWith(query)) ||
    a.name.length - b.name.length || a.name.localeCompare(b.name)
  ).slice(0, 5)
}

function speciesEditor(h: H, model: Model) {
  const { speciesKind, speciesQuery, speciesIndex } = model
  const chosen = [...new Set(inputs(model.editor)[speciesKind])]
  const matches = speciesMatches(model, chosen)
  const index = Math.min(speciesIndex, matches.length - 1)
  const current = matches[index]
  const toggle = (id: string) => Msg.ToggleSpecies({ id })
  const nameFor = (id: string) => model.pokemon.find(p => p.id === id)?.name ?? title(id)
  const help = speciesKind === "bans" ? "A species ban includes its Shadow and XS forms." :
    "An exception allows the selected form through bans and type filters."
  const search = h.kit.textField.key("species-search").style({ label: "Find Pokémon", help }).prop("large", true)
    .prop("placeholder", "Find Pokémon").prop("value", speciesQuery).prop("clearButton", !!speciesQuery)
    .on("change", text => Msg.SpeciesQuery({ text }))
  return h.col.style(panel).children(
    h.kit.segmented.key("species-kind").prop("fit", true).prop("label", "Bans and exceptions")
      .prop("value", speciesKind).prop("options", [
        { value: "bans", label: "Bans" }, { value: "exceptions", label: "Exceptions" }
      ]).on("change", value => Msg.SpeciesKind({ kind: value === "exceptions" ? "exceptions" : "bans" })),
    h.col.style({ w: "full" }).children(
      current ? search.on("submit", toggle(current.id)) : search,
      current ? h.shortcut.scope("focusWithin").keys("down").repeat().on("fire",
        Msg.SpeciesIndex({ index: (index + 1) % matches.length })) : null,
      current ? h.shortcut.scope("focusWithin").keys("up").repeat().on("fire",
        Msg.SpeciesIndex({ index: (index + matches.length - 1) % matches.length })) : null,
      speciesQuery ? h.shortcut.scope("focusWithin").keys("escape").on("fire", Msg.SpeciesQuery({ text: "" })) : null
    ),
    speciesQuery.trim() && !current ? note(h, "No matching Pokémon to add.", { role: "status" }) : null,
    current ? h.col.style({ w: "full", gap: 2 }).children(
      ...matches.map((p, i) =>
        Row<typeof Msg.Type>({ selected: i === index, enabled: true }, () => toggle(p.id))
          .key("species-add-" + p.id).style({ w: "full", pad: 6, radius: 6, cursor: "pointer",
            label: (speciesKind === "bans" ? "Ban " : "Allow ") + p.name, help: p.name }).children(
            h.col.style({ w: "full", gap: 2 }).children(
              h.text.style({ size: 13, weight: "medium", truncate: true }).children(p.name),
              h.row.style(center).children(...p.types.map(t => typeName(h, t)))
            )
          )
      )
    ) : null,
    chosen.length ? h.col.style({ w: "full" }).children(
      ...chosen.map(id => {
        const name = nameFor(id)
        return h.row.key("species-" + id).style({ ...center, minH: 28 }).children(
          h.text.style({ size: 13, grow: 1, minW: 0, shrink: true, lines: 2, help: name }).children(name),
          h.kit.button.key("species-remove-" + id).style({ label: "Remove " + name, help: "Remove " + name })
            .prop("variant", "ghost").prop("label", "×").on("press", toggle(id))
        )
      })
    ) : !speciesQuery.trim() ? note(h, speciesKind === "bans" ? "No bans" : "No exceptions") : null
  )
}

function gardevoirEditor(h: H, editor: Editor) {
  const draft = inputs(editor)
  const ban = draft.bans.includes("gardevoir") ? "ban" :
    draft.bans.includes("gardevoir_shadow") ? "regular" : "both"
  const moves = draft.moves.filter(m => m.id === "gardevoir" || m.id === "gardevoir_shadow")
  const preset = moves.length === 2 && moves.every(m => m.fast === moves[0].fast &&
    m.charged.includes("SYNCHRONOISE") && m.charged.includes("TRIPLE_AXEL"))
  const move = !moves.length ? "auto" : preset ? moves[0].fast : "custom"
  const choice = h.kit.segmented.prop("fit", true)
  return h.col.style({ w: "full", gap: 20 }).children(
    h.col.style(group).children(
      h.text.style(label).children("Gardevoir forms"),
      choice.key("gardevoir").prop("label", "Gardevoir forms").prop("value", ban).prop("options", [
        { value: "ban", label: "Banned" }, { value: "regular", label: "Regular" }, { value: "both", label: "Both" }
      ]).on("change", value => Msg.Edit({ editor: gardevoirBan(editor, value) })),
      note(h, "Choose Both to remove the bans on regular and Shadow Gardevoir. Other rules still apply.")
    ),
    h.col.style(group).children(
      h.text.style(label).children("Gardevoir fast move"),
      choice.key("fast").prop("label", "Gardevoir fast move").prop("value", move).prop("options", [
        { value: "auto", label: "Auto" }, { value: "CONFUSION", label: "Confusion" }, { value: "CHARM", label: "Charm" }
      ]).on("change", value => Msg.Edit({ editor: gardevoirMove(editor, value) })),
      note(h, move === "auto" ? "The engine chooses moves for each form." :
        move === "CONFUSION" || move === "CHARM" ? "Both forms use Synchronoise and Triple Axel as charged moves." :
          "Custom moves are set. A choice here replaces them for both forms.")
    )
  )
}

function overview(h: H, model: Model, example: boolean) {
  const { editor } = model
  const renaming = model.ruleSection === "name"
  const done = Msg.RuleSection({ section: null })
  const typeLabels = editor.types.length > 0 && editor.types.length <= 4
  return h.col.style({ w: "full", gap: 12 }).children(
    h.col.style(panel).children(
      h.row.style(center).children(
        h.text.style({ ...heading, size: 14 }).children("Cup rules"), h.spacer,
        renaming ? h.kit.button.key("rules-done").ref(focus.done).prop("label", "Done").on("press", done) :
          h.kit.button.key("edit-name").ref(focus.name).prop("label", "Rename").prop("variant", "ghost")
            .prop("size", "small").on("press", Msg.RuleSection({ section: "name" })),
        h.kit.button.key("hide-rules").style({ label: "Hide cup rules", help: "Hide cup rules" })
          .prop("variant", "ghost").prop("label", "×")
          .on("press", Msg.Resize({ pane: "inspector", width: model.inspector.width, open: false }))
      ),
      renaming ? h.kit.textField.key("name").ref(focus.nameField).prop("label", "Cup name").prop("large", true)
        .prop("placeholder", "Cup name").prop("value", editor.name)
        .on("change", name => change(editor, { name })).on("submit", done) : null,
      h.row.style(center).children(
        note(h, "League"), h.spacer,
        h.kit.select.key("cp").style({ label: "CP limit" }).prop("appearance", "inline")
          .prop("value", String(editor.cp)).prop("options", [
            { value: "500", label: "500 CP" }, { value: "1500", label: "1,500 CP" },
            { value: "2500", label: "2,500 CP" }, { value: "10000", label: "Master" }
          ]).on("change", cp => change(editor, { cp: Number(cp) }))
      ),
      editor.advanced || editor.levelCap ? note(h, "Level " + (editor.levelCap ?? 50) +
        (editor.advanced ? "  ·  Advanced rules" : "")) : null,
      Row<typeof Msg.Type>({ selected: false, enabled: true }, () => Msg.RuleSection({ section: "types" }))
        .key("edit-types").ref(focus.types).style({ w: "full", radius: 6, cursor: "pointer",
          label: "Type filters, " + typeSummary(editor) }).children(
          h.col.style(group).children(
            h.row.style({ ...center, h: 24 }).children(
              note(h, "Types"), h.spacer,
              typeLabels ? null : note(h, typeSummary(editor), { truncate: true, shrink: true }),
              note(h, "›", { size: 17 })
            ),
            typeLabels ? h.row.style({ ...center, wrap: true }).children(
              ...editor.types.map(t => typeName(h, t)),
              editor.excludedTypes.length ? note(h, editor.excludedTypes.length + " excluded") : null
            ) : null
          )
        ),
      h.row.style({ w: "full", align: "center", h: 28 }).children(
        h.kit.toggle.key("shadows").style({ w: "50%", help: "Allow Shadow forms" }).prop("label", "Shadow")
          .prop("checked", editor.shadows).on("change", shadows => change(editor, { shadows })),
        h.kit.toggle.key("megas").style({ w: "50%", help: "Allow Mega forms" }).prop("label", "Mega")
          .prop("checked", editor.megas).on("change", megas => change(editor, { megas }))
      )
    ),
    speciesEditor(h, model),
    h.row.style(center).children(
      note(h, "Shields per side"), h.spacer,
      h.kit.segmented.key("shields").prop("width", 144).prop("label", "Shields per side").prop("value", String(editor.shields))
        .prop("options", ["0", "1", "2"].map(value => ({ value, label: value })))
        .on("change", value => change(editor, { shields: Number(value) }))
    ),
    example ? h.kit.listRow.key("edit-gardevoir").ref(focus.gardevoir).prop("icon", "caretRight")
      .prop("label", sections.gardevoir).prop("height", 32).on("select", Msg.RuleSection({ section: "gardevoir" })) : null
  )
}

export function rules(h: H, model: Model) {
  const { editor, saved, saving } = model
  const draft = inputs(editor)
  const example = draft.types.length === willpower.types.length && willpower.types.every(t => draft.types.includes(t))
  const section = model.ruleSection === "gardevoir" && !example ? null : model.ruleSection
  const unchanged = saved && same(saved.draft, draft)
  const status = saving ? "Saving…" : unchanged ? "Saved locally  ·  " + saved.id :
    saved ? "Unsaved edits" : "Local draft"
  const done = Msg.RuleSection({ section: null })
  const button = h.kit.button.prop("size", "large")
  return h.col.style({ w: "full", h: "full", px: 16, py: 16, gap: 12 }).children(
    section && section !== "name" ? h.row.style({ ...center, h: 30 }).children(
      h.text.style(heading).children(sections[section]), h.spacer,
      button.key("rules-done").ref(focus.done).prop("label", "Done").on("press", done)
    ) : null,
    section && model.inspector.open && !model.details && !model.library && !model.tool && !model.editingMoves &&
      !model.updates.open ? h.shortcut.keys("escape").on("fire", done) : null,
    h.col.key("editor").style({ w: "full", grow: 1, minH: 0, scroll: "y" }).children(
      section === "types" ? typeEditor(h, model) :
        section === "gardevoir" ? gardevoirEditor(h, editor) : overview(h, model, example)
    ),
    h.row.style(center).children(
      button.key("rule-tools").prop("label", "Rule tools")
        .style({ grow: 1, help: "Check eligibility, test a roster or edit advanced rules." })
        .prop("variant", "outline").on("press", Msg.Tools()),
      button.key("history").style({ grow: 1 }).prop("label", "Formats & history")
        .prop("variant", "outline").prop("disabled", saving).on("press", Msg.History())
    ),
    line(h),
    h.row.style({ ...center, gap: 4 }).children(
      button.key("undo").prop("label", "Undo").prop("variant", "ghost")
        .prop("disabled", saving || !model.past.length).on("press", Msg.Undo()),
      button.key("redo").prop("label", "Redo").prop("variant", "ghost")
        .prop("disabled", saving || !model.future.length).on("press", Msg.Redo()),
      h.spacer,
      button.key("save").prop("label", saving ? "Saving…" : "Save revision")
        .prop("disabled", saving || !!unchanged).on("press", Msg.Save({ asNew: false }))
    ),
    note(h, status, { truncate: true, role: "status" })
  )
}
