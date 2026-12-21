import { defineRuneContainer } from "@just-be/effect-rune"
import { type H, type Model, type Run, Msg, inputs, same, sidebarVisible } from "./model.ts"
import { sidebar, start } from "./start.ts"
import { rules } from "./rules.ts"
import { deleteFormat, library } from "./library.ts"
import { ruleTools } from "./tools.ts"
import { inspector, movesEditor } from "./inspector.ts"
import { compare, rankings } from "./rankings.ts"
import { updates, updateLabel } from "./updates.ts"
import { publish } from "./publish.ts"
import { balance, meta, optimize } from "./analysis.ts"
import { center, count, heading, line, note, scenario } from "./display.ts"

const StudioWindow = defineRuneContainer<{}, [number, boolean]>("StudioWindow")
const tabs = ["Rankings", "Balance", "Optimize", "Compare", "Meta", "Publish"] as const

function panel(h: H, model: Model, run: Run) {
  switch (model.tab) {
    case "Rankings": return rankings(h, model, run)
    case "Balance": return balance(h, model, run)
    case "Optimize": return optimize(h, model, run)
    case "Compare": return compare(h, model, run)
    case "Publish": return publish(h, model, run)
    case "Meta": return meta(h, model, run)
  }
}

function workspace(h: H, model: Model) {
  const draft = inputs(model.editor)
  const { run, job } = model
  const report = run?.report
  const stale = run && !same(draft, run.draft)
  const status = job === "analyze" ? "Running local battles…" :
    job === "optimize" ? "Testing rule changes…" : !run ? "No results" :
    stale ? "Out of date" : "Complete"
  const alert = model.error || (model.saveError ? "Save failed. " + model.saveError : "")
  return h.col.style({ w: "full", h: "full", px: 22, pt: 20, pb: 14, gap: 16 }).children(
    h.row.style(center).children(
      h.col.style({ gap: 5, grow: 1, shrink: true }).children(
        h.text.key("title").style({ ...heading, size: 24, truncate: true }).children(draft.name || "Untitled cup"),
        note(h, scenario(draft), { size: 13, truncate: true })
      ),
      model.saved ? h.kit.button.key("delete-format").prop("label", "Delete").prop("variant", "ghost")
        .prop("disabled", !!job || model.saving || !model.revisions).on("press", Msg.DeleteFormat({ id: model.saved.id })) : null,
      h.kit.button.key("duplicate").prop("label", "Duplicate").prop("variant", "ghost")
        .prop("disabled", !!job || model.saving).on("press", Msg.Open({ draft: { ...draft, name: draft.name + " copy" }, id: null })),
      model.details || !model.inspector.open ? h.kit.button.key("show-rules").prop("label", "Cup rules")
        .on("press", model.details ? Msg.HideDetails() : Msg.Resize({ pane: "inspector", width: model.inspector.width, open: true })) : null,
      h.kit.button.key("run").prop("label", job === "analyze" ? "Running…" : model.error && !run ? "Retry" : "Run rankings")
        .prop("disabled", !!job).prop("variant", "submit").prop("size", "extraLarge").on("press", Msg.Run())
    ),
    alert ? h.text.key("error").style({
      fill: "#e45a4714", color: "danger", pad: 10, radius: 6, role: "alert", selectable: true, lines: 4, help: alert
    }).children(alert) : null,
    model.saveError && model.saved ? h.kit.button.key("save-new").prop("label", "Save as new project")
      .prop("disabled", model.saving).on("press", Msg.Save({ asNew: true })) : null,
    stale ? note(h, "Out of date  ·  Showing " + run.draft.name + "  ·  " + scenario(run.draft), { color: "warning", weight: "medium" }) : null,
    run ? h.kit.tabs.key("tabs").prop("label", "Workspace").prop("fit", true)
      .prop("value", model.tab).prop("options", tabs.map(value => ({ value, label: value })))
      .on("change", value => Msg.PickTab({ tab: tabs.find(tab => tab === value) ?? "Rankings" })) : null,
    run ? panel(h, model, run) :
      h.col.style({ w: "full", grow: 1, justify: "center", align: "center", gap: 8 }).children(
        h.text.style(heading).children(job ? "Ranking eligible forms…" : "No completed run"),
        note(h, job ? "Studio is simulating the full field on this device." : "Check the cup rules and run the rankings.")
      ),
    line(h),
    h.row.style(center).children(
      h.box.style({ w: 7, h: 7, radius: 4, fill: alert ? "danger" : job ? "accent" : stale ? "warning" : run ? "success" : "muted" }),
      h.text.key("status").style({ role: "status", font: "smallMedium", size: 12 }).children(status),
      run ? note(h, run.time, { help: "Time of the last local Quick run. Each form has equal weight." }) : null, h.spacer,
      report ? h.row.key("field-" + report.rows.length).style({ align: "center", gap: 4 }).children(
        note(h, count(report.rows.length)), note(h, "eligible forms   ·  "),
        note(h, count(report.pairs)), note(h, "matchups", { help: "Distinct pairs, excluding mirror matches." })
      ) : null,
      h.kit.button.key("updates").prop("label", updateLabel(model)).on("press", Msg.Updates({ open: true }))
    )
  )
}

