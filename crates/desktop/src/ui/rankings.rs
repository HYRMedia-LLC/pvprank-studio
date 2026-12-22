//! The Rankings and Compare tabs.

use rune::{Color, El, GrowthSpec, ScrollSpec, col, row, spacer};
use rune_kit::{ButtonVariant, ControlSize, Kit, TextInput};
use std::collections::{HashMap, HashSet};
use studio_analysis::Entry;

use super::*;
use crate::studio::{Run, Studio};

const ROW_HEIGHT: f32 = 54.0;
pub const PAGE_SIZE: usize = 48;

/// The page buttons under a list longer than one page.
pub fn pages(k: &Kit, total: usize, page: usize, matches: bool) -> Option<El> {
    if total <= PAGE_SIZE {
        return None;
    }
    let turn = move |page: usize| {
        move |s: &mut Studio, _: &mut Tx| {
            if matches {
                s.match_page_picked(page)
            } else {
                s.page = page
            }
        }
    };
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    let nav = |key: &str, label: &str, disabled: bool, press: Handler| {
        button(k, key, label)
            .size(ControlSize::Large)
            .variant(ButtonVariant::Outline)
            .disabled(disabled)
            .on(press)
    };
    Some(center().children([
        note(
            k,
            format!("{}–{} of {}", count(start + 1), count(end), count(total)),
        ),
        spacer(),
        nav(
            if matches { "matches-prev" } else { "prev" },
            "Previous",
            page == 0,
            Box::new(turn(page.saturating_sub(1))),
        ),
        nav(
            if matches { "matches-next" } else { "next" },
            "Next",
            end == total,
            Box::new(turn(page + 1)),
        ),
    ]))
}

/// A virtual list: a scroll viewport around rows Rune lays out only in view.
pub fn virtual_list(key: String, row_h: f32, rows: Vec<El>) -> El {
    col()
        .w_full()
        .grow(1.0)
        .scroll(ScrollSpec::default())
        .key(key.clone())
        .child(
            col()
                .key(format!("{key}/rows"))
                .w_full()
                .growth(GrowthSpec::default())
                .virtualize(row_h)
                .children(rows),
        )
}

struct Ranked<'a> {
    row: &'a Entry,
    index: i64,
    old: i64,
}

fn header(k: &Kit, s: &str, w: f32) -> El {
    note(k, s)
        .font(sized(k.ty.small, 12.0, Some(MEDIUM)))
        .align(rune::Align::End)
        .w(w)
}

fn value(k: &Kit, n: String, w: f32, color: Color) -> El {
    rune::text(n)
        .font(sized(k.ty.mono, 13.0, None))
        .color(color)
        .wrap()
        .align(rune::Align::End)
        .w(w)
}

pub fn rankings(v: &V, run: &Run) -> El {
    table(v, run, false)
}

