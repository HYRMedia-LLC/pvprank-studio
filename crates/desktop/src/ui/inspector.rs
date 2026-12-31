//! The Pokémon details pane, its matchups, and the moves sheet.

use rune::{El, ScrollSpec, col, el, spacer};
use rune_kit::{ButtonVariant, ControlSize, Dialog, Kit, SelectAppearance};
use std::collections::HashMap;
use studio_analysis::{Entry, Rankings, Role, matchups::Outcome};
use studio_formats::MoveOverride;

use super::rankings::{PAGE_SIZE, meaning, pages, row_list, warning};
use super::workspace::sheet;
use super::*;
use crate::studio::{MatchFilter, MatchSort, Run, Studio, Tab};

const MATCH_HEIGHT: f32 = 32.0;

fn outcome(a: i32, b: i32) -> &'static str {
    match Outcome::of(a, b) {
        Outcome::HardWin | Outcome::Win => "Win",
        Outcome::HardLoss | Outcome::Loss => "Loss",
        Outcome::Tie => "Tie",
    }
}

/// How a form gets a move that a normal TM does not teach: a label, and its explanation.
fn special(entry: &Entry, id: &String) -> Option<(&'static str, &'static str)> {
    if entry.elite_moves.contains(id) {
        Some((
            "Elite TM",
            "This move needs an Elite TM or a special event.",
        ))
    } else if entry.legacy_moves.contains(id) {
        Some((
            "Legacy",
            "PvPoke lists this move as legacy. No TM teaches it.",
        ))
    } else {
        None
    }
}

/// The label of a move that a normal TM does not teach.
pub(super) fn special_label(k: &Kit, entry: &Entry, id: &String) -> Option<El> {
    let (label, help) = special(entry, id)?;
    let label = note(k, label).px(6.0).radius(4.0).fill(k.c.pressed);
    Some(label.help(help))
}

fn move_row(k: &Kit, key: String, i: usize, entry: &Entry, weight: f32) -> El {
    let id = &entry.moves[i];
    let mut cells = vec![
        note(
            k,
            if i == 0 {
                "Fast".to_owned()
            } else {
                format!("Charged {i}")
            },
        )
        .w(76.0),
        ts(k, title(id), 13.0, Some(weight)).truncate().shrink(),
    ];
    cells.extend(special_label(k, entry, id));
    center().key(key).children(cells)
}

/// The seven official scores of a form. The accent marks the list that gives the rank.
fn scores(k: &Kit, run: &Run, entry: &Entry, role: Role) -> El {
    let cell = |r: Role| {
        let score = run.report.rankings.place(r, &entry.id);
        let score = score.map(|(_, score)| score);
        let color = if r == role {
            k.c.text_accent
        } else {
            k.c.text_base
        };
        col().w(66.0).gap(1.0).help(meaning(r)).children([
            note_at(k, r.label(), 11.0),
            rune::text(score.map_or("–".into(), |s| fixed(s, 1)))
                .font(sized(k.ty.mono, 13.0, None))
                .color(color),
        ])
    };
    let line = |roles: &[Role]| row().gap(2.0).children(roles.iter().map(|r| cell(*r)));
    col()
        .key("scores")
        .gap(6.0)
        .children([line(&Role::ALL[..4]), line(&Role::ALL[4..])])
}

/// The details of a form that is not in the last run.
fn missing(v: &V, close: El) -> Vec<El> {
    let (app, k) = (v.app, v.k);
    let id = &app.selected;
    let Some(form) = app.pokemon.iter().find(|p| p.id == *id) else {
        return vec![
            row().child(close),
            note(k, "Select a Pokémon to see its moves and matchups."),
        ];
    };
    let mut out = vec![
        center().children([
            heading(k, form.name.clone())
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .max_lines(2),
            close,
        ]),
        note(k, "This form is not in the cup of the last run."),
    ];
    let had = |run: &Run| run.report.rows.iter().any(|row| row.id == *id);
    if app.baseline().is_some_and(had) {
        let id = id.clone();
        out.push(
            button(k, "show-before", "Show details before the change")
                .size(ControlSize::Large)
                .variant(ButtonVariant::Outline)
                .on(move |s, _| s.inspect_before(id.clone())),
        );
    }
    out
}

