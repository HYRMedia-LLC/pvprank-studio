//! The window: the split view, the workspace header and status bar, the sheets and the menus.

use rune::{Cx, El, col, el, spacer};
use rune_kit::shell::SplitView;
use rune_kit::{ButtonVariant, ControlSize, Kit};
use std::cell::RefCell;

use super::*;
use crate::appearance;
use crate::draft::inputs;
use crate::studio::{Job, Run, Screen, Studio, Tab};

fn panel(v: &V, run: &Run) -> El {
    match v.app.tab {
        Tab::Rankings => rankings::rankings(v, run),
        Tab::Matchups => matchups::matchups(v, run),
        Tab::Balance => balance::balance(v, run),
        Tab::Optimize => optimize::optimize(v, run),
        Tab::Compare => rankings::compare(v, run),
        Tab::Publish => publish::publish(v, run),
        Tab::Meta => meta::meta(v, run),
    }
}

/// The tabs of the workspace. The kit gives each segment the same width, which cuts the labels of
/// seven tabs in a small window. Here each tab is as wide as its label.
fn tabs(v: &V) -> El {
    let k = v.k;
    let tab = |(i, tab): (usize, &Tab)| {
        let on = v.app.tab == *tab;
        let name = tab.label();
        let color = if on { k.c.text_base } else { k.c.text_muted };
        let segment = row()
            .key(format!("segment{i}"))
            .role("tab")
            .label(name)
            .focusable(true)
            .focus_selected(on)
            .position_in_set(i + 1, Tab::ALL.len())
            .h(24.0)
            .px(8.0)
            .items_center()
            .radius(6.0)
            .on_press_tx(move |s: &mut Studio, _: &mut Tx| s.pick_tab(Tab::ALL[i]))
            .child(rune::text(name).font(k.ty.ui).color(color));
        if on {
            segment.fill(k.c.bg_base).box_shadow(rune::Shadow {
                spread: 0.5,
                color: k.c.border_strong,
                ..Default::default()
            })
        } else {
            k.interactive(segment)
        }
    };
    row()
        .key("tabs")
        .role("tablist")
        .label("Workspace")
        .focus_group()
        .w_full()
        .items_center()
        .justify_between()
        .padding(2.0)
        .radius(8.0)
        .fill(k.c.layer_01)
        .children(Tab::ALL.iter().enumerate().map(tab))
}

