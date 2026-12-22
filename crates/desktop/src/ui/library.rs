//! The Formats and history sheet, the import sheet and the delete confirmation.

use rune::{Anim, Effect, El, ScrollSpec, Spring, Transition, col, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, ControlSize, Dialog, SegmentedControl};

use super::workspace::sheet;
use super::*;
use crate::draft::inputs;
use crate::studio::{ExportKind, Library, Screen, Studio, export_file};

/// A handler that opens `draft`, the revision `id` when it has one.
fn open(draft: &Draft, id: Option<&str>) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    let (draft, id) = (draft.clone(), id.map(str::to_owned));
    move |s, _| s.open_format(draft.clone(), id.clone())
}

/// Opens the import sheet with the focus in its text field.
pub fn import_rules(s: &mut Studio, tx: &mut Tx) {
    s.import_rules();
    tx.focus("import-text", true);
}

fn export(kind: ExportKind) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    move |s, _| s.export(kind)
}

fn exports_panel(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let current = app
        .saved
        .as_ref()
        .filter(|s| s.draft == inputs(&app.editor));
    let offer = |kind: ExportKind| {
        button(k, &format!("export-{}", kind.label()), export_file(kind).0)
            .disabled(app.exchanging || (kind == ExportKind::Project && current.is_none()))
            .on(export(kind))
    };
    let mut out = vec![
        label(
            k,
            current.map_or_else(
                || "Current draft".to_owned(),
                |s| format!("Saved revision #{}", s.id),
            ),
        ),
        center().children([
            offer(ExportKind::Rankings),
            offer(ExportKind::Matrix),
            offer(ExportKind::Rulesheet),
            offer(ExportKind::Report),
        ]),
        note(
            k,
            "Studio uses the draft rules for CSV and Markdown files. Rankings, matrices and reports run a new analysis.",
        ),
        center().children([
            offer(ExportKind::Pvpoke),
            button(k, "show-search", export_file(ExportKind::Search).0)
                .disabled(app.exchanging)
                .on(|s, _| s.show_search()),
            offer(ExportKind::Licenses),
        ]),
        note(k, LOW_FILTER),
    ];
    if let Some(search) = &app.go_search {
        out.push(
            col().w_full().gap(8.0).children([
                labelled_area(
                    k,
                    "search-query",
                    area(&app.search_query, |s| &mut s.search_query, 2, 3, None),
                    "Search for Pokémon GO",
                ),
                center().children([
                    button(k, "copy-search", "Copy search")
                        .variant(ButtonVariant::Submit)
                        .on(|s, tx| s.copy_search(tx)),
                    button(k, "export-search", "Save search and warnings")
                        .disabled(app.exchanging)
                        .on(export(ExportKind::Search)),
                ]),
                note(k, search.warning.clone())
                    .selectable(true)
                    .max_lines(search.warning.chars().count().div_ceil(60) + 12),
            ]),
        );
    } else {
        out.push(note(
            k,
            "GO search shows a search to copy into Pokémon GO. A rulesheet has all the rules in words.",
        ));
    }
    out.push(line(k));
    out.push(center().children([
        offer(ExportKind::Project),
        note(
            k,
            if current.is_some() {
                "Includes all saved branches, rules and game data."
            } else {
                "Save the draft to export its project."
            },
        ),
    ]));
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(12.0)
        .children(out)
}

