import { Renderer } from "effect/ui"
import { RuneCommand, type RuneNode } from "@just-be/effect-rune"
import { type Editor, type H, type Model, Msg, gardevoirBan, gardevoirMove, inputs, same, sidebarVisible, willpower } from "./model.ts"
import { center, colors, heading, label, line, note, title } from "./display.ts"

const types = Object.keys(colors)
const sections = { types: "Type filters", bans: "Bans and exceptions", gardevoir: "Gardevoir example" }
const change = (editor: Editor, patch: Partial<Editor>) => Msg.Edit({ editor: { ...editor, ...patch } })

const focus = {
  done: Renderer.ref<RuneNode>("rules-done"),
  types: Renderer.ref<RuneNode>("edit-types"),
  bans: Renderer.ref<RuneNode>("edit-bans"),
  gardevoir: Renderer.ref<RuneNode>("edit-gardevoir")
}

export function focusRule(previous: Model["ruleSection"], section: Model["ruleSection"]) {
  return RuneCommand.focus(section || !previous ? focus.done : focus[previous], () => Msg.Focused())
}

const group = { gap: 8, w: "full" } as const
const checkbox = { w: "50%", h: 34 } as const

function typeSummary({ types, excludedTypes }: Editor) {
  const allowed = types.length ? "Allow " + types.map(title).join(", ") : "All types"
  const excluded = excludedTypes.length ? "  ·  " + excludedTypes.length + " excluded" : ""
  if ((allowed + excluded).length <= 30) return allowed + excluded
  return types.length + " types allowed" + excluded
}

function typeEditor(h: H, { editor, typeFilter }: Model) {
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

function bansEditor(h: H, editor: Editor) {
  return h.col.style({ w: "full", gap: 20 }).children(
    h.col.style(group).children(
      h.kit.textField.key("bans").prop("label", "Bans").prop("large", true)
        .prop("value", editor.bans).prop("clearButton", !!editor.bans).prop("placeholder", "No bans")
        .on("change", bans => change(editor, { bans })),
      note(h, "Enter species or form IDs separated by commas. A species ban covers the regular and Shadow forms.")
    ),
    h.col.style(group).children(
      h.kit.textField.key("exceptions").prop("label", "Exceptions").prop("large", true)
        .prop("value", editor.exceptions).prop("clearButton", !!editor.exceptions).prop("placeholder", "No exceptions")
        .on("change", exceptions => change(editor, { exceptions })),
      note(h, "Enter exact form IDs separated by commas. Exceptions override bans and type filters.")
    )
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

function overview(h: H, editor: Editor, example: boolean) {
  const { bans, exceptions } = inputs(editor)
  const choice = h.kit.segmented.prop("fit", true)
  const section = (key: keyof typeof sections, summary = sections[key]) =>
    h.kit.listRow.key("edit-" + key).ref(focus[key]).prop("icon", "caretRight").prop("label", summary)
      .style({ label: summary === sections[key] ? summary : sections[key] + ", " + summary })
      .prop("height", 40).on("select", Msg.RuleSection({ section: key }))
  return h.col.style({ w: "full", gap: 16 }).children(
    h.kit.textField.key("name").prop("label", "Cup name").prop("large", true).prop("placeholder", "Cup name")
      .prop("value", editor.name).on("change", name => change(editor, { name })),
    h.col.style(group).children(
      h.row.style(center).children(
        h.text.style(label).children("CP limit"), h.spacer,
        note(h, "Level " + (editor.levelCap ?? 50) + (editor.advanced ? "  ·  Advanced rules" : ""))
      ),
      choice.key("cp").prop("label", "CP limit").prop("value", String(editor.cp)).prop("options", [
        { value: "500", label: "500" }, { value: "1500", label: "1,500" },
        { value: "2500", label: "2,500" }, { value: "10000", label: "Master" }
      ]).on("change", cp => change(editor, { cp: Number(cp) }))
    ),
    line(h),
    h.col.style(group).children(
      h.text.style({ ...heading, size: 15 }).children("Eligibility"),
      section("types", typeSummary(editor)),
      section("bans", bans.length + (bans.length === 1 ? " ban" : " bans") + "  ·  " +
        exceptions.length + (exceptions.length === 1 ? " exception" : " exceptions")),
      h.row.style({ w: "full" }).children(
        h.kit.checkbox.key("shadows").style(checkbox).prop("label", "Allow Shadow")
          .prop("checked", editor.shadows).on("change", shadows => change(editor, { shadows })),
        h.kit.checkbox.key("megas").style(checkbox).prop("label", "Allow Mega")
          .prop("checked", editor.megas).on("change", megas => change(editor, { megas }))
      )
    ),
    line(h),
    h.col.style(group).children(
      h.row.style(center).children(
        h.text.style({ ...heading, size: 15 }).children("Simulation"), h.spacer, note(h, "0 energy")
      ),
      h.text.style(label).children("Shields per side"),
      choice.key("shields").prop("label", "Shields per side").prop("value", String(editor.shields))
        .prop("options", ["0", "1", "2"].map(value => ({ value, label: value })))
        .on("change", value => change(editor, { shields: Number(value) })),
      example ? section("gardevoir") : null
    )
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
    h.row.style({ ...center, h: 30 }).children(
      h.text.style(heading).children(section ? sections[section] : "Cup rules"), h.spacer,
      section ? button.key("rules-done").ref(focus.done).prop("label", "Done").on("press", done) : null
    ),
    section && sidebarVisible(model) && !model.library && !model.tool && !model.editingMoves ? h.shortcut.keys("escape").on("fire", done) : null,
    h.col.key("editor").style({ w: "full", grow: 1, minH: 0, scroll: "y" }).children(
      section === "types" ? typeEditor(h, model) : section === "bans" ? bansEditor(h, editor) :
        section === "gardevoir" ? gardevoirEditor(h, editor) : overview(h, editor, example)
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
