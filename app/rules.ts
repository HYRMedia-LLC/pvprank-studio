import { type Draft, type H, type Model, Msg, gardevoirBan, gardevoirMove, inputs, same, willpower } from "./model.ts"
import { center, colors, heading, label, line, note, scenario, title } from "./display.ts"

const types = Object.keys(colors)

export function rules(h: H, model: Model) {
  const { editor, saved, typeFilter } = model
  const draft = inputs(editor)
  const example = draft.types.length === willpower.types.length && willpower.types.every(t => draft.types.includes(t))
  const ban = draft.bans.includes("gardevoir") ? "ban" :
    draft.bans.includes("gardevoir_shadow") ? "regular" : "both"
  const move = draft.moves.find(m => m.id === "gardevoir")?.fast ?? "auto"
  const unchanged = saved && same(saved.draft, draft)
  const group = h.col.style({ gap: 4, w: "full" })
  const field = h.text.style(label)
  const change = (patch: Partial<typeof editor>) => Msg.Edit({ editor: { ...editor, ...patch } })
  const choice = h.kit.segmented.prop("width", model.sidebar.width - 32)
  const saveStatus = model.saving ? "Saving…" : unchanged ? "Saved locally" : saved ? "Unsaved edits" : "Local draft"

  return h.col.style({ w: "full", h: "full", px: 16, pb: 14, pt: 8, gap: 12 }).children(
    h.row.style(center).children(
      h.text.style(heading).children("Cup rules"), h.spacer,
      h.kit.button.key("history").prop("label", "Formats & history").prop("size", "small")
        .prop("variant", "outline").on("press", Msg.History())
    ),
    h.col.key("editor").style({ w: "full", grow: 1, minH: 0, gap: 10, scroll: "y" }).children(
      h.kit.textField.key("name").style({ label: "Cup name" }).prop("placeholder", "Cup name")
        .prop("value", editor.name).on("change", name => change({ name })),
      group.children(
        field.children("CP limit"),
        choice.key("cp").prop("label", "CP limit").prop("value", String(editor.cp)).prop("options", [
          { value: "500", label: "500" }, { value: "1500", label: "1,500" },
          { value: "2500", label: "2,500" }, { value: "10000", label: "Master" }
        ]).on("change", cp => change({ cp: Number(cp) }))
      ),
      group.children(
        h.row.style(center).children(
          field.children("Type filters"), h.spacer,
          h.kit.button.key("clear-types").prop("variant", "ghost").prop("size", "mini")
            .prop("label", "Clear").prop("disabled", !editor[typeFilter].length)
            .on("press", change({ [typeFilter]: [] }))
        ),
        choice.key("type-filter").prop("label", "Type filter").prop("value", typeFilter).prop("options", [
          { value: "types", label: "Allow  " + (editor.types.length || "all") },
          { value: "excludedTypes", label: "Exclude  " + editor.excludedTypes.length }
        ]).on("change", value => Msg.FilterTypes({ filter: value === "types" ? "types" : "excludedTypes" })),
        ...Array.from({ length: 6 }, (_, i) => h.row.key("types-" + i).style({ w: "full" }).children(
          ...types.slice(i * 3, i * 3 + 3).map(type => {
            const active = editor[typeFilter].includes(type)
            const other = typeFilter === "types" ? "excludedTypes" : "types"
            return h.col.key("cell-" + type).style({ w: "33%" }).children(
              h.kit.checkbox.key("type-" + type).prop("label", title(type)).prop("checked", active)
                .on("change", on => change({
                  [typeFilter]: on ? [...editor[typeFilter], type] : editor[typeFilter].filter(t => t !== type),
                  [other]: on ? editor[other].filter(t => t !== type) : editor[other]
                }))
            )
          })
        )),
        note(h, typeFilter === "types" ? "Allow any selected type. Clear to allow all." : "Exclude a form if either type matches.")
      ),
      h.row.style({ ...center, gap: 24 }).children(
        h.kit.toggle.key("shadows").prop("label", "Shadow").prop("size", "small")
          .prop("checked", editor.shadows).on("change", shadows => change({ shadows })),
        h.kit.toggle.key("megas").prop("label", "Mega").prop("size", "small")
          .prop("checked", editor.megas).on("change", megas => change({ megas }))
      ),
      group.children(
        field.children("Bans"), h.kit.textField.key("bans").prop("value", editor.bans).prop("clearButton", true)
          .prop("placeholder", "Comma-separated IDs").on("change", bans => change({ bans })),
        field.children("Exceptions"), h.kit.textField.key("exceptions").prop("value", editor.exceptions)
          .prop("clearButton", true).prop("placeholder", "Exact form IDs, separated by commas")
          .on("change", exceptions => change({ exceptions })),
        editor.exceptions ? note(h, "An exact exception takes priority over bans and excluded types.") : null
      ),
      !example ? null : group.children(
        field.children("Gardevoir forms"),
        choice.key("gardevoir").prop("label", "Gardevoir forms").prop("value", ban).prop("options", [
          { value: "ban", label: "Banned" }, { value: "regular", label: "Regular", help: "Ban Shadow Gardevoir only" }, { value: "both", label: "Both", help: "Remove both bans. Other filters still apply." }
        ]).on("change", value => Msg.Edit({ editor: gardevoirBan(editor, value) }))
      ),
      line(h),
      group.children(
        h.row.style(center).children(
          h.text.style({ weight: "semibold", size: 14 }).children("Simulation"), h.spacer, note(h, "0 energy")
        ),
        field.children("Shields per side"),
        choice.key("shields").prop("label", "Shields per side").prop("value", String(editor.shields))
          .prop("options", ["0", "1", "2"].map(value => ({ value, label: value })))
          .on("change", value => change({ shields: Number(value) })),
        !example ? null : field.children("Gardevoir fast move"),
        !example ? null : choice.key("fast").prop("label", "Gardevoir fast move").prop("value", move).prop("options", [
          { value: "auto", label: "Auto" }, { value: "CONFUSION", label: "Confusion" }, { value: "CHARM", label: "Charm" }
        ]).on("change", value => Msg.Edit({ editor: gardevoirMove(editor, value) })),
        !example ? null : note(h, move === "auto" ? "The engine chooses moves for each form." :
          "Fixed moves · Synchronoise and Triple Axel")
      )
    ),
    line(h),
    h.row.style({ ...center, gap: 4 }).children(
      h.kit.button.key("undo").prop("label", "Undo").prop("size", "small").prop("variant", "ghost")
        .prop("disabled", !model.past.length).on("press", Msg.Undo()),
      h.kit.button.key("redo").prop("label", "Redo").prop("size", "small").prop("variant", "ghost")
        .prop("disabled", !model.future.length).on("press", Msg.Redo()),
      h.spacer,
      h.kit.button.key("save").prop("label", model.saving ? "Saving…" : "Save revision")
        .prop("disabled", model.saving || !!unchanged).on("press", Msg.Save())
    ),
    note(h, saveStatus + (unchanged ? "  ·  " + saved.id : ""), { truncate: true, role: "status" })
  )
}

