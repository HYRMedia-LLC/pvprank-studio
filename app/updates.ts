import { RuneHostFn, RuneShell } from "@just-be/effect-rune"
import { Command } from "effect/ui"
import * as Effect from "effect/Effect"
import * as S from "effect/Schema"
import * as Stream from "effect/Stream"
import { version } from "../package.json"
import { type H, type Model, Msg, UpdateOffer, inputs, same, willpower } from "./model.ts"
import { center, heading, line, note } from "./display.ts"

const check = RuneHostFn.make("checkUpdates", { args: S.Boolean, success: S.NullOr(UpdateOffer) })
const restart = RuneHostFn.make("restartStudio", { args: S.Null, success: S.Null })
export const RestartStudio = Command.make("studio/RestartStudio", { args: {} }, () =>
  restart(null).pipe(Effect.as(Msg.Focused()), Effect.catch(error =>
    Effect.succeed(Msg.RestartFailed({ message: error.message }))))
)
const install = RuneHostFn.stream("installUpdate", {
  args: UpdateOffer, item: S.Union([S.Number, S.String]), error: S.String
})
const failed = (error: { message: string }) => Effect.succeed(Msg.UpdateFailed({ message: error.message }))
export const CheckUpdates = Command.make("studio/CheckUpdates", { args: { previews: S.Boolean } }, ({ previews }) =>
  check(previews).pipe(Effect.map(offer => Msg.CheckedUpdates({ offer })), Effect.catch(failed))
)
export const ReleaseNotes = Command.make("studio/ReleaseNotes", { args: { version: S.String } }, ({ version }) =>
  RuneShell.openUrl("https://github.com/HYRMedia-LLC/pvprank-studio/releases" + (version ? "/tag/v" + version : ""))
    .pipe(Effect.as(Msg.Focused()), Effect.catch(failed))
)
export const installing = (offer: typeof UpdateOffer.Type) => install(offer).pipe(
  Stream.map(item => typeof item === "number" ? Msg.Downloaded({ percent: item }) : Msg.Installed({ message: item })),
  Stream.catch(e => Stream.succeed(Msg.UpdateFailed({ message: typeof e === "string" ? e : e.message })))
)

function installed(stage: Model["updates"]["stage"]) {
  return stage === "installed" || stage === "restartFailed"
}

export function updateBusy({ updates: u }: Model) {
  return u.stage === "checking" || u.stage === "installing" || installed(u.stage)
}

export function installBlock(model: Model) {
  const action = model.updates.stage === "installed" ? "restarting Studio" : "installing the update"
  if (model.saving || model.job || model.publication.busy) return `Wait for the current task to finish before ${action}.`
  if (model.screen === "setup") return `Finish the new format or return to the league list before ${action}.`
  if (model.hasCup && !same(inputs(model.editor), model.saved?.draft ?? willpower)) return `Save your revision before ${action}.`
  return ""
}

export function updateLabel({ updates: u }: Model) {
  if (u.stage === "installing") return u.percent === 100 ? "Installing…" : `Update ${u.percent}%`
  return installed(u.stage) ? "Update installed" : u.stage === "available" && u.offer?.supported ? "Update available" : "Updates"
}

export function updates(h: H, model: Model) {
  const { open, previews, stage, offer, percent, message } = model.updates
  if (!open) return null
  const block = installBlock(model)
  const busy = updateBusy(model)
  const hasError = stage === "error" || stage === "restartFailed"
  const status = {
    idle: "Check GitHub Releases for a newer version.",
    checking: "Checking GitHub Releases…",
    current: previews ? "Studio is up to date." : "No newer stable release is available.",
    available: `Studio ${offer?.version}${offer?.prerelease ? "  ·  Prerelease" : ""}`,
    installing: percent === 100 ? "Verifying and installing…" : percent ? `Downloading… ${percent}%` : "Checking the release signature…",
    installed: message,
    restartFailed: `${message} Quit Studio and reopen the updated app.`,
    error: message
  }[stage]
  const sheet = h.kit.sheet.key("software-updates").prop("open", true).prop("title", "Software updates")
    .prop("description", `Running version  ·  PvPRank Studio ${version}`)
    .prop("width", 500)
  return (stage === "installing" ? sheet : sheet.on("close", Msg.Updates({ open: false }))).children(
      h.col.style({ w: "full", gap: 12 }).children(
        h.text.key("update-status").style({ ...heading, size: 15, role: hasError ? "alert" : "status",
          color: hasError ? "danger" : stage === "installed" || stage === "current" ? "success" : "text", lines: 4 }).children(status),
        stage === "available" && offer ? offer.supported ?
          note(h, `${(offer.size / 1048576).toFixed(1)} MiB  ·  Studio checks the release signature and package checksum before installation.`, { lines: 3 }) :
          note(h, "No compatible update package is available. Check the release notes or try again later.", { lines: 3, color: "warning" }) : null,
        stage === "installing" ? note(h, "Keep Studio open. Follow any installer prompts.", { lines: 2 }) : null,
        block && ((stage === "available" && offer?.supported) || (stage === "installed" && model.mac))
          ? note(h, block, { color: "warning", lines: 2 }) : null,
        !installed(stage) ? h.kit.checkbox.key("update-previews").prop("label", "Include prereleases")
          .prop("checked", previews).prop("disabled", busy).on("change", include => Msg.Previews({ include })) : null,
        line(h),
        h.row.style(center).children(
          !busy ? h.kit.button.key("release-notes").prop("label", offer ? "Release notes" : "All releases")
            .on("press", Msg.ReleaseNotes()) : null, h.spacer,
          stage === "installed" && model.mac ?
            h.kit.button.key("restart-studio").prop("label", "Restart Studio").prop("disabled", !!block)
              .prop("variant", "submit").on("press", Msg.RestartStudio()) :
          stage === "available" && offer?.supported ?
            h.kit.button.key("install-update").prop("label", "Download and install").prop("disabled", !!block)
              .prop("variant", "submit").on("press", Msg.InstallUpdate()) :
            !busy ? h.kit.button.key("check-updates").prop("label", stage === "idle" ? "Check for updates" : "Check again")
              .prop("variant", "submit").on("press", Msg.CheckUpdates()) : null
        )
      )
    )
}