fn workspace(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let draft = inputs(&app.editor);
    let run = app.run.as_ref();
    let job = app.job;
    let report = run.map(|r| &r.report);
    let stale = run.filter(|r| !draft.same_results(&r.draft));
    let status = match job {
        Some(Job::Analyze) => "Running local battles…",
        Some(Job::Optimize) => "Testing rule changes…",
        None if run.is_none() => "No results",
        None if stale.is_some() => "Out of date",
        None => "Complete",
    };
    let alert = if !app.error.is_empty() {
        app.error.clone()
    } else if !app.save_error.is_empty() {
        format!("Save failed. {}", app.save_error)
    } else {
        String::new()
    };
    let name = if draft.name.is_empty() {
        "Untitled cup".to_owned()
    } else {
        draft.name.clone()
    };
    let mut header = vec![col().gap(5.0).grow(1.0).shrink().children([
        heading_at(k, name, 24.0).truncate().key("title"),
        row().wrap().gap(8.0).children([
            note_at(k, scenario(&draft), 13.0),
            if app.unsaved_changes() {
                note_at(k, "Unsaved changes", 13.0)
                    .color(k.c.warning.fg)
                    .key("unsaved")
            } else {
                el()
            },
        ]),
    ])];
    if let Some(saved) = &app.saved {
        header.push(
            button(k, "delete-format", "Delete")
                .ghost()
                .disabled(job.is_some() || app.saving || app.revisions.is_none())
                .on({
                    let id = saved.id.clone();
                    move |s, _| s.ask_delete(&id)
                }),
        );
    }
    let copy = studio_formats::Draft {
        name: format!("{} copy", draft.name),
        ..draft.clone()
    };
    header.push(
        button(k, "duplicate", "Duplicate")
            .ghost()
            .disabled(job.is_some() || app.cannot_open_format())
            .on(move |s, _| s.open_format(copy.clone(), None)),
    );
    if app.details || !app.inspector.open {
        let details = app.details;
        header.push(button(k, "show-rules", "Cup rules").on(move |s, _| {
            if details {
                s.hide_details()
            } else {
                s.show_rules()
            }
        }));
    }
    let run_label = if job == Some(Job::Analyze) {
        "Running…"
    } else if !app.error.is_empty() && run.is_none() {
        "Retry"
    } else {
        "Run rankings"
    };
    header.push(
        button(k, "run", run_label)
            .disabled(job.is_some())
            .variant(ButtonVariant::Submit)
            .size(ControlSize::ExtraLarge)
            .on(|s, _| s.run_rankings()),
    );
    let mut body = kids![center().children(header)];
    if !alert.is_empty() {
        body.push(text_alert(k, &alert).key("error"));
    }
    if !app.save_error.is_empty() && app.saved.is_some() {
        body.push(
            button(k, "save-new", "Save as new project")
                .disabled(app.saving)
                .on(|s, _| s.save(true)),
        );
    }
    if let Some(warning) = app.workspace_warning() {
        body.push(
            center().key("data-warning").children([
                note(k, warning)
                    .role("alert")
                    .color(k.c.warning.fg)
                    .max_lines(3)
                    .grow(1.0)
                    .shrink(),
                button(k, "warning-updates", "Updates").on(|s, _| s.show_updates(true)),
                button(k, "dismiss-warning", "Dismiss")
                    .ghost()
                    .on(|s, _| s.dismiss_warning()),
            ]),
        );
    }
    if let Some(notice) = app.data_notice() {
        body.push(
            center().key("data-notice").children([
                note(k, notice).role("status").grow(1.0).shrink(),
                button(k, "dismiss-data-notice", "Dismiss")
                    .ghost()
                    .on(|s, _| s.live.notice.clear()),
            ]),
        );
    }
    if !app.notice.is_empty() {
        let mut notice = vec![
            note(k, app.notice.clone())
                .role("status")
                .grow(1.0)
                .shrink(),
        ];
        if app.notice_undo {
            notice.push(
                button(k, "notice-undo", "Undo")
                    .disabled(app.saving)
                    .on(|s, _| s.undo()),
            );
        }
        notice.push(
            button(k, "dismiss-notice", "Dismiss")
                .ghost()
                .on(|s, _| s.dismiss_notice()),
        );
        body.push(center().key("notice").children(notice));
    }
    if stale.is_some() {
        // After an error, a new run of the same rules cannot help.
        let next = if app.error.is_empty() {
            " Select Run rankings."
        } else {
            ""
        };
        body.push(
            note(
                k,
                format!("Out of date  ·  The rules changed after this run.{next}"),
            )
            .color(k.c.warning.fg)
            .font(sized(k.ty.small, 12.0, Some(MEDIUM))),
        );
    }
    match run {
        Some(run) => {
            body.push(tabs(v));
            body.push(panel(v, run));
        }
        None => body.push(
            col()
                .w_full()
                .grow(1.0)
                .justify_center()
                .items_center()
                .gap(8.0)
                .children([
                    heading(
                        k,
                        if job.is_some() {
                            "Ranking eligible forms…"
                        } else {
                            "No completed run"
                        },
                    ),
                    note(
                        k,
                        if job.is_some() {
                            "Studio is simulating the full field on this device."
                        } else {
                            "Check the cup rules and run the rankings."
                        },
                    ),
                ]),
        ),
    }
    body.push(line(k));
    let dot = if !alert.is_empty() {
        k.c.danger.fg
    } else if job.is_some() {
        k.c.bg_accent
    } else if stale.is_some() {
        k.c.warning.fg
    } else if run.is_some() {
        k.c.success.fg
    } else {
        k.c.text_muted
    };
    let mut status_row = vec![
        el().w(7.0).h(7.0).radius(4.0).fill(dot),
        text_status(k, status).key("status"),
    ];
    if let Some(run) = run {
        status_row.push(
            note(k, run.time.clone())
                .help("Time of the last local Quick run. Each form has equal weight."),
        );
    }
    status_row.push(spacer());
    if let Some(report) = report {
        status_row.push(
            row()
                .key(format!("field-{}", report.rows.len()))
                .items_center()
                .gap(4.0)
                .children([
                    note(k, count(report.rows.len())),
                    note(k, "eligible forms   ·  "),
                    note(
                        k,
                        count(report.rows.len() * report.rows.len().saturating_sub(1) / 2),
                    ),
                    note(k, "matchups").help("Distinct pairs, excluding mirror matches."),
                ]),
        );
    }
    status_row.push(button(k, "updates", app.update_label()).on(|s, _| s.show_updates(true)));
    body.push(center().children(status_row));
    col()
        .w_full()
        .h_full()
        .px(22.0)
        .pt(20.0)
        .pb(14.0)
        .gap(16.0)
        .children(body)
}

