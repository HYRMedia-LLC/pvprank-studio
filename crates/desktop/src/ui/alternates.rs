//! The alternate scenarios of a matchup: what changes its result.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::{ButtonVariant, ControlSize, Kit};
use studio_analysis::Entry;
use studio_analysis::alternates::{BAITS, Outcome, Row, Scenarios, Way, grade, way_name};

use super::inspector::special_label;
use super::matchups::{CELL, result_box, word};
use super::*;
use crate::studio::{Alternates, Run, Studio};

/// The width of a column of the bait grid.
const BAIT: f32 = 60.0;

fn rating_box(k: &Kit, outcome: Outcome) -> El {
    result_box(k, Some(grade(outcome)), outcome.rating.to_string())
}

/// The results of the selected moves: a row for each of your baits, a column for each of theirs.
fn bait_grid(k: &Kit, found: &Scenarios) -> El {
    // A narrow column breaks "Always works" into two lines.
    let head = BAITS.map(|bait| {
        let title = note(k, bait).align(rune::Align::Center);
        row().w(BAIT).justify_center().child(title.w(BAIT - 8.0))
    });
    let mut rows = vec![
        center().gap(0.0).children([
            spacer(),
            row()
                .w(3.0 * BAIT)
                .justify_center()
                .child(label(k, "Their baits")),
        ]),
        row()
            .w_full()
            .items_end()
            .children([label(k, "Your baits"), spacer()])
            .children(head),
    ];
    rows.extend(BAITS.iter().enumerate().map(|(own, bait)| {
        let cells = BAITS.iter().enumerate().map(|(other, theirs)| {
            let outcome = found.results.baits[own][other];
            let selected = found.baits == [own, other];
            let body = rating_box(k, outcome);
            let body = if selected {
                body.key(format!("selected-bait-{own}-{other}"))
                    .border(1.5, k.c.text_base)
            } else {
                body
            };
            let said = format!(
                "Your baits {bait}, their baits {theirs}, {}, {}",
                outcome.rating,
                word(grade(outcome))
            );
            k.interactive(
                row()
                    .key(format!("bait-{own}-{other}"))
                    .w(BAIT)
                    .h(32.0)
                    .items_center()
                    .justify_center()
                    .radius(4.0)
                    .role("button")
                    .checked(selected)
                    .label(said)
                    .focusable(true)
                    .press_on_return()
                    .on_press_tx(move |s: &mut Studio, _: &mut Tx| s.select_baits([own, other]))
                    .child(body),
            )
        });
        row()
            .w_full()
            .items_center()
            .children([note(k, *bait), spacer()])
            .children(cells)
    }));
    col().key("baits").w_full().gap(2.0).children(rows)
}

fn way_key(side: usize, way: Way) -> String {
    let moves = way.map_or("choice".into(), |moves| moves.join("-"));
    format!("play-{side}-{moves}")
}

/// The ways to use the selected charged moves of one side, the best one for this side first.
fn ways(k: &Kit, found: &Scenarios, side: usize) -> Option<El> {
    let plays = &found.results.sides[side].plays;
    // One charged move has one way.
    if plays.len() < 2 {
        return None;
    }
    let head = ["How you play", "How they play"][side];
    let body = if found.ways_matter(side) {
        let items = plays.iter().map(|p| {
            let (way, outcome) = (p.moves, p.outcome);
            let name = way_name(way);
            let when = way.filter(|[a, b]| a != b);
            let when = when.map(|[_, b]| format!("{} when the shields are gone", title(b)));
            let result = format!("{} {}", word(grade(outcome)), outcome.rating);
            let said = [Some(name.clone()), when.clone(), Some(result)];
            let said: Vec<_> = said.into_iter().flatten().collect();
            let lines = std::iter::once(ts(k, name, 13.0, None)).chain(when.map(|w| note(k, w)));
            let key = way_key(side, way);
            let mut result = rating_box(k, outcome);
            if p.selected {
                // The replay waits for the key of the selected way.
                result = result.key(format!("selected-{key}"));
            }
            let select = move |s: &mut Studio, _: &mut Tx| s.select_way(side, way);
            list_row(
                k,
                p.selected,
                select,
                vec![
                    col().grow(1.0).shrink().min_w(0.0).gap(2.0).children(lines),
                    row().w(CELL).justify_end().child(result),
                ],
            )
            .key(key)
            .px(8.0)
            .py(5.0)
            .gap(8.0)
            .label(said.join(", "))
        });
        col()
            .w_full()
            .gap(2.0)
            .role("listbox")
            .label(head)
            .focus_group()
            .children(items)
    } else {
        let whose = ["your", "their"][side];
        note(
            k,
            format!("The order of {whose} charged moves does not change this result"),
        )
    };
    let section = col().w_full().gap(6.0);
    Some(
        section
            .key(format!("plays-{side}"))
            .children([heading_at(k, head, 15.0), body]),
    )
}

/// The fast move above the charged moves, each with its label.
fn moves(k: &Kit, entry: &Entry, r: &Row) -> [El; 2] {
    let one = |id: &str, plus: &str, weight| {
        let id = id.to_owned();
        let name = ts(k, format!("{plus}{}", title(&id)), 13.0, weight);
        let cells = std::iter::once(name).chain(special_label(k, entry, &id));
        row().items_center().gap(6.0).children(cells)
    };
    let charged = r.moveset.charged.iter().enumerate();
    let charged = charged.map(|(i, id)| one(id, if i > 0 { "+ " } else { "" }, None));
    [
        one(r.moveset.fast, "", Some(MEDIUM)),
        row().w_full().flex_wrap().gap(5.0).children(charged),
    ]
}