pub fn inspector(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    if !app.inspector.open || !app.details {
        return el();
    }
    let pane = col().w_full().h_full().px(16.0).py(16.0).gap(14.0);
    let close = || {
        button(k, "hide-details", "Done")
            .size(ControlSize::Large)
            .on(|s, _| s.hide_details())
            .label("Close Pokémon details")
    };
    // A form that left the cup shows its baseline run, which has no baseline of its own.
    let base = app.baseline().filter(|_| !app.before);
    let found = app.shown_run().and_then(|r| {
        r.report
            .rows
            .iter()
            .position(|row| row.id == app.selected)
            .map(|i| (r, i))
    });
    let Some((run, index)) = found else {
        return pane.children(missing(v, close()));
    };
    let entry = &run.report.rows[index];
    if let Some(open) = app.open_alternates() {
        return pane.children(super::alternates::panel(v, run, entry, open, close()));
    }
    // The Rankings tab can show the list of a role. The other tabs use the Overall list.
    let role = if app.tab == Tab::Rankings {
        app.role
    } else {
        Role::Overall
    };
    let rank_in = |list: &Rankings| list.place(role, &entry.id).map(|(rank, _)| rank);
    let official = &run.report.rankings;
    let rank = rank_in(official);
    // The rank before and the rank now, with one method for both runs.
    let change = base.map(|b| {
        let old = b.report.rankings.compared_with(official);
        let new = official.compared_with(&b.report.rankings);
        (
            rank_in(old).map_or(-1, |rank| rank as i64 - 1),
            rank_in(new),
        )
    });
    let over = app.editor.draft.moves.iter().find(|o| o.id == entry.id);
    let selected = over.cloned().unwrap_or_else(|| MoveOverride {
        id: entry.id.clone(),
        fast: entry.moves.first().cloned().unwrap_or_default(),
        charged: entry
            .moves
            .iter()
            .skip(1)
            .take(2)
            .filter(|m| *m != "none")
            .cloned()
            .collect(),
    });
    let mut types: Vec<El> = entry.types.iter().map(|t| type_name(k, t)).collect();
    types.push(spacer());
    if let Some((before, rank)) = change {
        types.push(note(
            k,
            match (before, rank) {
                (..0, None) => String::new(),
                (..0, Some(rank)) => {
                    let had = |b: &Run| b.report.rows.iter().any(|row| row.id == entry.id);
                    rank_change(before, rank as i64 - 1, base.is_some_and(had), true)
                }
                (_, None) => format!("Was #{}", before + 1),
                (_, Some(rank)) => {
                    format!(
                        "Was #{}  {}",
                        before + 1,
                        rank_change(before, rank as i64 - 1, true, true)
                    )
                }
            },
        ));
    }
    let moves = (0..entry.moves.len()).map(|i| move_row(k, format!("move-{i}"), i, entry, MEDIUM));
    let mut moves_head = vec![heading_at(k, "Moves", 15.0), spacer()];
    if !app.before {
        moves_head.push(
            button(
                k,
                "moves",
                if over.is_some() {
                    "Edit fixed moves"
                } else {
                    "Choose moves"
                },
            )
            .size(ControlSize::Large)
            .variant(ButtonVariant::Outline)
            .on(move |s, _| s.choose_moves(Some(selected.clone()))),
        );
    }
    let mut moves_col = vec![center().children(moves_head)];
    moves_col.extend(moves);
    let shields = run.draft.shields;
    let summary = note(
        k,
        format!(
            "{} of {} wins at {shields} {}  ·  {} hard losses",
            entry.wins,
            run.report.rows.len() - 1,
            if shields == 1 { "shield" } else { "shields" },
            entry.hard_losses
        ),
    )
    .help("Each side has the same number of shields. In a hard loss, the opponent has a rating of 700 or more.");
    let mut top = Kids::default();
    if app.before {
        top.push(warning(
            k,
            format!(
                "This form left the cup. These results are from the run of {} at {}.",
                run.draft.name, run.time
            ),
        ));
    }
    pane.children(top).children([
        col().gap(7.0).w_full().children([
            center().children([
                heading(k, rank.map_or("–".to_owned(), |rank| format!("#{rank}")))
                    .color(k.c.text_accent)
                    .help(rank.map_or("No official rank".to_owned(), |_| {
                        format!("Rank in the {} list", role.label())
                    })),
                heading(k, entry.name.clone())
                    .grow(1.0)
                    .min_w(0.0)
                    .shrink()
                    .max_lines(2)
                    .help(entry.id.clone()),
                close(),
            ]),
            center().gap(12.0).children(types),
            summary,
            scores(k, run, entry, role),
        ]),
        line(k),
        col().w_full().gap(8.0).children(moves_col),
        line(k),
        matchups(v, run, base, index),
    ])
}

