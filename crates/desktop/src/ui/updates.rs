//! The Software updates sheet.

use rune::{El, col, spacer};
use rune_kit::{ButtonVariant, Checkbox, Dialog};

use super::workspace::sheet;
use super::*;
use crate::studio::{Studio, UpdateStage, day, rank_warning};

/// The game data in use, and the last check on PvPRank.
fn game_data(v: &V) -> El {
    let (k, live) = (v.k, &v.app.live);
    let data = studio_formats::data();
    let date = day(&data.timestamp);
    let commit = data.commit.get(..12).unwrap_or(&data.commit);
    let waits = live.waits();
    let (status, color) = if live.checking {
        ("Checking PvPRank…".to_owned(), k.c.text_muted)
    } else if waits {
        let text = "New game data is ready. Studio uses it when the current task ends.";
        (text.to_owned(), k.c.text_base)
    } else if !live.error.is_empty() {
        let text = format!("Studio uses the game data of {date}. It could not reach PvPRank.");
        (text, k.c.warning.fg)
    } else {
        let text = "Studio follows the game data of PvPRank.";
        (text.to_owned(), k.c.text_muted)
    };
    let mut out = kids![
        center().children([
            heading_at(k, "Game data", 15.0),
            spacer(),
            button(k, "check-data", "Check now")
                .disabled(live.checking || waits)
                .on(|s, _| s.check_data()),
        ]),
        note(k, format!("{date}  ·  PvPoke {commit}")).key("data-version"),
        note(k, status)
            .role("status")
            .color(color)
            .max_lines(3)
            .key("data-status"),
    ];
    if !live.checking && !live.error.is_empty() {
        out.push(note(k, live.error.clone()).max_lines(3).key("data-error"));
    }
    if let Some(time) = &live.checked {
        out.push(note(k, format!("Last good check: {time}")).key("data-checked"));
    }
    if !live.keep_error.is_empty() {
        let text = format!(
            "Studio could not keep this data for the next start. {}",
            live.keep_error
        );
        out.push(note(k, text).color(k.c.warning.fg).max_lines(3));
    }
    if let Some(warning) = rank_warning() {
        out.push(
            note(k, warning)
                .role("alert")
                .color(k.c.warning.fg)
                .max_lines(3)
                .key("data-ranks"),
        );
    }
    col().key("game-data").w_full().gap(6.0).children(out)
}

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
            UpdateStage::Available => match offer {
                Some(o) if o.prerelease => format!("Studio {}  ·  Prerelease", o.version),
                Some(o) => format!("Studio {}", o.version),
                None => "A newer version is available.".to_owned(),
            },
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
        if let Some(block) = &block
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
                    .disabled(block.is_some())
                    .variant(ButtonVariant::Submit)
                    .on(|s, _| s.restart()),
            );
        } else if u.stage == UpdateStage::Available && supported {
            actions.push(
                button(k, "install-update", "Download and install")
                    .disabled(block.is_some())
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
        body.push(line(k));
        body.push(game_data(v));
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
