import { defineRuneContainer } from "@just-be/effect-rune"
import { Appearance, Msg, named, willpower, type Draft, type H, type Model, type Revisions } from "./model.ts"
import { cap, center, colors, count, heading, label, line, note, title } from "./display.ts"
import { updateLabel } from "./updates.ts"

const Row = defineRuneContainer<{ selected: boolean, enabled: boolean }, null>("TableRow")
const leagues = [
  { name: "Little League", cp: 500, color: "#3fb4a4" },
  { name: "Great League", cp: 1500, color: "#6099ea" },
  { name: "Ultra League", cp: 2500, color: "#e7a33f" },
  { name: "Master League", cp: 10000, color: "#ad82dc" }
]
const leagueName = (cp: number) => leagues.find(l => l.cp === cp)?.name ?? cap(cp)
const limit = (cp: number) => cp === 10000 ? "No limit" : cap(cp)
const types = Object.keys(colors)

function svgIcon(h: H, svg: string, width: number, height: number) {
  return h.kit.image.bytes(Uint8Array.from(svg, c => c.charCodeAt(0)), "image/svg+xml")
    .prop("width", width).prop("height", height)
}

const mark = `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
  <path d="M2 5L12 1L22 5V12Q22 18 12 23Q2 18 2 12Z" fill="#36374d" stroke="#bac2de" stroke-width="1.5"/>
  <path d="M4 6L12 3L20 6L12 10Z" fill="#a970e7"/>
  <path d="M5 11L12 14L19 11" fill="none" stroke="#f6bf5a" stroke-width="2"/>
  <path d="M6 15L12 18L18 15" fill="none" stroke="#70a8fc" stroke-width="2"/>
</svg>`

