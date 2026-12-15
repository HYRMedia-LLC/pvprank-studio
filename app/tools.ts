import { Command } from "effect/ui"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import { RuneHostFn } from "@just-be/effect-rune"
import { Draft, type H, Model, Msg, ids, inputs } from "./model.ts"
import { center, count, label, note } from "./display.ts"

const strings = S.Array(S.String)
const explain = RuneHostFn.make("explain", {
  args: S.Struct({ draft: Draft, id: S.String }),
  success: S.Struct({ id: S.String, name: S.String, eligible: S.Boolean, reasons: strings })
})
const checkRoster = RuneHostFn.make("checkRoster", {
  args: S.Struct({ draft: Draft, roster: strings, selected: strings }),
  success: S.Struct({ legal: S.Boolean, points: S.Number, violations: strings })
})
const validate = RuneHostFn.make("validate", { args: Draft, success: S.Number })

const fail = (message: string) => Msg.Checked({ result: { title: "Check failed", ok: false, lines: [message] } })
const isObject = S.is(S.Record(S.String, S.Unknown))
const args = { editor: Model.fields.editor, tool: Model.fields.tool, fields: Model.fields.fields }
export const CheckRules = Command.make("studio/CheckRules", { args }, ({ editor, tool, fields }) =>
  Effect.gen(function*() {
    const draft = inputs(editor)
    if (tool === "Eligibility") {
      const { name, id, eligible, reasons } = yield* explain({ draft, id: fields.form.trim().toLowerCase() })
      return Msg.Checked({ result: {
        title: name + " (" + id + ")  ·  " + (eligible ? "Eligible" : "Excluded"), ok: eligible, lines: reasons
      } })
    }
    if (tool === "Roster") {
      const { legal, points, violations } = yield* checkRoster({
        draft, roster: ids(fields.roster), selected: ids(fields.selected)
      })
      return Msg.Checked({ result: {
        title: (legal ? "Legal roster" : "Illegal roster") + "  ·  Points " + points, ok: legal, lines: violations
      } })
    }
    const levelCap = Number(fields.level)
    if (!Number.isInteger(levelCap) || levelCap < 1 || levelCap > 50) {
      return fail("Enter a whole number between 1 and 50.")
    }
    let advanced: unknown
    try {
      advanced = JSON.parse(fields.json.trim() || "{}")
    } catch (error) {
      return fail("Invalid JSON. " + String(error))
    }
    if (!isObject(advanced)) return fail("Use a JSON object for advanced rules.")
    const { levelCap: oldLevel, advanced: oldRules, ...basic } = editor
    const next = {
      ...basic, ...(levelCap === 50 ? {} : { levelCap }),
      ...(Object.keys(advanced).length ? { advanced } : {})
    }
    const count = yield* validate(inputs(next))
    return Msg.Applied({ editor: next, count })
  }).pipe(Effect.catch(e => Effect.succeed(fail(e.message))))
)

const example = `{
  "eligibility": {"not": {"tag": "legendary"}},
  "roster": {
    "budget": 6,
    "points": [{"filter": {"type": "dark"}, "cost": 2}],
    "limits": [{"filter": {"tag": "shadow"}, "max": 1}]
  },
  "selected": {"limits": [{"filter": {"type": "psychic"}, "min": 1}]}
}`
const tabs = ["Eligibility", "Roster", "Advanced"] as const
export function ruleTools(h: H, model: Model) {
  const { tool, fields, checking, result, editor } = model
  if (!tool) return null
  const update = (patch: Partial<typeof fields>) => Msg.ToolFields({ fields: { ...fields, ...patch } })
  const field = (key: string, name: keyof typeof fields, title: string, hint: string) =>
    h.kit.textField.key(key).prop("label", title).prop("value", fields[name]).prop("placeholder", hint)
      .prop("disabled", checking).on("change", value => update({ [name]: value }))
  const advanced = tool === "Advanced"
  const action = advanced ? "Apply rules" : tool === "Roster" ? "Check roster" : "Explain"
  const rows = model.run?.report.rows.slice(0, 6).map(row => row.id) ?? []
  return h.kit.sheet.key("rule-sheet").prop("open", true).prop("title", "Rule tools")
    .prop("description", "Check the current draft. Apply advanced edits before you test a form or roster.")
    .prop("width", 620).on("close", Msg.Close()).children(
      h.kit.tabs.key("tools-tabs").prop("label", "Rule tools").prop("fit", true).prop("value", tool)
        .prop("options", tabs.map(value => ({ value, label: value, disabled: checking })))
        .on("change", value => Msg.ToolTab({ tab: tabs.find(t => t === value) ?? "Eligibility" })),
      tool === "Eligibility" ? h.col.style({ w: "full", gap: 8 }).children(
        field("form-id", "form", "Exact form ID", "gardevoir_shadow"),
        note(h, "Use the form ID for a regular, Shadow, regional or Mega form."),
        model.selected ? h.kit.button.key("selected-form").prop("size", "small").prop("disabled", checking)
          .prop("label", "Use " + model.selected).on("press", update({ form: model.selected })) : null
      ) : tool === "Roster" ? h.col.style({ w: "full", gap: 10 }).children(
        field("roster-ids", "roster", "Registered roster of six", "Enter six form IDs, separated by commas"),
        field("selected-ids", "selected", "Selected three (optional)", "Enter three IDs from this roster"),
        rows.length === 6 ? h.kit.button.key("example-roster").prop("label", "Use top six from last run")
          .prop("size", "small").prop("disabled", checking)
          .on("press", update({ roster: rows.join(", "), selected: rows.slice(0, 3).join(", ") })) : null
      ) : h.col.style({ w: "full", gap: 8 }).children(
        field("level-cap", "level", "Level cap (1 to 50)", "50"),
        h.row.style(center).children(
          h.text.style(label).children("Advanced rules (JSON)"), h.spacer,
          h.kit.button.key("example-rules").prop("label", "Load example").prop("size", "small")
            .prop("disabled", checking).on("press", update({ json: example })),
          h.kit.button.key("reset-rules").prop("label", "Reset").prop("size", "small").prop("disabled", checking)
            .on("press", update({ level: String(editor.levelCap ?? 50), json: JSON.stringify(editor.advanced ?? {}, null, 2) }))
        ),
        h.kit.textArea.key("advanced-json").style({ label: "Advanced rules" }).prop("rows", 9).prop("maxRows", 10)
          .prop("value", fields.json).prop("disabled", checking).on("change", json => update({ json })),
        note(h, "Use and, or and not in eligibility filters. Set limits, factions, noSharedTypes and points for roster or selected. Clear the JSON to remove advanced rules.")
      ),
      result ? h.col.key("rule-result").style({ w: "full", gap: 5, maxH: advanced ? 84 : 220, scroll: "y" }).children(
        h.text.key("rule-verdict").style({ ...label, color: result.ok ? "success" : "danger", role: "status" })
          .children(result.title),
        ...result.lines.map((line, i) => h.text.key("reason-" + i).style({ size: 13, selectable: true }).children(line))
      ) : null,
      h.row.style(center).children(
        h.spacer,
        h.kit.button.key("close-tools").prop("label", "Close").prop("disabled", checking).on("press", Msg.Close()),
        h.kit.button.key(advanced ? "apply-rules" : tool === "Roster" ? "check-roster" : "explain")
          .prop("label", checking ? "Checking…" : action).prop("variant", "submit")
          .prop("disabled", checking).on("press", Msg.CheckRules())
      )
    )
}

export function applied(countForms: number) {
  return { title: "Rules applied  ·  " + count(countForms) + " eligible forms", lines: [], ok: true }
}