fn table(v: &V, run: &Run, compare: bool) -> El {
    let (app, k) = (v.app, v.k);
    let reference = app.baseline();
    let base: &[Entry] = reference.map_or(&[], |r| &r.report.rows);
    let before: HashMap<&str, i64> = base
        .iter()
        .enumerate()
        .map(|(i, r)| (r.id.as_str(), i as i64))
        .collect();
    let now = &run.report.rows;
    let current: HashSet<&str> = now.iter().map(|r| r.id.as_str()).collect();
    let mut results: Vec<Ranked> = now
        .iter()
        .enumerate()
        .map(|(i, row)| Ranked {
            row,
            index: i as i64,
            old: before.get(row.id.as_str()).copied().unwrap_or(-1),
        })
        .collect();
    if compare {
        for (old, row) in base.iter().enumerate() {
            if !current.contains(row.id.as_str()) {
                results.push(Ranked {
                    row,
                    index: -1,
                    old: old as i64,
                });
            }
        }
        let gain = |r: &Ranked| {
            if r.old < 0 || r.index < 0 {
                i64::MAX
            } else {
                (r.old - r.index).abs()
            }
        };
        results.sort_by_key(|r| std::cmp::Reverse(gain(r)));
    }
    let matches = filter(&app.search.text);
    let filtered: Vec<&Ranked> = results.iter().filter(|r| matches(r.row)).collect();
    let page = app
        .page
        .min(filtered.len().div_ceil(PAGE_SIZE).saturating_sub(1));
    let rows = filtered.iter().skip(PAGE_SIZE * page).take(PAGE_SIZE);
    let layout = || center().px(12.0).gap(14.0);
    let show_change = reference.is_some();
    let width = app.width
        - if app.sidebar_visible() {
            app.sidebar.width
        } else {
            0.0
        }
        - if app.inspector.open {
            app.inspector.width
        } else {
            0.0
        };
    let separate_types = width >= 860.0;
    let opponents = now.len().saturating_sub(1) as f64;

    let mut top = vec![col().grow(1.0).min_w(0.0).child(search_field(v))];
    if !app.inspector.open && !compare {
        top.push(note(k, "Select a Pokémon to see moves and matchups."));
    }
    let mut head = Vec::new();
    if !compare {
        head.push(header(k, "Rank", 36.0));
    }
    head.push(
        note(
            k,
            if app.search.text.is_empty() {
                "Pokémon".to_owned()
            } else {
                format!("Pokémon  ·  {}", count(filtered.len()))
            },
        )
        .font(sized(k.ty.small, 12.0, Some(MEDIUM)))
        .grow(1.0),
    );
    if separate_types {
        head.push(
            note(k, "Type")
                .font(sized(k.ty.small, 12.0, Some(MEDIUM)))
                .w_frac(0.32),
        );
    }
    head.push(if compare {
        header(k, "Before", 60.0)
    } else {
        header(k, "Wins", 56.0)
    });
    head.push(if compare {
        header(k, "Now", 52.0)
    } else {
        header(k, "Win rate", 76.0)
    });
    if !compare {
        head.push(header(k, "Rating", 64.0));
    }
    if show_change {
        head.push(header(k, "Change", 54.0));
    }
    let mut out = vec![
        center().gap(18.0).children(top),
        layout().children(head),
        line(k),
    ];
    if filtered.is_empty() {
        out.push(note(
            k,
            "No forms match this search. Clear the search field to show all forms.",
        ));
    } else {
        let rows = rows
            .map(|r| {
                let (e, index, old) = (r.row, r.index, r.old);
                let selected = app.details && app.inspector.open && e.id == app.selected;
                let change = rank_change(old, index);
                let enabled = index >= 0;
                let rank = if enabled {
                    format!("Rank {}", index + 1)
                } else {
                    "Left the cup".into()
                };
                let stats = if compare {
                    format!(
                        "Previously {}",
                        if old < 0 {
                            "unranked".into()
                        } else {
                            (old + 1).to_string()
                        }
                    )
                } else {
                    format!(
                        "{} wins, {} win rate, rating {}",
                        e.wins,
                        ratio(e.wins as f64, opponents),
                        e.rating
                    )
                };
                let mut label = vec![rank, e.name.clone()];
                label.extend(e.types.iter().cloned());
                label.push(stats);
                let types = || {
                    let r = row()
                        .items_center()
                        .gap(12.0)
                        .children(e.types.iter().map(|t| type_name(k, t)));
                    if separate_types { r.w_frac(0.32) } else { r }
                };
                let mut cells = Vec::new();
                if !compare {
                    cells.push(value(
                        k,
                        (index + 1).to_string(),
                        36.0,
                        if selected {
                            k.c.text_accent
                        } else {
                            k.c.text_muted
                        },
                    ));
                }
                let mut name = vec![
                    ts(k, e.name.clone(), 14.0, Some(MEDIUM))
                        .color(if enabled {
                            k.c.text_base
                        } else {
                            k.c.text_muted
                        })
                        .truncate(),
                ];
                if !separate_types {
                    name.push(types());
                }
                cells.push(col().grow(1.0).shrink().min_w(0.0).gap(4.0).children(name));
                if separate_types {
                    cells.push(types());
                }
                if compare {
                    cells.push(value(
                        k,
                        if old < 0 {
                            "·".into()
                        } else {
                            (old + 1).to_string()
                        },
                        60.0,
                        k.c.text_muted,
                    ));
                    cells.push(value(
                        k,
                        if index < 0 {
                            "·".into()
                        } else {
                            (index + 1).to_string()
                        },
                        52.0,
                        k.c.text_base,
                    ));
                } else {
                    cells.push(value(k, e.wins.to_string(), 56.0, k.c.text_base));
                    cells.push(value(
                        k,
                        ratio(e.wins as f64, opponents),
                        76.0,
                        k.c.text_base,
                    ));
                    cells.push(value(k, e.rating.to_string(), 64.0, k.c.text_base));
                }
                if show_change {
                    let color = if change == "·" {
                        k.c.text_muted
                    } else if change == "Left" || change.starts_with('↓') {
                        k.c.danger.fg
                    } else {
                        k.c.success.fg
                    };
                    cells.push(value(k, change, 54.0, color));
                }
                table_row(
                    k,
                    selected,
                    enabled,
                    {
                        let id = e.id.clone();
                        move |s: &mut Studio, _: &mut Tx| s.inspect(id.clone())
                    },
                    None,
                    cells,
                )
                .key(format!("row-{}", e.id))
                .items_center()
                .w_full()
                .gap(14.0)
                .px(12.0)
                .h(ROW_HEIGHT)
                .radius(7.0)
                .cursor(if enabled {
                    rune::Cursor::Pointer
                } else {
                    rune::Cursor::Default
                })
                .label(label.join(", "))
            })
            .collect();
        out.push(virtual_list(format!("rankings-{page}-{compare}"), ROW_HEIGHT, rows).min_h(0.0));
    }
    if let Some(p) = pages(k, filtered.len(), page, false) {
        out.push(p);
    }
    col().grow(1.0).min_h(0.0).gap(10.0).w_full().children(out)
}

