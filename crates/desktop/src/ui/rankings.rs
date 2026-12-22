//! The Rankings and Compare tabs.

use rune::{Color, El, ScrollSpec, col, row, spacer};
use rune_kit::{ButtonVariant, ControlSize, Kit, TextInput};
use std::collections::{HashMap, HashSet};
use studio_analysis::{Entry, Role, Scored};
use studio_formats::league;

use super::*;
use crate::studio::{Run, Studio};

/// Rows with a column for the types, and rows with the types below the name.
const ROW_HEIGHT: f32 = 36.0;
const TALL_ROW: f32 = 46.0;
/// The narrowest results pane that has space for the role tabs and a column for the types.
const WIDE: f32 = 700.0;
const TYPE_WIDTH: f32 = 168.0;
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

/// A page of `list_row`s in a scroll viewport. The list is one Tab stop. The arrow keys, Home and
/// End move through its rows, so each row must be laid out: a virtual list ends at the last row
/// near the view.
pub fn row_list(key: String, label: &str, rows: Vec<El>) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .key(key.clone())
        .child(
            col()
                .key(format!("{key}/rows"))
                .w_full()
                .role("listbox")
                .label(label)
                .focus_group()
                .children(rows),
        )
}

/// A form in the list. A rank of -1 means that the form has no official rank.
struct Ranked<'a> {
    row: &'a Entry,
    index: i64,
    old: i64,
    score: Option<f64>,
    /// Whether the form could enter the baseline cup, and can enter the current cup.
    was_eligible: bool,
    eligible: bool,
}

/// The rows of `run` in the order of one official list.
fn listed(run: &Run, role: Role) -> Vec<(&Entry, &Scored)> {
    let rows: HashMap<&str, &Entry> = run
        .report
        .rows
        .iter()
        .map(|row| (row.id.as_str(), row))
        .collect();
    let list = run.report.rankings.list(role).iter();
    let list = list.filter(|scored| scored.score.is_some());
    list.filter_map(|scored| Some((*rows.get(scored.id.as_str())?, scored)))
        .collect()
}

/// Where the ranking comes from.
fn source(run: &Run) -> String {
    let moves = if run.draft.moves.is_empty() {
        ""
    } else {
        "  ·  With your fixed moves"
    };
    let source = match run.report.rankings.cup {
        Some("all" | "mega") => {
            let name = league(&run.draft).map_or("league", |league| &league.name);
            format!("Official {name} ranking")
        }
        Some("little") => {
            "Official Little Cup ranking. The list on PvPRank uses older data.".into()
        }
        Some(_) => "Official cup ranking".into(),
        None => "PvPRank ranking for a custom format".into(),
    };
    format!("{source}{moves}")
}

/// What a role list measures. Each battle of the first four has one shield per side.
pub fn meaning(role: Role) -> &'static str {
    match role {
        Role::Overall => "The main list, from the four best role scores and Consistency.",
        Role::Leads => "The first Pokémon of a battle. Each side has one shield and no energy.",
        Role::Closers => "The last Pokémon of a battle. No side has a shield.",
        Role::Switches => {
            "A Pokémon that enters after a switch. Each side has one shield. The Pokémon has a small energy lead."
        }
        Role::Chargers => {
            "A Pokémon that comes back with energy. Each side has one shield. The Pokémon has a large energy lead."
        }
        Role::Attackers => "A Pokémon without a shield against an opponent with one shield.",
        Role::Consistency => {
            "How well the moves work, whether or not the opponent uses shields. It does not measure strength."
        }
    }
}

/// The baseline in words: "the pinned run of Willpower Cup".
fn baseline_name(app: &Studio, base: &Run) -> String {
    let kind = if app.pinned.is_some() {
        "pinned"
    } else {
        "previous"
    };
    format!("the {kind} run of {}", base.draft.name)
}

/// The warning for two runs that PvPRank ranks with different data.
fn method_warning(baseline: &str, base: &Run, run: &Run) -> Option<String> {
    let official = |run: &Run| run.report.rankings.cup.is_some();
    let method = |run: &Run| {
        if official(run) {
            "the official list"
        } else {
            "the method for custom formats"
        }
    };
    (official(base) != official(run)).then(|| {
        format!(
            "This run uses {}, but {baseline} uses {}. PvPRank uses different data for each, so many ranks change.",
            method(run),
            method(base)
        )
    })
}