fn local_panel(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let query = app.project_search.text.trim().to_lowercase();
    let visible: Option<Vec<_>> = app.revisions.as_ref().map(|r| {
        r.iter()
            .filter(|r| r.draft.name.to_lowercase().contains(&query) || r.id.contains(&query))
            .collect()
    });
    let action = |key: &str, label: &str, disabled: bool, press: Handler| {
        button(k, key, label).disabled(disabled).on(press)
    };
    let search = clearable(&app.project_search, |s| &mut s.project_search, |_| {})
        .placeholder("Find a local cup by name or revision ID");
    let mut out = vec![
        center().children([
            action(
                "new",
                "New format",
                app.exchanging,
                Box::new(|s, _| s.new_format()),
            ),
            action(
                "willpower",
                "Willpower Cup",
                app.exchanging,
                Box::new(open(&Draft::default(), None)),
            ),
            action(
                "import",
                "Import rules…",
                app.exchanging,
                Box::new(import_rules),
            ),
            action(
                "export",
                "Export PvPoke JSON",
                app.exchanging || app.screen != Screen::Workspace,
                Box::new(export(ExportKind::Pvpoke)),
            ),
        ]),
        note(k, LOW_FILTER),
        line(k),
        keyed(search.build(k), "project-search"),
    ];
    if !app.exchanging {
        out.push(if !app.library_error.is_empty() {
            note(k, app.library_error.clone()).color(k.c.danger.fg)
        } else {
            match visible {
                None => note(k, "Reading local revisions…"),
                Some(list) if list.is_empty() => note(
                    k,
                    if query.is_empty() {
                        "Save a revision to keep a copy on this device."
                    } else {
                        "No matching revisions."
                    },
                ),
                Some(list) => col()
                    .key("revisions")
                    .scroll(ScrollSpec::default())
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(4.0)
                    .w_full()
                    .children(list.into_iter().enumerate().map(|(index, r)| {
                        let parent = r.parent.as_ref().map_or_else(
                            || "First revision".to_owned(),
                            |p| format!("Parent #{p}"),
                        );
                        keyed(
                            SidebarRow::new(format!("{}  ·  #{}", r.draft.name, r.id))
                                .selected(false)
                                .depth(0)
                                .subtitle(format!("{} UTC  ·  {parent}", r.created))
                                .height(45.0)
                                .detail(scenario(&r.draft))
                                .on_select(open(&r.draft, Some(&r.id)))
                                .build(k),
                            format!("revision-{index}"),
                        )
                    })),
            }
        });
    }
    col().w_full().grow(1.0).min_h(0.0).gap(10.0).children(out)
}