function layers(h: H, index: number, color: string) {
  const y = 12 - index * 2
  const paths = Array.from({ length: index }, (_, i) => `<path d="M2 ${y + 4 * (i + 1)}l12 5 12-5"/>`)
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="28" height="26">
    <g stroke="${color}" stroke-width="1.5" stroke-linejoin="round" fill="none">
    <path d="M2 ${y}l12-5 12 5-12 5Z" fill="${color}" fill-opacity=".15"/>${paths.join("")}</g></svg>`
  return svgIcon(h, svg, 28, 26)
}

function recentProjects(revisions: typeof Revisions.Type, saved: Model["saved"]) {
  // History is newest first. Resolve parents before children, including branches.
  const roots = new Map<string, string>()
  for (let i = revisions.length - 1; i >= 0; i--) {
    const { id, parent } = revisions[i]
    roots.set(id, parent ? roots.get(parent) ?? parent : id)
  }
  const selected = saved && roots.get(saved.id)
  const projects = new Map<string, typeof revisions[number]>()
  for (const revision of revisions) {
    const root = roots.get(revision.id)!
    if (!projects.has(root)) projects.set(root, revision)
  }
  return Array.from(projects, ([root, revision]) => ({ root, revision, selected: root === selected }))
}

export function sidebar(h: H, model: Model) {
  const { saving, sidebarQuery, saved, screen, revisions, community } = model
  const query = sidebarQuery.trim().toLowerCase()
  const matches = (draft: Draft) => draft.name.toLowerCase().includes(query)
  const recent = recentProjects(revisions ?? [], saved).filter(p => matches(p.revision.draft))
  const bundled = community?.filter(r => matches(r.draft)) ?? []
  const blocked = saving || model.job === "optimize" || model.publication.busy
  const group = (name: string, total: number) => note(h, name + "  " + total, { ...label, pt: 16, pl: 9 })
  const cup = (draft: Draft, key: string, id: string | null = null, active = !saved && draft.name === model.editor.name) => {
    const initials = draft.name.split(/\s+/).map(word => word[0]).join("").slice(0, 2).toUpperCase()
    const selected = screen === "workspace" && active
    return Row<typeof Msg.Type>({ selected, enabled: !blocked }, () => Msg.Open({ draft, id }))
      .key(key).style({ ...center, radius: 7, px: 10, h: 65, cursor: blocked ? "default" : "pointer", label: draft.name, help: draft.name }).children(
        h.col.style({ w: "full", gap: 5 }).children(
          h.row.style({ ...center, gap: 6 }).children(
            h.text.style({ size: 10, weight: "semibold", color: "textAccent", fill: "pressed", radius: 4, pad: 2 }).children(initials),
            note(h, leagueName(draft.cp)), h.spacer,
            id ? note(h, selected && saved?.id !== id ? "Latest #" + id : "#" + id, { truncate: true, shrink: true }) : null
          ),
          h.text.style({ weight: "semibold", size: 14, truncate: true }).children(draft.name)
        )
      )
  }
  return h.col.style({ w: "full", h: "full", fill: "page", px: 10, pb: 14, gap: 8 }).children(
    h.row.style({ ...center, px: 6, py: 8 }).children(
      svgIcon(h, mark, 21, 21), h.text.style({ ...heading, size: 15 }).children("PvPRank Studio")
    ),
    h.kit.textField.key("sidebar-search").prop("placeholder", "Search formats").prop("value", sidebarQuery)
      .prop("clearButton", !!sidebarQuery).on("change", text => Msg.SidebarSearch({ text })),
    h.kit.listRow.key("new-format").prop("icon", "plus").prop("label", "New format").prop("height", 36)
      .prop("detail", model.mac ? "⌘ N" : "Ctrl N").prop("selected", screen !== "workspace").on("select", Msg.NewFormat()),
    model.hasCup && screen !== "workspace" ? h.kit.listRow.key("resume").prop("icon", "file").prop("label", "Return to draft")
      .prop("subtitle", model.editor.name || "Untitled cup").on("select", Msg.Resume()) : null,
    h.col.key("formats-list").style({ w: "full", grow: 1, minH: 0, gap: 3, scroll: "y" }).children(
      model.libraryError ? note(h, model.libraryError, { color: "danger", lines: 3 }) : null,
      recent.length ? group("Recent", recent.length) : null,
      ...recent.slice(0, 6).map(({ root, revision, selected }) => cup(revision.draft, "recent-" + root, revision.id, selected)),
      recent.length > 6 ? h.kit.listRow.key("all-formats").prop("label", "All revisions…").on("select", Msg.History()) : null,
      matches(willpower) ? group("Examples", 1) : null,
      matches(willpower) ? cup(willpower, "start-willpower") : null,
      model.communityError ? note(h, model.communityError, { color: "danger", lines: 3 }) : null,
      bundled.length ? group("Community", bundled.length) : null,
      ...bundled.map(({ draft, id }) => cup(draft, "bundled-" + id)),
      !recent.length && !bundled.length && !matches(willpower) ? note(h, "No matching formats.", { pad: 10 }) : null
    ),
    line(h),
    screen !== "workspace" ? h.kit.listRow.key("updates").prop("label", updateLabel(model))
      .on("select", Msg.Updates({ open: true })) : null,
    h.kit.listRow.key("formats").prop("label", "Formats & history").prop("icon", "folderOpen").on("select", Msg.History()),
    h.row.style({ ...center, px: 5 }).children(
      note(h, "Appearance"), h.spacer,
      h.kit.select.key("appearance").prop("label", "Appearance").prop("appearance", "inline")
        .prop("value", model.theme).prop("options", Appearance.literals.map(value => ({ label: value, value })))
        .on("change", value => Msg.Theme({ theme: Appearance.literals.find(t => t === value) ?? "System" }))
    ),
    model.themeError ? note(h, model.themeError, { color: "danger" }) : null
  )
}

function chooseLeague(h: H, model: Model) {
  const action = h.kit.button.prop("variant", "ghost").prop("size", "large")
  return h.col.style({ w: 520, gap: 20 }).children(
    h.text.style({ ...heading, size: 24 }).children("Choose a league"),
    h.col.style({ w: "full", gap: 2 }).children(...leagues.map(({ name, cp, color }, index) =>
      Row<typeof Msg.Type>({ selected: false, enabled: true }, () => Msg.Setup({ draft: { ...model.setup, cp } }))
        .key("league-" + cp).style({ ...center, h: 52, radius: 8, gap: 15, px: 6, cursor: "pointer", label: name }).children(
          layers(h, index, color), h.text.style({ weight: "medium", size: 15 }).children(name), h.spacer,
          note(h, limit(cp), { size: 14 }), note(h, "›", { size: 20 })
        )
    )),
    line(h),
    h.row.style(center).children(
      action.key("open-format").prop("label", "Open format").on("press", Msg.History()), h.spacer,
      action.key("import-rules").prop("label", "Import rules…").on("press", Msg.ImportRules())
    )
  )
}

function setup(h: H, { setup: draft, eligible, setupError }: Model) {
  const change = (patch: Partial<Draft>) => Msg.Setup({ draft: { ...draft, ...patch } })
  const ghost = h.kit.button.prop("variant", "ghost").prop("size", "large")
  return h.col.style({ w: 520, gap: 17 }).children(
    h.row.style(center).children(
      ghost.key("back-league").prop("label", "←  " + leagueName(draft.cp)).on("press", Msg.BackLeague()),
      note(h, limit(draft.cp), { size: 13 })
    ),
    h.kit.textField.key("setup-name").prop("placeholder", "Format name").prop("large", true)
      .prop("value", draft.name).on("change", name => Msg.SetupName({ name })),
    h.row.style({ ...center, h: 32 }).children(
      h.text.style({ weight: "semibold" }).children("Eligible types"), h.spacer,
      draft.types.length ? ghost.key("clear-types").prop("label", "Clear selection").on("press", change({ types: [] })) :
        note(h, "All types allowed")
    ),
    h.col.style({ w: "full", gap: 5 }).children(...Array.from({ length: 6 }, (_, i) =>
      h.row.key("choices-" + i).style({ w: "full", gap: 8 }).children(...types.slice(i * 3, i * 3 + 3).map(type => {
        const selected = draft.types.includes(type)
        const next = selected ? draft.types.filter(t => t !== type) : [...draft.types, type]
        return Row<typeof Msg.Type>({ selected, enabled: true }, () => change({ types: next }))
          .key("choose-" + type).style({ w: 168, align: "center", gap: 8, px: 9, h: 35, radius: 6, cursor: "pointer",
            label: title(type) + (selected ? ", allowed" : "") }).children(
            h.box.style({ w: 9, h: 9, radius: 5, fill: colors[type] }),
            h.text.style({ size: 14 }).children(title(type)), h.spacer, selected ? note(h, "✓", { color: "textAccent" }) : null
          )
      }))
    )),
    h.row.style({ ...center, gap: 22 }).children(
      h.kit.toggle.key("setup-shadow").prop("label", "Shadow").prop("checked", draft.shadows).on("change", shadows => change({ shadows })),
      h.kit.toggle.key("setup-mega").prop("label", "Mega").prop("checked", draft.megas).on("change", megas => change({ megas }))
    ),
    line(h),
    h.row.style(center).children(
      setupError ? note(h, setupError, { color: "danger", shrink: true }) :
        note(h, eligible === null ? "Checking eligibility…" : count(eligible) + " eligible forms", { role: "status" }),
      h.spacer, h.kit.button.key("create-format").prop("label", "Create format  →").prop("size", "extraLarge")
        .prop("variant", "submit").prop("disabled", !eligible).on("press", Msg.Open({ draft: named(draft), id: null }))
    )
  )
}

export function start(h: H, model: Model) {
  return h.col.style({ w: "full", h: "full", align: "center", justify: "center", pb: 32 }).children(
    model.screen === "league" ? chooseLeague(h, model) : setup(h, model)
  )
}
