import { type H, type Model, type Run, Msg, inputs, same } from "./model.ts"
import { rules } from "./rules.ts"
import { library } from "./library.ts"
import { ruleTools } from "./tools.ts"
import { inspector, movesEditor } from "./inspector.ts"
import { compare, rankings } from "./rankings.ts"
import { balance, meta, optimize } from "./analysis.ts"
import { center, count, heading, line, metric, note, ratio, scenario } from "./display.ts"

const tabs = ["Rankings", "Balance", "Optimize", "Compare", "Meta"] as const

function panel(h: H, model: Model, run: Run) {
  switch (model.tab) {
    case "Rankings": return rankings(h, model, run)
    case "Balance": return balance(h, model, run)
    case "Optimize": return optimize(h, model, run)
    case "Compare": return compare(h, model, run)
    case "Meta": return meta(h, model, run)
  }
}

function workspace(h: H, model: Model) {
  const draft = inputs(model.editor)
  const { run, job } = model
  const report = run?.report
  const peak = report?.threats[0]
  const stale = run && !same(draft, run.draft)
  const status = job === "analyze" ? "Running local battles…" :
    job === "optimize" ? "Testing rule changes…" : !run ? "No results" :
    stale ? "Out of date" : "Complete"
  const alert = model.error || (model.saveError ? "Save failed. " + model.saveError : "")
  return h.col.style({ w: "full", h: "full", px: 20, pt: 18, pb: 12, gap: 14 }).children(
    h.row.style(center).children(
      h.col.style({ gap: 5, grow: 1, shrink: true }).children(
        h.text.key("title").style({ ...heading, size: 24, truncate: true }).children(draft.name || "Untitled cup"),
        note(h, "Quick  ·  " + scenario(draft))
      ),
      h.kit.button.key("run").prop("label", job === "analyze" ? "Running…" : model.error && !run ? "Retry" : "Run rankings")
        .prop("disabled", !!job).prop("variant", "submit").prop("size", "large").on("press", Msg.Run())
    ),
    alert ? h.text.key("error").style({
      fill: "#e45a4714", color: "danger", pad: 10, radius: 6, role: "alert", selectable: true, lines: 4, help: alert
    }).children(alert) : null,
    stale ? note(h, "Out of date  ·  Showing " + run.draft.name + "  ·  " + scenario(run.draft), { color: "warning", weight: "medium" }) : null,
    report ? h.row.key("field-" + report.rows.length).style({ ...center, gap: 12, py: 4 }).children(
      metric(h, "Eligible forms", count(report.rows.length)),
      metric(h, "Matchups", count(report.pairs), "Distinct pairs, excluding mirror matches."),
      metric(h, "Hard pairs", ratio(report.hardPairs, report.pairs), "The winner has a raw rating of 700 or more."),
      metric(h, "Peak pressure", peak ? ratio(peak.pressure) : "N/A", "Highest pressure in the equal-weight field.")
    ) : null,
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
      run ? note(h, "·  " + run.time) : null, h.spacer,
      note(h, "Local  ·  Quick  ·  Equal weights")
    )
  )
}

export const view = (h: H, model: Model) => h.col.style({ w: "full", h: "full", fill: "bg" }).children(
  h.kit.splitView.key("studio").style({ w: "full", h: "full" }).prop("title", "PvPRank Studio")
    .prop("sidebar", { ...model.sidebar, min: 296, max: 394, bare: true })
    .prop("inspector", { ...model.inspector, min: 300, max: 420 })
    .on("resize", change => Msg.Resize(change))
    .children(rules(h, model), workspace(h, model), inspector(h, model)),
  library(h, model), ruleTools(h, model), movesEditor(h, model),
  h.menu.key("cup-menu").title("Cup").children(
    h.menuItem.label("Formats and history").keys("mod+o").on("select", Msg.History()),
    h.menuItem.label("Rule tools").on("select", Msg.Tools()),
    h.menuItem.label("Save revision").keys("mod+s").disabled(model.saving).on("select", Msg.Save()),
    h.menuSeparator,
    h.menuItem.label("Run rankings").keys("mod+r").disabled(!!model.job).on("select", Msg.Run()),
    h.menuItem.label("Find Pokémon").keys("mod+f").disabled(!model.run).on("select", Msg.Find())
  ),
  h.menu.key("edit-menu").title("Edit").children(
    h.menuItem.label("Undo rule edit").keys("mod+z").disabled(!model.past.length).on("select", Msg.Undo()),
    h.menuItem.label("Redo rule edit").keys("mod+shift+z").disabled(!model.future.length).on("select", Msg.Redo()),
    h.menuSeparator,
    h.menuItem.role("cut"), h.menuItem.role("copy"), h.menuItem.role("paste"), h.menuItem.role("selectAll")
  )
)