fn row_key(side: usize, r: &Row) -> String {
    let charged = r.moveset.charged.join("-");
    format!("moveset-{side}-{}-{charged}", r.moveset.fast)
}

/// The movesets of one side. The first ones change the winner.
fn side(v: &V, found: &Scenarios, side: usize, entry: &Entry, shown: usize) -> Vec<El> {
    let k = v.k;
    let results = &found.results.sides[side];
    let opponents = found.results.sides[1 - side].movesets;
    // The selected moves are always in view.
    let rows = results.rows.iter().enumerate();
    let rows = rows.filter(|(i, row)| *i < shown || row.selected);
    let names = |r: &Row| {
        let ids = std::iter::once(&r.moveset.fast).chain(&r.moveset.charged);
        ids.map(|id| title(id)).collect::<Vec<_>>().join(", ")
    };
    let current = results.rows.iter().find(|row| row.selected);
    // The replay waits for the key of the selected moves.
    let selected = note(
        k,
        format!("Selected: {}", current.map(names).unwrap_or_default()),
    )
    .key(current.map_or(String::new(), |r| format!("selected-{}", row_key(side, r))));
    let items: Vec<El> = rows
        .map(|(_, r)| {
            let mut facts = vec![];
            if r.lowest != r.highest {
                facts.push(format!("{}–{} with other play", r.lowest, r.highest));
            }
            if let Some(beats) = r.beats {
                facts.push(format!("Beats {} of {}", count(beats), count(opponents)));
            }
            let result = format!("{} {}", word(grade(r.outcome)), r.outcome.rating);
            let mut said = vec![names(r), result];
            said.extend(facts.iter().cloned());
            let mut lines = moves(k, entry, r).to_vec();
            if !facts.is_empty() {
                lines.push(note(k, facts.join("  ·  ")));
            }
            let moveset = r.moveset.clone();
            let select = move |s: &mut Studio, _: &mut Tx| s.select_moves(side, moveset.clone());
            list_row(
                k,
                r.selected,
                select,
                vec![
                    col().grow(1.0).shrink().min_w(0.0).gap(2.0).children(lines),
                    row().w(CELL).justify_end().child(rating_box(k, r.outcome)),
                ],
            )
            .key(row_key(side, r))
            .px(8.0)
            .py(7.0)
            .gap(8.0)
            .label(said.join(", "))
        })
        .collect();
    let whose = ["Your moves", "Their moves"][side];
    let left = results.rows.len() - items.len();
    let mut out = vec![
        col().w_full().gap(3.0).children([
            center().children([
                heading_at(k, whose, 15.0),
                note(k, entry.name.clone()).truncate().shrink(),
            ]),
            selected,
        ]),
        col()
            .key(format!("movesets-{side}"))
            .w_full()
            .gap(2.0)
            .role("listbox")
            .label(whose)
            .focus_group()
            .children(items),
    ];
    if left > 0 {
        out.push(
            button(
                k,
                &format!("more-{side}"),
                format!("Show more ({} left)", count(left)),
            )
            .size(ControlSize::Large)
            .variant(ButtonVariant::Outline)
            .on(move |s, _| s.show_more_movesets(side)),
        );
    }
    out
}

/// The scenarios of `entry`, in place of its details.
pub fn panel(v: &V, run: &Run, entry: &Entry, open: &Alternates, close: El) -> Vec<El> {
    let k = v.k;
    let rows = &run.report.rows;
    let Some(opponent) = rows.iter().position(|row| row.id == v.app.opponent) else {
        return vec![close];
    };
    let rank = run.report.rank(opponent);
    let opponent = &rows[opponent];
    let versus = match rank {
        Some(rank) => format!("vs. #{rank} {}", opponent.name),
        None => format!("vs. {}", opponent.name),
    };
    let head = vec![
        center().children([
            button(k, "alternates-back", "Back to matchup")
                .size(ControlSize::Large)
                .on(|s, tx| s.hide_alternates(tx)),
            spacer(),
            close,
        ]),
        col().w_full().gap(3.0).children([
            heading(k, entry.name.clone()).max_lines(2),
            center().children([
                ts(k, versus, 14.0, Some(MEDIUM)).max_lines(2).shrink(),
                spacer(),
                note(k, format!("{} each", shield_words(open.shields()))),
            ]),
        ]),
        line(k),
    ];
    let mut body = Kids::default();
    if !open.error.is_empty() {
        body.push(super::rankings::warning(k, open.error.clone()));
    }
    if let Some(found) = &open.found {
        body.push(
            ts(k, found.answer(), 15.0, Some(SEMIBOLD))
                .key("alternates-answer")
                .role("status"),
        );
        for side in 0..2 {
            if let Some(ways) = ways(k, found, side) {
                body.push(ways);
            }
        }
        for notice in found.notices() {
            body.push(note(k, notice));
        }
        body.push(if found.baits_matter() {
            bait_grid(k, found)
        } else {
            label(k, "Baits do not change this result.").key("baits-equal")
        });
        for (i, entry) in [entry, opponent].into_iter().enumerate() {
            body.push(line(k));
            for part in side(v, found, i, entry, open.shown[i]) {
                body.push(part);
            }
        }
        body.push(note(
            k,
            format!(
                "Each number is the rating of {}. Above 500 is a win. A selection here does not change the cup.",
                entry.name
            ),
        ));
    } else if open.error.is_empty() {
        body.push(note(k, "Playing the battles…").role("status"));
    }
    let body = col()
        .key("alternates")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .children(body);
    head.into_iter().chain([body]).collect()
}