/// The result of a battle at 0, 1 and 2 shields. The baseline has only the count of its run. A
/// count without completed battles shows "…". A press opens the scenarios of that count.
fn at_each_shield_count(v: &V, run: &Run, subject: &str, opponent: &Matchup) -> El {
    let (app, k) = (v.app, v.k);
    let index = |id: &str| run.report.rows.iter().position(|row| row.id == id);
    let ratings = |shields: i32| {
        if shields == run.draft.shields {
            return Some((opponent.a, opponent.b));
        }
        let (a, b) = (index(subject)?, index(&opponent.row.id)?);
        app.ratings_at(shields).map(|m| (m[a][b], m[b][a]))
    };
    let lines = (0..3)
        .filter(|shields| !app.before || *shields == run.draft.shields)
        .map(|shields| {
            let (result, text) = ratings(shields).map_or(("…", String::new()), |(a, b)| {
                (outcome(a, b), format!("{a}  /  {b}"))
            });
            let said = format!("{}, {result}, {text}", shield_words(shields));
            let open = move |s: &mut Studio, tx: &mut Tx| s.show_alternates(shields, tx);
            let cells = vec![
                note(k, shield_words(shields)).w(68.0),
                label(k, result),
                spacer(),
                rune::text(text)
                    .font(sized(k.ty.mono, 13.0, None))
                    .color(k.c.text_base),
                note_at(k, "›", 15.0),
            ];
            table_row(k, false, true, open, None, cells)
                .key(format!("shields-{shields}"))
                .items_center()
                .w_full()
                .h(MATCH_HEIGHT)
                .px(8.0)
                .gap(8.0)
                .radius(7.0)
                .label(format!("{said}. Show other moves and baits"))
        });
    // The text of the rows starts and ends at the edges of the pane.
    col().mx(-8.0).children(lines)
}

struct Matchup<'a> {
    row: &'a Entry,
    /// The official Overall rank of the opponent.
    rank: Option<usize>,
    a: i32,
    b: i32,
    result: &'static str,
    previous: Option<&'static str>,
}

