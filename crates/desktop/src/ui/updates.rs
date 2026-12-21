//! The Software updates sheet.

use rune::{El, col, spacer};
use rune_kit::{ButtonVariant, Checkbox, Dialog};

use super::workspace::sheet;
use super::*;
use crate::studio::{Studio, UpdateStage};

pub fn updates(v: &V) -> Option<El> {
    let app = v.app;
    let u = &app.updates;
    if !u.open {
        return None;
    }
    Some(sheet(v, "software-updates", |v| {
        let k = v.k;
        let block = app.install_block();
        let busy = app.update_busy();
        let installed = matches!(u.stage, UpdateStage::Installed | UpdateStage::RestartFailed);
        let error = matches!(u.stage, UpdateStage::Error | UpdateStage::RestartFailed);
        let offer = u.offer.as_ref();
        let supported = offer.is_some_and(|o| o.supported);
        let status = match u.stage {
            UpdateStage::Idle => "Check GitHub Releases for a newer version.".to_owned(),
            UpdateStage::Checking => "Checking GitHub Releases…".to_owned(),
            UpdateStage::Current if u.previews => "Studio is up to date.".to_owned(),
            UpdateStage::Current => "No newer stable release is available.".to_owned(),
            UpdateStage::Available => format!(
                "Studio {}{}",
                offer.map_or("undefined", |o| o.version.as_str()),
                if offer.is_some_and(|o| o.prerelease) {
                    "  ·  Prerelease"
                } else {
                    ""
                }
            ),
            UpdateStage::Installing if u.percent == 100 => "Verifying and installing…".to_owned(),
            UpdateStage::Installing if u.percent > 0 => format!("Downloading… {}%", u.percent),
            UpdateStage::Installing => "Checking the release signature…".to_owned(),
            UpdateStage::Installed | UpdateStage::Error => u.message.clone(),
            UpdateStage::RestartFailed => {
                format!("{} Quit Studio and reopen the updated app.", u.message)
            }
        };
        let tone = if error {
            k.c.danger.fg
        } else if matches!(u.stage, UpdateStage::Installed | UpdateStage::Current) {
            k.c.success.fg
        } else {
            k.c.text_base
        };
        let mut body = vec![
            heading_at(k, status, 15.0)
                .role(if error { "alert" } else { "status" })
                .color(tone)
                .max_lines(4)
                .key("update-status"),
        ];
        if let (UpdateStage::Available, Some(o)) = (u.stage, offer) {
            body.push(if o.supported {
                note(
                    k,
                    format!(
                        "{} MiB  ·  Studio checks the release signature and package checksum before installation.",
                        fixed(o.size as f64 / 1048576.0, 1)
                    ),
                )
                .max_lines(3)
            } else {
                note(k, "No compatible update package is available. Check the release notes or try again later.")
                    .max_lines(3)
                    .color(k.c.warning.fg)
            });
        }
        if u.stage == UpdateStage::Installing {
            body.push(note(k, "Keep Studio open. Follow any installer prompts.").max_lines(2));
        }
        if !block.is_empty()
            && ((u.stage == UpdateStage::Available && supported)
                || (u.stage == UpdateStage::Installed && app.mac))
        {
            body.push(note(k, block.clone()).color(k.c.warning.fg).max_lines(2));
        }
        if !installed {
            body.push(keyed(
                Checkbox::new(u.previews)
                    .indeterminate(false)
                    .disabled(busy)
                    .on_toggle(|s: &mut Studio| s.include_previews(!s.updates.previews))
                    .label("Include prereleases")
                    .build(k),
                "update-previews",
            ));
        }
        body.push(line(k));
        let mut actions = Vec::new();
        if !busy {
            actions.push(
                button(
                    k,
                    "release-notes",
                    if offer.is_some() {
                        "Release notes"
                    } else {
                        "All releases"
                    },
                )
                .on(|s, tx| s.release_notes(tx)),
            );
        }
        actions.push(spacer());
        if u.stage == UpdateStage::Installed && app.mac {
            actions.push(
                button(k, "restart-studio", "Restart Studio")
                    .disabled(!block.is_empty())
                    .variant(ButtonVariant::Submit)
                    .on(|s, _| s.restart()),
            );
        } else if u.stage == UpdateStage::Available && supported {
            actions.push(
                button(k, "install-update", "Download and install")
                    .disabled(!block.is_empty())
                    .variant(ButtonVariant::Submit)
                    .on(|s, _| s.install_update()),
            );
        } else if !busy {
            actions.push(
                button(
                    k,
                    "check-updates",
                    if u.stage == UpdateStage::Idle {
                        "Check for updates"
                    } else {
                        "Check again"
                    },
                )
                .variant(ButtonVariant::Submit)
                .on(|s, _| s.check_updates()),
            );
        }
        body.push(center().children(actions));
        let dialog = Dialog::new("software-updates", "Software updates")
            .open(true)
            .width(500.0)
            .click_outside(true)
            .child(
                col()
                    .w_full()
                    .padding(16.0)
                    .gap(12.0)
                    .child(col().w_full().gap(12.0).children(body)),
            )
            .fit()
            .description(format!(
                "Running version  ·  PvPRank Studio {}",
                env!("CARGO_PKG_VERSION")
            ));
        if u.stage == UpdateStage::Installing {
            dialog
        } else {
            dialog.on_close(|s: &mut Studio| s.show_updates(false))
        }
    }))
}