fn community_panel(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    if !app.community_error.is_empty() {
        return note(k, app.community_error.clone()).color(k.c.danger.fg);
    }
    let Some(cups) = &app.community else {
        return note(k, "Reading bundled cups…");
    };
    let mut out = vec![note(k, "Choose a cup to open an unsaved local copy.")];
    for (i, c) in cups.iter().enumerate() {
        out.push(
            col().key(format!("cup-{i}")).w_full().gap(4.0).children([
                keyed(
                    SidebarRow::new(c.draft.name.clone())
                        .selected(false)
                        .depth(0)
                        .subtitle(format!("{}  ·  {}", c.author, c.id))
                        .height(45.0)
                        .detail(scenario(&c.draft))
                        .on_select(open(&c.draft, None))
                        .build(k),
                    format!("community-{i}"),
                ),
                note(k, c.source.clone()).selectable(true),
                note(k, format!("Snapshot  {}", c.snapshot)).selectable(true),
            ]),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .children(out)
}

pub fn delete_format(v: &V) -> Option<El> {
    let app = v.app;
    let d = app.deletion.as_ref()?;
    Some(sheet(v, "delete-sheet", |v| {
        let k = v.k;
        let revisions = if d.ids.len() == 1 {
            "its only revision".to_owned()
        } else {
            format!("all {} revisions and branches", d.ids.len())
        };
        let unsaved = app
            .saved
            .as_ref()
            .is_some_and(|s| d.ids.contains(&s.id) && s.draft != inputs(&app.editor));
        let mut body = Vec::new();
        if !d.error.is_empty() {
            body.push(
                note(k, d.error.clone())
                    .role("alert")
                    .color(k.c.danger.fg)
                    .max_lines(3)
                    .selectable(true),
            );
        }
        if unsaved {
            body.push(
                note(k, "Your unsaved rule changes are also lost. An export contains only saved revisions.")
                    .color(k.c.warning.fg)
                    .max_lines(2),
            );
        }
        body.push(note(k, "To keep a copy, export the project first.").max_lines(2));
        body.push(
            center().children([
                spacer(),
                button(k, "cancel-delete", "Cancel")
                    .ghost()
                    .size(ControlSize::Large)
                    .disabled(d.busy)
                    .on(|s, _| s.cancel_delete()),
                button(
                    k,
                    "confirm-delete",
                    if d.busy {
                        "Deleting…"
                    } else {
                        "Delete format"
                    },
                )
                .variant(ButtonVariant::Danger)
                .size(ControlSize::Large)
                .disabled(d.busy)
                .on(|s, _| s.confirm_delete()),
            ]),
        );
        let name = if d.name.is_empty() {
            "Untitled cup"
        } else {
            d.name.as_str()
        };
        Dialog::new("delete-sheet", format!("Delete {name}?"))
            .open(true)
            .width(420.0)
            .click_outside(true)
            .child(col().w_full().padding(16.0).gap(12.0).children(body))
            .fit()
            .description(format!(
                "Studio removes {revisions} from this device. You cannot undo this."
            ))
            .on_close(|s: &mut Studio| s.cancel_delete())
    }))
}

/// The panel's entrance: it fades in from 30% opacity on a short spring, and leaves at once.
const LOW_FILTER: &str =
    "PvPRank gives no rank to low performers, so Studio turns on this filter in PvPoke settings.";

fn entrance(el: El) -> El {
    let base = Transition::opacity();
    el.transition(Transition {
        insertion: Effect::opacity(0.3),
        removal: Effect::IDENTITY,
        ..base
    })
    .transition_motion(Anim::from(Spring::new(0.16, 0.0)), Anim::INSTANT)
}

pub fn library(v: &V) -> Option<El> {
    let app = v.app;
    let tab = app.library?;
    if tab == Library::Import {
        return Some(sheet(v, "import-sheet", |v| {
            let k = v.k;
            let mut body = vec![
                labelled_area(
                    k,
                    "import-text",
                    area(&app.import_text, |s| &mut s.import_text, 6, 6, Some(|_| {})),
                    "Paste the rules, or choose a file",
                ),
                note(
                    k,
                    "Studio reads the settings of PvPoke Custom Rankings, a PvPRank format and a Studio project.",
                ),
                note(k, LOW_FILTER),
                center().children([
                    button(k, "import-pasted", "Import")
                        .variant(ButtonVariant::Submit)
                        .disabled(app.exchanging || app.import_text.text.trim().is_empty())
                        .on(|s, _| s.import_pasted()),
                    button(k, "import-file", "Choose a file…")
                        .disabled(app.exchanging)
                        .on(|s, tx| s.import(tx)),
                ]),
            ];
            if !app.exchange.is_empty() {
                body.push(note(k, app.exchange.clone()).role("status").max_lines(4));
            }
            Dialog::new("import-sheet", "Import rules")
                .open(true)
                .width(520.0)
                .click_outside(true)
                .child(col().w_full().padding(16.0).gap(12.0).children(body))
                .fit()
                .on_close(|s: &mut Studio| s.close_sheet())
        }));
    }
    Some(sheet(v, "library", |v| {
        let k = v.k;
        let labels: Vec<&str> = Library::TABS.iter().map(|t| t.label()).collect();
        let mut tabs = SegmentedControl::new(&labels, Library::TABS.iter().position(|t| *t == tab))
            .as_tabs()
            .label("Formats and history")
            .fit()
            .on_pick(|s: &mut Studio, i, _| s.library_tab(Library::TABS[i]));
        for (i, t) in Library::TABS.iter().enumerate() {
            if app.exchanging || (*t == Library::Export && app.screen != Screen::Workspace) {
                tabs = tabs.segment_state(i, rune_kit::State::Disabled);
            }
        }
        let mut panel = vec![match tab {
            Library::Local => local_panel(v),
            Library::Community => community_panel(v),
            Library::PvPRank => pvprank::panel(v),
            _ => exports_panel(v),
        }];
        if !app.exchange.is_empty() {
            panel.push(
                note(k, app.exchange.clone())
                    .role("status")
                    .selectable(true)
                    .max_lines(4)
                    .help(app.exchange.clone()),
            );
        }
        // Keep the tab targets stationary while lists load and previews change height.
        let panel = entrance(
            col()
                .key(format!("library-panel-{}", tab.label()))
                .w_full()
                .h(352.0)
                .gap(12.0)
                .children(panel),
        );
        Dialog::new("library", "Formats and history")
            .open(true)
            .width(650.0)
            .click_outside(true)
            .child(col().w_full().padding(16.0).gap(12.0).children([keyed(tabs.build(k), "library-tabs"), panel]))
            .fit()
            .description(if tab == Library::PvPRank {
                "Import rules into a local copy. Studio calculates new rankings with its own game data."
            } else {
                "Open a revision and save your changes as a new branch. Run rankings to compare."
            })
            .on_close(|s: &mut Studio| s.close_sheet())
    }))
}