export function library(h: H, model: Model) {
  const open = (draft: Draft, id: string | null = null) => Msg.Open({ draft, id })
  return h.kit.sheet.key("library").prop("open", model.library !== "closed").prop("title", "Formats and local revisions")
    .prop("description", "Open a revision to edit its rules. Run it to compare results.")
    .prop("width", 530).on("close", Msg.Close()).children(
      h.row.style(center).children(
        h.kit.button.key("new").prop("label", "New format")
          .on("press", open({ ...willpower, name: "Untitled cup", types: [], bans: [] })),
        h.kit.button.key("willpower").prop("label", "Willpower Cup").on("press", open(willpower))
      ),
      line(h),
      h.row.style(center).children(
        h.kit.button.key("import").prop("label", "Import PvPoke JSON").on("press", Msg.Import()),
        h.kit.button.key("export").prop("label", "Export PvPoke JSON").on("press", Msg.Export())
      ),
      note(h, model.exchange || "Use Custom Rankings settings at level 50 with one shield per side."),
      line(h),
      model.libraryError ? note(h, model.libraryError, { color: "danger" })
        : model.library === "loading" ? note(h, "Reading local revisions…")
        : !model.revisions.length ? note(h, "Save a revision to keep a copy on this device.")
        : h.col.key("revisions").style({ scroll: "y", maxH: 320, gap: 4, w: "full" }).children(
          ...model.revisions.map(({ id, draft }, index) =>
            h.kit.listRow.key("revision-" + index).prop("label", draft.name)
              .prop("subtitle", scenario(draft)).prop("detail", id).on("select", open(draft, id))
          )
        )
    )
}