fn text_alert(k: &Kit, alert: &str) -> El {
    rune::text(alert.to_owned())
        .font(k.ty.ui)
        .color(k.c.danger.fg)
        .wrap()
        .max_lines(4)
        .selectable(true)
        .fill(rune::color::hex("#e45a4714").unwrap())
        .padding(10.0)
        .radius(6.0)
        .role("alert")
        .help(alert.to_owned())
}

fn text_status(k: &Kit, status: &str) -> El {
    rune::text(status.to_owned())
        .font(sized(k.ty.small_medium, 12.0, None))
        .color(k.c.text_base)
        .wrap()
        .role("status")
}

/// The window's view.
pub fn view(app: &Studio, cx: &mut Cx<Studio>) -> El {
    let k = appearance::kit(app.theme, cx.system_dark());
    let v = V {
        app,
        k: &k,
        layer: RefCell::new(Vec::new()),
    };
    let workspace_screen = app.screen == Screen::Workspace;
    let main = if workspace_screen {
        workspace(&v)
    } else {
        start::start(&v)
    };
    let mut split = SplitView::new(main).sidebar(
        &app.sidebar_pane.state,
        |s: &mut Studio| &mut s.sidebar_pane.state,
        start::sidebar(&v),
    );
    if workspace_screen {
        let content = if app.details {
            inspector::inspector(&v)
        } else {
            rules::rules(&v)
        };
        split = split.inspector(
            &app.inspector_pane.state,
            |s: &mut Studio| &mut s.inspector_pane.state,
            content,
        );
    }
    let split = keyed(
        split
            .flat_main(true)
            .titlebar_inset(if app.mac { 84.0 } else { 0.0 })
            .build(&k),
        format!("studio-{}", app.theme.label()),
    )
    .w_full()
    .h_full();
    let mut window = vec![split];
    for sheet in [
        library::library,
        library::delete_format,
        tools::rule_tools,
        inspector::moves_editor,
        updates::updates,
    ] {
        if let Some(el) = sheet(&v) {
            window.push(el);
        }
    }
    let window = col()
        .children(window)
        .on_layout_tx(|s: &mut Studio, [_, _, width, _], _| s.resized(width))
        .key("window")
        .w_full()
        .h_full()
        .fill(k.c.bg_base);
    let base = col()
        .w_full()
        .h_full()
        .fill(k.c.page)
        .key("studio")
        .child(window);
    rune_kit::root(base, v.layer.into_inner())
}

/// A modal sheet: the dialog goes to the overlay layer with its own lists after it. The tree
/// keeps an empty element with the sheet's key.
pub fn sheet(v: &V, key: &str, dialog: impl FnOnce(&V) -> rune_kit::Dialog) -> El {
    let inner = V {
        app: v.app,
        k: v.k,
        layer: RefCell::new(Vec::new()),
    };
    let dialog = dialog(&inner);
    let mut layer = v.layer.borrow_mut();
    dialog.build(v.k, &mut layer);
    layer.extend(inner.layer.into_inner());
    el().key(key.to_owned())
}