fn matchups(v: &V, run: &Run, base_run: Option<&Run>, index: usize) -> El {
    let (app, k) = (v.app, v.k);
    let rows = &run.report.rows;
    let matrix = &run.report.matrix;
    let subject = &rows[index];
    let base = base_run.map(|b| &b.report);
    let old: HashMap<&str, usize> = base.map_or_else(HashMap::new, |b| {
        b.rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.as_str(), i))
            .collect()
    });
    let old_index = old.get(subject.id.as_str()).copied();
    let matches = search(&app.opponent_search.text);
    let mut list: Vec<Matchup> = rows
        .iter()
        .enumerate()
        .filter(|(i, row)| *i != index && matches(row).is_some())
        .filter_map(|(i, row)| {
            let (a, b) = (matrix[index][i], matrix[i][index]);
            let result = outcome(a, b);
            let previous = match (base, old_index, old.get(row.id.as_str())) {
                (Some(base), Some(o), Some(&r)) => {
                    Some(outcome(base.matrix[o][r], base.matrix[r][o]))
                }
                _ => None,
            };
            let flipped = previous.is_some_and(|p| p != result && p != "Tie" && result != "Tie");
            let keep = match app.match_filter {
                MatchFilter::Flips => flipped,
                MatchFilter::Wins => result == "Win",
                MatchFilter::Losses => result == "Loss",
                MatchFilter::All => true,
            };
            keep.then_some(Matchup {
                row,
                rank: run.report.rank(i),
                a,
                b,
                result,
                previous,
            })
        })
        .collect();
    // The rows of a report are in the order of the Overall ranking.
    if app.match_sort == MatchSort::Rating {
        list.sort_by_key(|x| x.a);
        if app.match_filter == MatchFilter::Wins {
            list.reverse();
        }
    }
    let page = app
        .match_page
        .min(list.len().div_ceil(PAGE_SIZE).saturating_sub(1));
    let subject_id = subject.id.clone();
    let back = move |s: &mut Studio, _: &mut Tx| s.show_match(subject_id.clone(), String::new());
    if let Some(sel) = list.iter().find(|x| x.row.id == app.opponent) {
        let tone = match sel.a.cmp(&sel.b) {
            std::cmp::Ordering::Greater => k.c.success.fg,
            std::cmp::Ordering::Less => k.c.danger.fg,
            std::cmp::Ordering::Equal => k.c.text_muted,
        };
        let mut out = vec![
            button(k, "back-to-matches", "Back to matchups")
                .size(ControlSize::Large)
                .on(back),
            center().children([
                heading_at(
                    k,
                    match sel.rank {
                        Some(rank) => format!("vs. #{rank} {}", sel.row.name),
                        None => format!("vs. {}", sel.row.name),
                    },
                    16.0,
                )
                .grow(1.0)
                .shrink()
                .max_lines(2),
                ts(k, sel.result, k.ty.ui.size, Some(SEMIBOLD)).color(tone),
            ]),
        ];
        if let Some(p) = sel.previous.filter(|p| *p != sel.result) {
            out.push(note(k, format!("Previous result  ·  {p}")));
        }
        out.push(at_each_shield_count(v, run, &subject.id, sel));
        out.push(note(
            k,
            format!("The first rating belongs to {}.", subject.name),
        ));
        out.push(line(k));
        out.push(heading_at(k, "Opponent moves", 15.0));
        let moves = 0..sel.row.moves.len();
        out.extend(moves.map(|i| move_row(k, format!("opponent-move-{i}"), i, sel.row, 400.0)));
        out.push(
            button(k, "inspect-opponent", "Inspect opponent")
                .size(ControlSize::Large)
                .variant(ButtonVariant::Outline)
                .on({
                    let id = sel.row.id.clone();
                    move |s, _| s.inspect(id.clone())
                }),
        );
        return col()
            .key("evidence")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(14.0)
            .scroll(ScrollSpec::default())
            .children(out);
    }
    let filters: &[MatchFilter] = if old_index.is_none() {
        &MatchFilter::ALL[..3]
    } else {
        MatchFilter::ALL
    };
    let labels: Vec<&str> = filters.iter().map(|f| f.label()).collect();
    let chosen: Vec<MatchFilter> = filters.to_vec();
    let mut control = segmented(
        &labels,
        filters.iter().position(|f| *f == app.match_filter),
        "Matchup filter",
        move |s, i, _| s.filter_matches(chosen[i]),
    )
    .fit();
    if filters.len() == 4 {
        control = control.help(3, "The winner changed since the baseline.");
    }
    let field = clearable(
        &app.opponent_search,
        |s| &mut s.opponent_search,
        Studio::opponents_searched,
    )
    .placeholder("Find an opponent")
    .large();
    let sorts: Vec<&str> = MatchSort::ALL.iter().map(|s| s.label()).collect();
    let sort = select(
        v,
        "match-sort",
        &sorts,
        Some(app.match_sort.label()),
        |s, label, _| {
            if let Some(sort) = MatchSort::ALL.iter().find(|m| m.label() == label) {
                s.match_sort = *sort;
                s.match_page = 0;
            }
        },
    )
    .label("Sort opponents");
    let mut out = vec![
        center().children([
            heading_at(k, "Matchups", 15.0),
            spacer(),
            note(
                k,
                format!(
                    "{} of {}",
                    count(list.len()),
                    count(rows.len().saturating_sub(1))
                ),
            ),
        ]),
        keyed(control.build(k), "match-filter"),
        center().children([
            keyed(field.build(k), "opponent-search")
                .label("Search opponents")
                .grow(1.0)
                .shrink(),
            keyed(build_select(v, sort), "match-sort"),
        ]),
    ];
    if list.is_empty() {
        out.push(note(
            k,
            if app.match_filter == MatchFilter::Flips {
                "No changes in winner for these opponents."
            } else {
                "No matching opponents."
            },
        ));
    } else {
        let items = list
            .iter()
            .skip(page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .map(|x| {
                let rank = x.rank.map_or("–".into(), |rank| format!("#{rank}"));
                let (id, opponent) = (subject.id.clone(), x.row.id.clone());
                let open = move |s: &mut Studio, _: &mut Tx| {
                    s.show_match(id.clone(), opponent.clone());
                };
                let number = |text: String, width| {
                    rune::text(text)
                        .font(sized(k.ty.mono, 12.0, None))
                        .color(k.c.text_muted)
                        .align(rune::Align::End)
                        .w(width)
                };
                let said = [
                    x.row.name.clone(),
                    x.rank
                        .map_or("No official rank".into(), |r| format!("Rank {r}")),
                    format!("{} {}", x.result, x.a),
                ];
                list_row(
                    k,
                    false,
                    open,
                    vec![
                        number(rank, 38.0),
                        ts(k, x.row.name.clone(), 13.0, None)
                            .truncate()
                            .grow(1.0)
                            .shrink(),
                        note(k, x.result),
                        number(x.a.to_string(), 30.0),
                    ],
                )
                .key(format!("match-{}", x.row.id))
                .gap(8.0)
                .pr(8.0)
                .h(MATCH_HEIGHT)
                .label(said.join(", "))
            })
            .collect();
        out.push(row_list(
            format!("matches-{index}-{page}-{}", app.match_filter.label()),
            "Matchups",
            items,
        ));
    }
    if let Some(p) = pages(k, list.len(), page, true) {
        out.push(p);
    }
    col().w_full().grow(1.0).min_h(0.0).gap(10.0).children(out)
}