export const view = (h: H, model: Model) =>
  StudioWindow<typeof Msg.Type>({}, ([width, mac]) => Msg.Window({ width, mac }))
    .key("window").style({ w: "full", h: "full", fill: "bg" }).children(
      // Rune caches text colors in each subtree. Replace it when the palette changes.
      h.kit.splitView.key("studio-" + model.theme).style({ w: "full", h: "full" }).prop("flat", true)
        .prop("titlebarInset", model.mac ? 84 : 0)
        .prop("sidebar", {
          ...model.sidebar, open: sidebarVisible(model),
          min: 210, max: 310, bare: true
        })
        .prop("inspector", model.screen === "workspace" ? { ...model.inspector, min: 304, max: 420, bare: true } : undefined)
        .on("resize", change => Msg.Resize(change))
        .children(sidebar(h, model), model.screen === "workspace" ? workspace(h, model) : start(h, model),
          model.screen !== "workspace" ? null : model.details ? inspector(h, model) : rules(h, model)),
      library(h, model), deleteFormat(h, model), ruleTools(h, model), movesEditor(h, model), updates(h, model),
      h.menu.key("cup-menu").title("Cup").children(
        h.menuItem.label("New format").keys("mod+n").disabled(model.updates.open || model.saving || model.job === "optimize").on("select", Msg.NewFormat()),
        h.menuItem.label("Formats and history").keys("mod+o").disabled(model.updates.open).on("select", Msg.History()),
        h.menuItem.label("Rule tools").disabled(model.screen !== "workspace" || model.updates.open).on("select", Msg.Tools()),
        h.menuItem.label("Delete format…").disabled(model.screen !== "workspace" || model.updates.open || !model.saved || !model.revisions || !!model.job || model.saving).on("select", Msg.DeleteFormat({ id: model.saved?.id ?? null })),
        h.menuItem.label("Save revision").keys("mod+s").disabled(model.screen !== "workspace" || model.updates.open || model.saving).on("select", Msg.Save({ asNew: false })),
        h.menuSeparator,
        h.menuItem.label("Run rankings").keys("mod+r").disabled(model.screen !== "workspace" || model.updates.open || !!model.job).on("select", Msg.Run()),
        h.menuItem.label("Find Pokémon").keys("mod+f").disabled(model.screen !== "workspace" || model.updates.open || !model.run).on("select", Msg.Find())
      ),
      h.menu.key("edit-menu").title("Edit").children(
        h.menuItem.label("Undo rule edit").keys("mod+z").disabled(model.screen !== "workspace" || model.updates.open || !model.past.length).on("select", Msg.Undo()),
        h.menuItem.label("Redo rule edit").keys("mod+shift+z").disabled(model.screen !== "workspace" || model.updates.open || !model.future.length).on("select", Msg.Redo()),
        h.menuSeparator,
        h.menuItem.role("cut"), h.menuItem.role("copy"), h.menuItem.role("paste"), h.menuItem.role("selectAll")
      ),
      h.menu.key("help-menu").title("Help").children(
        h.menuItem.label("Software updates…").on("select", Msg.Updates({ open: true }))
      )
    )
