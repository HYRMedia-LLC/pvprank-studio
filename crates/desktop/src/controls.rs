use effect_rune::{Registration, Registry};
use effect_rune_runner::RunnerState;
use rune::{PopupItem, PopupMenu, col, row};

#[derive(serde::Deserialize)]
struct TableRow {
    selected: bool,
    enabled: bool,
    /// Offer "Delete format…" on a secondary press (right-click or Shift+F10).
    #[serde(default)]
    deletable: bool,
}

pub fn registry() -> Registry<RunnerState> {
    Registry::kit()
        .with(Registration::container::<serde::de::IgnoredAny, _>(
            "StudioWindow",
            |_, emit, _, children| {
                col()
                    .children(children)
                    .on_layout(move |_: &mut RunnerState, [_, _, width, _]| {
                        emit.send((width, cfg!(target_os = "macos")));
                    })
            },
        ))
        .with(Registration::container::<TableRow, &'static str>(
            "TableRow",
            |props, emit, kit, children| {
                let row = row().children(children);
                if !props.enabled {
                    return row;
                }
                let press = emit.clone();
                let mut row = row
                    .role("button")
                    .focusable(true)
                    .press_on_return()
                    .focus_selected(props.selected)
                    .on_press_tx(move |_: &mut RunnerState, tx| press.send_tx("event", "open", tx));
                if props.deletable {
                    row = row.on_secondary_press(move |_: &mut RunnerState, at, tx| {
                        // Linux has no native pop-up menu. The confirmation sheet still asks.
                        if !rune::popup_menu_supported() {
                            return emit.send_tx("event", "delete", tx);
                        }
                        let emit = emit.clone();
                        let menu =
                            PopupMenu::new().item(PopupItem::new("delete", "Delete format…"));
                        tx.popup_menu(menu, at, move |_: &mut RunnerState, picked, tx| {
                            if picked == Some("delete") {
                                emit.send_tx("event", "delete", tx);
                            }
                        });
                    });
                }
                kit.interactive(if props.selected {
                    row.fill(kit.c.pressed)
                } else {
                    row
                })
            },
        ))
}