pub fn moves_editor(v: &V) -> Option<El> {
    let app = v.app;
    let moves = app.editing_moves.as_ref()?;
    let row = app
        .run
        .as_ref()?
        .report
        .rows
        .iter()
        .find(|r| r.id == moves.id)?;
    Some(sheet(v, "moves-editor", |v| {
        let k = v.k;
        let remaining: Vec<MoveOverride> = app
            .editor
            .draft
            .moves
            .iter()
            .filter(|o| o.id != moves.id)
            .cloned()
            .collect();
        let apply = |fixed: bool| {
            let mut editor = app.editor.clone();
            editor.draft.moves = remaining.clone();
            if fixed {
                editor.draft.moves.push(moves.clone());
            }
            edit(editor)
        };
        let field = |name: &'static str,
                     value: &str,
                     values: Vec<String>,
                     set: Box<dyn Fn(&str) -> MoveOverride>| {
            let labels: Vec<String> = values
                .iter()
                .map(|v| match special(row, v) {
                    Some((label, _)) => format!("{} ({label})", title(v)),
                    None => title(v),
                })
                .collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let current = values
                .iter()
                .position(|v| v == value)
                .map(|i| labels[i].clone());
            let pairs: Vec<(String, String)> =
                labels.iter().cloned().zip(values.iter().cloned()).collect();
            let set: std::rc::Rc<dyn Fn(&str) -> MoveOverride> = set.into();
            let pick = select(v, name, &refs, current.as_deref(), move |s, chosen, _| {
                if let Some((_, v)) = pairs.iter().find(|(l, _)| l == chosen) {
                    s.choose_moves(Some(set(v)));
                }
            })
            .appearance(SelectAppearance::Field)
            .label(name)
            .fill();
            col()
                .w_full()
                .gap(6.0)
                .children([label(k, name), keyed(build_select(v, pick), name)])
        };
        let one = moves.charged.first().cloned().unwrap_or_default();
        let two = moves
            .charged
            .get(1)
            .cloned()
            .unwrap_or_else(|| "none".into());
        let valid = row.fast_options.contains(&moves.fast)
            && row.charged_options.contains(&one)
            && (two == "none" || (two != one && row.charged_options.contains(&two)));
        let base = moves.clone();
        let fast = {
            let base = base.clone();
            Box::new(move |v: &str| MoveOverride {
                fast: v.to_owned(),
                ..base.clone()
            })
        };
        let first = {
            let (base, two) = (base.clone(), two.clone());
            Box::new(move |v: &str| MoveOverride {
                charged: if two == "none" || v == two {
                    vec![v.to_owned()]
                } else {
                    vec![v.to_owned(), two.clone()]
                },
                ..base.clone()
            })
        };
        let second = {
            let (base, one) = (base.clone(), one.clone());
            Box::new(move |v: &str| MoveOverride {
                charged: if v == "none" {
                    vec![one.clone()]
                } else {
                    vec![one.clone(), v.to_owned()]
                },
                ..base.clone()
            })
        };
        let seconds: Vec<String> = std::iter::once("none".to_owned())
            .chain(row.charged_options.iter().filter(|c| **c != one).cloned())
            .collect();
        Dialog::new("moves-editor", row.name.clone())
            .open(true)
            .width(420.0)
            .click_outside(true)
            .child(
                col().w_full().padding(16.0).gap(12.0).children([
                    field("Fast move", &moves.fast, row.fast_options.clone(), fast),
                    field("Charged move 1", &one, row.charged_options.clone(), first),
                    field("Charged move 2", &two, seconds, second),
                    center().children([
                        button(k, "automatic", "Use automatic moves").on(apply(false)),
                        spacer(),
                        button(k, "cancel-moves", "Cancel").on(|s, _| s.choose_moves(None)),
                        button(k, "apply-moves", "Apply")
                            .variant(ButtonVariant::Submit)
                            .disabled(!valid)
                            .on(apply(true)),
                    ]),
                ]),
            )
            .fit()
            .description("Set moves for this form only. Run the rankings to test the change.")
            .on_close(|s: &mut Studio| s.choose_moves(None))
    }))
}
