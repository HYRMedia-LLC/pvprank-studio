use effect_rune::{Registration, Registry};
use effect_rune_runner::RunnerState;
use rune::{col, row};

#[derive(serde::Deserialize)]
struct TableRow {
    selected: bool,
    enabled: bool,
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
        .with(Registration::container::<TableRow, ()>(
            "TableRow",
            |props, emit, kit, children| {
                let row = row().children(children);
                if !props.enabled {
                    return row;
                }
                let row = row
                    .role("button")
                    .focusable(true)
                    .press_on_return()
                    .focus_selected(props.selected)
                    .on_press_tx(move |_: &mut RunnerState, tx| emit.send_tx("event", (), tx));
                kit.interactive(if props.selected {
                    row.fill(kit.c.pressed)
                } else {
                    row
                })
            },
        ))
}