/// The warning for two runs with different matchup shields.
pub fn shield_warning(base: &Run, run: &Run) -> Option<String> {
    let (old, new) = (base.draft.shields, run.draft.shields);
    (old != new).then(|| {
        format!(
            "The matchup shields changed from {old} to {new} per side. This changes matchups, but not ranks."
        )
    })
}

pub fn warning(k: &Kit, text: String) -> El {
    note(k, text).color(k.c.warning.fg).max_lines(3)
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
    let role = if compare { Role::Overall } else { app.role };
    let base = reference.map_or_else(Vec::new, |r| listed(r, role));
    let before: HashMap<&str, i64> = base
        .iter()
        .enumerate()
        .map(|(i, (row, _))| (row.id.as_str(), i as i64))
        .collect();
    let old = |id: &str| before.get(id).copied().unwrap_or(-1);
    let ids =
        |run: &Run| -> HashSet<String> { run.report.rows.iter().map(|r| r.id.clone()).collect() };
    let was: HashSet<String> = reference.map(ids).unwrap_or_default();
    let now = listed(run, role);
    let ranked = |row, index, score, eligible| -> Ranked {
        let row: &Entry = row;
        Ranked {
            row,
            index,
            old: old(&row.id),
            score,
            was_eligible: was.contains(&row.id),
            eligible,
        }
    };
    let mut results: Vec<Ranked> = now
        .iter()
        .enumerate()
        .map(|(i, (row, scored))| ranked(row, i as i64, scored.score, true))
        .collect();
    let placed: HashSet<&str> = now.iter().map(|(row, _)| row.id.as_str()).collect();
    if compare {
        let current = ids(run);
        let gone = base
            .iter()
            .filter(|(row, _)| !placed.contains(row.id.as_str()));
        results.extend(gone.map(|(row, _)| ranked(row, -1, None, current.contains(&row.id))));
        let gain = |r: &Ranked| {
            if r.old < 0 || r.index < 0 {
                i64::MAX
            } else {
                (r.old - r.index).abs()
            }
        };
        results.sort_by_key(|r| std::cmp::Reverse(gain(r)));
    } else {
        let rows = run.report.rows.iter();
        let rest = rows.filter(|row| !placed.contains(row.id.as_str()));
        results.extend(rest.map(|row| ranked(row, -1, None, true)));
    }
    let find = search(&app.search.text);
    let filtered: Vec<(&Ranked, Match)> = results
        .iter()
        .filter(|r| {
            let shown = app.list_type.as_ref();
            shown.is_none_or(|t| r.row.types.contains(t))
        })
        .filter_map(|r| Some((r, find(r.row)?)))
        .collect();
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
    let wide = width >= WIDE;

    let mut out = Vec::new();
    if !compare {
        out.push(roles(v, role, wide));
        let mut line = vec![note(k, source(run)).key("ranking-source"), spacer()];
        let unranked = run.report.rows.len() - placed.len();
        if unranked > 0 {
            line.push(
                note(k, format!("{} eligible forms have no rank", count(unranked))).help(
                    "PvPRank does not rank a form with a low score in the open league. Studio still tests its matchups.",
                ),
            );
        }
        out.push(center().children(line));
        if placed.is_empty() {
            let others = Role::ALL
                .into_iter()
                .filter(|r| !listed(run, *r).is_empty());
            let others: Vec<_> = others.map(Role::label).collect();
            let look = if others.is_empty() {
                String::new()
            } else {
                format!("These lists have scores: {}. ", others.join(", "))
            };
            let text = format!(
                "The PvPRank method gives no {} scores to a cup with so few strong Pokémon. {look}Matchups shows each battle.",
                role.label()
            );
            out.push(warning(k, text).key("no-ranking"));
        }
        if let Some(text) =
            reference.and_then(|base| method_warning(&baseline_name(app, base), base, run))
        {
            out.push(warning(k, text).key("method-warning"));
        }
    }
    let mut head = Vec::new();
    if !compare {
        head.push(header(k, "Rank", 36.0));
    }
    let filters = !app.search.text.is_empty() || app.list_type.is_some();
    head.push(
        note(
            k,
            if filters {
                format!("Pokémon  ·  {}", count(filtered.len()))
            } else {
                "Pokémon".to_owned()
            },
        )
        .font(sized(k.ty.small, 12.0, Some(MEDIUM)))
        .grow(1.0),
    );
    if wide {
        head.push(
            note(k, "Type")
                .font(sized(k.ty.small, 12.0, Some(MEDIUM)))
                .w(TYPE_WIDTH),
        );
    }
    if compare {
        head.push(header(k, "Before", 60.0));
        head.push(header(k, "Now", 52.0));
    } else {
        head.push(header(k, "Score", 64.0));
    }
    if let Some(base) = reference {
        head.push(
            header(k, "Change", 72.0).help(format!("Compared with {}.", baseline_name(app, base))),
        );
    }
    out.extend([
        center().children([search_field(v), type_filter(v, &results)]),
        layout().children(head),
        line(k),
    ]);
    if filtered.is_empty() {
        out.push(note(
            k,
            "No forms match. Clear the search field and select All types to show all forms.",
        ));
    } else {
        let row_height = if wide { ROW_HEIGHT } else { TALL_ROW };
        let rows = rows
            .map(|(r, found)| {
                let (e, index, old) = (r.row, r.index, r.old);
                let selected = app.details && app.inspector.open && e.id == app.selected;
                let change = if placed.is_empty() || old < 0 && index < 0 {
                    String::new()
                } else {
                    rank_change(old, index, r.was_eligible, r.eligible)
                };
                let rank = if index >= 0 {
                    format!("Rank {}", index + 1)
                } else if r.eligible {
                    "No official rank".into()
                } else {
                    "Left the cup".into()
                };
                let score = r.score.map_or("–".into(), |score| fixed(score, 1));
                let mut label = vec![rank, e.name.clone()];
                label.extend(e.types.iter().map(|t| title(t)));
                if compare {
                    label.push(if old < 0 {
                        "Previously unranked".into()
                    } else {
                        format!("Previously {}", old + 1)
                    });
                } else {
                    label.push(format!("Score {score}"));
                }
                let types = || {
                    let r = row()
                        .items_center()
                        .gap(12.0)
                        .children(e.types.iter().map(|t| type_name(k, t)));
                    if wide { r.w(TYPE_WIDTH) } else { r }
                };
                let mut cells = Vec::new();
                if !compare {
                    cells.push(value(
                        k,
                        if index < 0 {
                            "–".into()
                        } else {
                            (index + 1).to_string()
                        },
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
                        .color(if index >= 0 {
                            k.c.text_base
                        } else {
                            k.c.text_muted
                        })
                        .truncate()
                        .shrink(),
                ];
                if let Match::Attack(attack) = found {
                    label.push(format!("Uses {attack}"));
                    name.push(note(k, format!("uses {attack}")).truncate());
                }
                let mut name = vec![row().items_center().gap(8.0).children(name)];
                if !wide {
                    name.push(types());
                }
                cells.push(col().grow(1.0).shrink().min_w(0.0).gap(1.0).children(name));
                if wide {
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
                    cells.push(value(k, score, 64.0, k.c.text_base));
                }
                if show_change {
                    let color = if change == "·" {
                        k.c.text_muted
                    } else if index < 0 || change.starts_with('↓') {
                        k.c.danger.fg
                    } else {
                        k.c.success.fg
                    };
                    if !change.is_empty() && change != "·" {
                        label.push(format!("Change {change}"));
                    }
                    cells.push(value(k, change, 72.0, color));
                }
                let (id, left) = (e.id.clone(), !r.eligible);
                let open = move |s: &mut Studio, _: &mut Tx| {
                    if left {
                        s.inspect_before(id.clone())
                    } else {
                        s.inspect(id.clone())
                    }
                };
                list_row(k, selected, open, cells)
                    .key(format!("row-{}", e.id))
                    .gap(14.0)
                    .px(12.0)
                    .h(row_height)
                    .label(label.join(", "))
            })
            .collect();
        out.push(row_list(
            format!("rankings-{page}-{}-{compare}", role.label()),
            if compare { "Rank changes" } else { "Rankings" },
            rows,
        ));
    }
    if let Some(p) = pages(k, filtered.len(), page, false) {
        out.push(p);
    }
    col().grow(1.0).min_h(0.0).gap(10.0).w_full().children(out)
}

/// The choice of the official list: tabs, or a menu where seven tabs would cut their labels.
fn roles(v: &V, role: Role, wide: bool) -> El {
    let labels = Role::ALL.map(Role::label);
    let pick = |s: &mut Studio, i: usize| {
        s.role = Role::ALL[i];
        s.page = 0;
    };
    if !wide {
        let menu = select(
            v,
            "role",
            &labels,
            Some(role.label()),
            move |s, label, _| {
                if let Some(i) = labels.iter().position(|l| *l == label) {
                    pick(s, i)
                }
            },
        )
        .label("Official ranking");
        return center().children([
            keyed(build_select(v, menu), "role"),
            note(v.k, meaning(role)).max_lines(2).grow(1.0).shrink(),
        ]);
    }
    let selected = Role::ALL.iter().position(|r| *r == role);
    let mut tabs = segmented(&labels, selected, "Official ranking", move |s, i, _| {
        pick(s, i)
    })
    .fit();
    for (i, role) in Role::ALL.into_iter().enumerate() {
        tabs = tabs.help(i, meaning(role));
    }
    keyed(tabs.build(v.k), "role")
}

/// Shows the forms of one type. Each choice gives the number of its forms in the list.
fn type_filter(v: &V, results: &[Ranked]) -> El {
    const ALL: &str = "All types";
    let named: Vec<(String, &str)> = types()
        .iter()
        .filter_map(|(t, _)| {
            let forms = results.iter().filter(|r| r.row.types.contains(t)).count();
            let shown = forms > 0 || v.app.list_type.as_ref() == Some(t);
            shown.then(|| (format!("{}  ·  {}", title(t), count(forms)), t.as_str()))
        })
        .collect();
    let mut labels = vec![ALL];
    labels.extend(named.iter().map(|(label, _)| label.as_str()));
    let current = named
        .iter()
        .find(|(_, t)| v.app.list_type.as_deref() == Some(t))
        .map_or(ALL, |(label, _)| label);
    let types: Vec<(String, String)> = named
        .iter()
        .map(|(label, t)| (label.clone(), (*t).to_owned()))
        .collect();
    let menu = select(
        v,
        "type-filter",
        &labels,
        Some(current),
        move |s, label, _| {
            let chosen = types.iter().find(|(l, _)| l == label);
            s.list_type = chosen.map(|(_, t)| t.clone());
            s.page = 0;
        },
    )
    .label("Show one type");
    keyed(build_select(v, menu), "type-filter")
}

fn search_field(v: &V) -> El {
    let input: TextInput = clearable(&v.app.search, |s| &mut s.search, |s| s.page = 0)
        .large()
        .placeholder("Search names, types, or attacks");
    keyed(input.build(v.k), "search")
        .label("Search rankings")
        .grow(1.0)
        .shrink()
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
                    "{} ranked of {} forms  ·  {} hard in the strongest {}",
                    count(report.rankings.overall.len()),
                    count(report.rows.len()),
                    ratio(report.hard_pairs as f64, report.pairs as f64),
                    report.measured
                ),
            )
            .help("A matchup is hard if the winner has a rating of 700 or more."),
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
            let changes = studio_formats::changes(&base.draft, &run.draft);
            let lines = if changes.is_empty() {
                vec!["Both runs have the same cup rules.".to_owned()]
            } else {
                changes
            };
            out.push(
                col()
                    .key("rule-changes")
                    .w_full()
                    .gap(4.0)
                    .max_h(104.0)
                    .scroll(ScrollSpec::default())
                    .child(label(k, "Rule changes"))
                    .children(lines.into_iter().map(|line| ts(k, line, 13.0, None))),
            );
            let warnings = [method_warning("the baseline", base, run), shield_warning(base, run)];
            out.extend(warnings.into_iter().flatten().map(|text| warning(k, text)));
            out.push(table(v, run, true));
        }
        None => out.push(note(
            k,
            "Change a rule and run again. Studio compares the next run with this one. Pin a run to keep it as the baseline.",
        )),
    }
    col().grow(1.0).min_h(0.0).w_full().gap(12.0).children(out)
}