fn search_field(v: &V) -> El {
    let input: TextInput = clearable(&v.app.search, |s| &mut s.search, |s| s.page = 0)
        .large()
        .placeholder("Search forms, types, or moves");
    keyed(input.build(v.k), "search").label("Search rankings")
}

pub fn compare(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let base = app.baseline();
    let summary = |name: &str, item: &Run| {
        let (draft, report) = (&item.draft, &item.report);
        let pressure = report.threats.first().map_or(0.0, |t| t.pressure);
        col().gap(4.0).w_frac(0.49).shrink().children([
            label(k, format!("{name}  ·  {}", draft.name)).truncate(),
            note(k, scenario(draft)),
            note(
                k,
                format!(
                    "{} forms  ·  {} hard in the strongest {}",
                    count(report.rows.len()),
                    ratio(report.hard_pairs as f64, report.pairs as f64),
                    report.measured
                ),
            ),
            note(
                k,
                format!(
                    "{} peak pressure  ·  {} fixed sets",
                    ratio(pressure, 1.0),
                    draft.moves.len()
                ),
            ),
        ])
    };
    let mut out = vec![
        center().children([
            heading(k, "Rank changes"),
            spacer(),
            button(
                k,
                "pin",
                if app.pinned.is_some() {
                    "Use recent runs"
                } else {
                    "Pin current run"
                },
            )
            .on(|s, _| {
                if s.pinned.is_some() {
                    s.unpin()
                } else {
                    s.pin()
                }
            }),
        ]),
    ];
    match base {
        Some(base) => {
            out.push(
                row().gap(8.0).w_full().padding(12.0).radius(8.0).fill(k.c.layer_01).children([
                    summary(if app.pinned.is_some() { "Pinned" } else { "Previous" }, base),
                    summary("Current", run),
                ]),
            );
            out.push(table(v, run, true));
        }
        None => out.push(note(
            k,
            "Change a rule and run again. Studio compares the next run with this one. Pin a run to keep it as the baseline.",
        )),
    }
    col().grow(1.0).min_h(0.0).w_full().gap(12.0).children(out)
}
