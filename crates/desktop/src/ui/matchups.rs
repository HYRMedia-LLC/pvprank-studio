//! The Matchups tab: the battles of a group against its opponents, and the gaps of a core.

use rune::{Color, El, ScrollSpec, col, el, row, spacer};
use rune_kit::{ButtonVariant, Checkbox, ControlSize, Kit};
use studio_analysis::matchups::{Outcome, Totals, best, open, outcome, pairs, partners, totals};

use super::*;
use crate::studio::{CORE, Matrix, Pick, Pokemon, Run, Side, Sort, Studio};

pub(super) const CELL: f32 = 44.0;
const ROW: f32 = 28.0;
const TICK: f32 = 22.0;
const RANK: f32 = 28.0;
const RECORD: f32 = 52.0;
const AVERAGE: f32 = 48.0;
const GAP: f32 = 4.0;
const HEAD: f32 = 88.0;
/// The width of the columns that stay in place, without the names.
const FIXED: f32 = TICK + RANK + RECORD + AVERAGE + 5.0 * GAP + 4.0;
/// The end of the name of a Shadow form.
const SHADOW: &str = " (Shadow)";

const LIMITS: &str = "Each number is one battle between two Pokémon. It is not a team win rate.";

struct Grid<'a> {
    v: &'a V<'a>,
    run: &'a Run,
    matrix: Option<&'a Matrix>,
    rows: Vec<usize>,
    opponents: Vec<usize>,
    core: Vec<usize>,
    open: Vec<usize>,
    shields: i32,
}

fn shape(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::HardWin => "▲",
        Outcome::Win => "△",
        Outcome::Tie => "=",
        Outcome::Loss => "▽",
        Outcome::HardLoss => "▼",
    }
}

pub(super) fn word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::HardWin => "hard win",
        Outcome::Win => "win",
        Outcome::Tie => "tie",
        Outcome::Loss => "loss",
        Outcome::HardLoss => "hard loss",
    }
}

/// The box of a result. The shape gives the result without the color.
pub(super) fn result_box(k: &Kit, outcome: Option<Outcome>, rating: String) -> El {
    let (fill, color) = match outcome {
        Some(Outcome::HardWin) => (k.c.success.fg.alpha(0.34), k.c.text_base),
        Some(Outcome::Win) => (k.c.success.fg.alpha(0.12), k.c.text_base),
        Some(Outcome::Loss) => (k.c.danger.fg.alpha(0.10), k.c.text_base),
        Some(Outcome::HardLoss) => (k.c.danger.fg.alpha(0.30), k.c.text_base),
        Some(Outcome::Tie) => (k.c.layer_02, k.c.text_base),
        None => (k.c.layer_01, k.c.text_muted),
    };
    let mark = outcome.map(shape).unwrap_or_default();
    row()
        .w(CELL - 2.0)
        .h(ROW - 2.0)
        .gap(2.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(fill)
        .children([
            rune::text(mark)
                .font(sized(k.ty.small, 9.0, None))
                .color(color),
            rune::text(rating)
                .font(sized(k.ty.mono, 11.0, None))
                .color(color),
        ])
}

fn record(k: &Kit, totals: Option<Totals>) -> El {
    let text = totals.map_or("–".into(), |t| {
        format!("{}–{}–{}", t.wins, t.draws, t.losses)
    });
    number(k, text, RECORD)
}

fn number(k: &Kit, text: String, width: f32) -> El {
    row().w(width).justify_end().child(
        rune::text(text)
            .font(sized(k.ty.mono, 12.0, None))
            .color(k.c.text_base),
    )
}

impl Grid<'_> {
    /// The width of the names. A wide window has space for the full name of most forms.
    fn name_width(&self) -> f32 {
        if self.v.app.width < 1280.0 {
            136.0
        } else {
            184.0
        }
    }

    fn name(&self, i: usize) -> &str {
        &self.run.report.rows[i].name
    }

    /// The left columns stay in place while the opponents scroll.
    fn fixed(&self, fill: Color, children: Vec<El>) -> El {
        row()
            .w(FIXED + self.name_width())
            .items_center()
            .gap(GAP)
            .fill(fill)
            .sticky_left(0.0)
            .children(children)
    }

    fn sort_button(&self, key: &str, label: &str, sort: Sort, width: f32) -> El {
        let (app, k) = (self.v.app, self.v.k);
        let on = app.board.sort == sort;
        // The first press shows the best rank, or the most wins, at the top.
        let rising = (sort == Sort::Rank) != app.board.reversed;
        let mark = match (on, rising) {
            (false, _) => "",
            (true, false) => " ↓",
            (true, true) => " ↑",
        };
        let color = if on { k.c.text_base } else { k.c.text_muted };
        k.interactive(
            row()
                .key(key.to_owned())
                .w(width)
                .h(22.0)
                .items_center()
                .justify_end()
                .radius(4.0)
                .role("button")
                .label(match (on, rising) {
                    (false, _) => format!("Sort by {label}"),
                    (true, true) => format!("Sort by {label}, now lowest first"),
                    (true, false) => format!("Sort by {label}, now highest first"),
                })
                .focusable(true)
                .press_on_return()
                .on_press_tx(move |s: &mut Studio, _: &mut Tx| s.sort_board(sort.clone()))
                .child(ts(k, format!("{label}{mark}"), 12.0, Some(MEDIUM)).color(color)),
        )
    }

    fn legend(&self) -> El {
        let k = self.v.k;
        let item = |outcome: Outcome, label: &str| {
            row().items_center().gap(5.0).children([
                rune::text(shape(outcome))
                    .font(sized(k.ty.small, 10.0, None))
                    .color(k.c.text_base),
                note(k, label),
            ])
        };
        row().gap(14.0).children([
            col().gap(2.0).children([
                item(Outcome::HardWin, "Hard win, 700 or more"),
                item(Outcome::Win, "Win"),
                item(Outcome::Tie, "Tie, 500"),
            ]),
            col().gap(2.0).children([
                item(Outcome::HardLoss, "Hard loss"),
                item(Outcome::Loss, "Loss"),
            ]),
        ])
    }

    fn header(&self) -> El {
        let (app, k) = (self.v.app, self.v.k);
        let third = if self.covers() {
            row().w(AVERAGE).justify_end().child(
                ts(k, "Covers", 12.0, Some(MEDIUM))
                    .help("The open opponents that this Pokémon beats. A dash marks a Pokémon that your team rules do not permit with the core."),
            )
        } else {
            self.sort_button("grid-sort-average", "Avg", Sort::Average, AVERAGE)
        };
        let labels = row().items_center().gap(GAP).children([
            self.sort_button("grid-sort-rank", "Rank", Sort::Rank, TICK + RANK + GAP),
            ts(k, "Pokémon", 12.0, Some(MEDIUM))
                .color(k.c.text_muted)
                .w(self.name_width()),
            self.sort_button("grid-sort-wins", "W–T–L", Sort::Wins, RECORD),
            third,
        ]);
        let left = col()
            .h(HEAD)
            .justify_between()
            .children([self.legend(), labels]);
        let names = self.opponents.iter().map(|&o| {
            let id = self.run.report.rows[o].id.clone();
            let sort = Sort::Against(id.clone());
            let on = app.board.sort == sort;
            let name = self.name(o).to_owned();
            // The rotation keeps the upright box, so the box of the text is as long as the column.
            let text = ts(k, name.clone(), 11.0, Some(MEDIUM))
                .color(if on { k.c.text_accent } else { k.c.text_base })
                .max_lines(2)
                .w(HEAD - 8.0);
            let turned = row()
                .w(HEAD - 8.0)
                .h(CELL - 8.0)
                .items_center()
                .rotate(-std::f32::consts::FRAC_PI_2)
                .child(text);
            k.interactive(
                row()
                    .key(format!("grid-sort-{id}"))
                    .w(CELL)
                    .h(HEAD)
                    .items_center()
                    .justify_center()
                    .radius(4.0)
                    .role("button")
                    .label(format!("Sort by the result against {name}"))
                    .focusable(true)
                    .tab_index(-1)
                    .press_on_return()
                    .on_press_tx(move |s: &mut Studio, _: &mut Tx| s.sort_board(sort.clone()))
                    .child(turned),
            )
        });
        row()
            .key("grid-head")
            .fill(k.c.bg_base)
            .sticky_top(0.0)
            .children([self.fixed(k.c.bg_base, vec![left])])
            .children(names)
    }

    /// True while the third column counts the open opponents that a row beats.
    fn covers(&self) -> bool {
        !self.core.is_empty() && self.core.len() < CORE
    }

    /// Whether the team rules permit the core with `form`.
    fn permitted(&self, form: usize) -> bool {
        let rules = &self.v.app.board.rules;
        rules.broken(&[&self.core[..], &[form]].concat()).is_none()
    }

    fn cell(&self, row_index: usize, a: usize, o: usize, tab: bool) -> El {
        let (app, k) = (self.v.app, self.v.k);
        let rows = &self.run.report.rows;
        let id = format!("cell-{row_index}-{}", rows[o].id);
        if a == o {
            return row()
                .key(id)
                .w(CELL)
                .h(ROW)
                .items_center()
                .justify_center()
                .radius(4.0)
                // The arrow keys keep their column when they cross the diagonal.
                .role("img")
                .label(format!("{} against itself, no battle", rows[a].name))
                .focusable(true)
                .tab_index(-1)
                .child(note(k, "–"));
        }
        let Some(matrix) = self.matrix else {
            return row()
                .key(id)
                .w(CELL)
                .h(ROW)
                .items_center()
                .justify_center()
                .child(
                    el().w(CELL - 2.0)
                        .h(ROW - 2.0)
                        .radius(4.0)
                        .fill(k.c.layer_01),
                );
        };
        let result = outcome(matrix, a, o);
        let rating = matrix[a][o];
        let (subject, opponent) = (rows[a].id.clone(), rows[o].id.clone());
        let shown = app.details && app.selected == subject && app.opponent == opponent;
        let body = result_box(k, Some(result), rating.to_string());
        let body = if shown {
            body.border(1.5, k.c.text_base)
        } else {
            body
        };
        k.interactive(
            row()
                .key(id)
                .w(CELL)
                .h(ROW)
                .items_center()
                .justify_center()
                .role("button")
                .label(format!(
                    "{} against {}, {}, {rating}, {}",
                    rows[a].name,
                    rows[o].name,
                    shield_words(self.shields),
                    word(result)
                ))
                .focusable(true)
                .tab_index(if tab { 0 } else { -1 })
                .press_on_return()
                .on_press_tx(move |s: &mut Studio, _: &mut Tx| {
                    s.show_match(subject.clone(), opponent.clone());
                })
                .child(body),
        )
    }

    fn row(&self, row_index: usize, a: usize) -> El {
        let (app, k) = (self.v.app, self.v.k);
        let entry = &self.run.report.rows[a];
        let ticked = self.core.contains(&a);
        let id = entry.id.clone();
        let tick = Checkbox::new(ticked)
            .disabled(!ticked && self.core.len() == CORE)
            .on_toggle(move |s: &mut Studio| s.toggle_core(&id))
            .label("")
            .build(k);
        let result = self.matrix.map(|matrix| totals(matrix, a, &self.opponents));
        let third = match self.matrix {
            Some(matrix) if self.covers() && !ticked && self.permitted(a) => {
                let left = open(matrix, &[a], &self.open).len();
                (self.open.len() - left).to_string()
            }
            Some(_) if self.covers() => "–".into(),
            _ => result.map_or("–".into(), |t| fixed(t.average, 0)),
        };
        let rank = if entry.score.is_some() {
            (a + 1).to_string()
        } else {
            "–".into()
        };
        let id = entry.id.clone();
        // A short column cuts the species, because "Shadow" tells two rows of one species apart.
        let (species, shadow) = match entry.name.strip_suffix(SHADOW) {
            Some(species) => (species, SHADOW),
            None => (&entry.name[..], ""),
        };
        let part = |words: &str| ts(k, words.to_owned(), 13.0, Some(MEDIUM));
        let name = [part(species).truncate().min_w(0.0).shrink(), part(shadow)];
        let name = k.interactive(
            row()
                .key(format!("grid-name-{id}"))
                .w(self.name_width())
                .h(ROW)
                .items_center()
                .radius(4.0)
                .role("button")
                .label(format!("Details of {}", entry.name))
                .focusable(true)
                .tab_index(-1)
                .press_on_return()
                .on_press_tx(move |s: &mut Studio, _: &mut Tx| s.inspect(id.clone()))
                .children(name),
        );
        let left = vec![
            keyed(tick, format!("grid-tick-{}", entry.id))
                .w(TICK)
                .label(format!("{} in the core", entry.name)),
            number(k, rank, RANK),
            name,
            record(k, result),
            number(k, third, AVERAGE),
        ];
        let shown = app.details && app.selected == entry.id;
        let cells = self.opponents.iter().enumerate();
        let cells = cells.map(|(i, &o)| {
            let first = self.opponents.iter().position(|o| *o != a) == Some(i);
            self.cell(row_index, a, o, row_index == 0 && first)
        });
        let line = row()
            .key(format!("grid-row-{}", entry.id))
            .h(ROW)
            .items_center();
        let fill = if shown { k.c.layer_02 } else { k.c.bg_base };
        line.children([self.fixed(fill, left)]).children(cells)
    }

    /// The best result of the core against each opponent.
    fn core_row(&self) -> Option<El> {
        let k = self.v.k;
        let matrix = self.matrix.filter(|_| self.core.len() > 1)?;
        let mut sum = Totals::default();
        let cells: Vec<El> = self
            .opponents
            .iter()
            .map(|&o| {
                let cell = row().w(CELL).h(ROW).items_center().justify_center();
                let Some(member) = best(matrix, &self.core, o) else {
                    return cell.child(note(k, "–"));
                };
                let result = outcome(matrix, member, o);
                match result {
                    Outcome::HardWin | Outcome::Win => sum.wins += 1,
                    Outcome::Tie => sum.draws += 1,
                    _ => sum.losses += 1,
                }
                let body = result_box(k, Some(result), matrix[member][o].to_string());
                let body = if self.open.contains(&o) {
                    body.border(1.5, k.c.text_base)
                } else {
                    body
                };
                let spoken = format!(
                    "Best of the core against {}: {}, {}, {}",
                    self.name(o),
                    self.name(member),
                    matrix[member][o],
                    word(result)
                );
                cell.child(body).role("img").label(spoken)
            })
            .collect();
        let title = format!("Best of {}", self.core.len());
        let left = vec![
            row().w(TICK + RANK + GAP),
            label(k, title).w(self.name_width()),
            record(k, Some(sum)),
            row().w(AVERAGE),
        ];
        Some(
            row()
                .key("grid-core")
                .h(ROW + 8.0)
                .items_center()
                .fill(k.c.bg_base)
                .sticky_bottom(-1.0)
                .children([self.fixed(k.c.bg_base, left)])
                .children(cells),
        )
    }

    fn view(&self) -> El {
        // The space keeps the focus ring of the first row below the header.
        let mut rows = vec![self.header(), el().h(3.0)];
        rows.extend(self.rows.iter().enumerate().map(|(i, &a)| self.row(i, a)));
        rows.extend(self.core_row());
        let width = FIXED + self.name_width() + CELL * self.opponents.len() as f32;
        col()
            .key("grid")
            .w_full()
            .shrink()
            .min_h(ROW * 4.0 + HEAD)
            .scroll_xy()
            .scroll(ScrollSpec::default())
            .role("group")
            .label("Matchups")
            .directional_focus()
            .child(col().w(width).children(rows))
    }

    /// The names of the first forms in `list`.
    fn names(&self, list: &[usize]) -> String {
        const SHOWN: usize = 8;
        let names: Vec<_> = list.iter().take(SHOWN).map(|&i| self.name(i)).collect();
        match list.len().checked_sub(SHOWN) {
            Some(more) if more > 0 => format!("{} and {more} more", names.join(", ")),
            _ => names.join(", "),
        }
    }

    /// The gaps of the core, and the Pokémon that close them.
    fn core_panel(&self, matrix: &Matrix) -> El {
        let (app, k) = (self.v.app, self.v.k);
        let chip = |key: String, words: String, detail: String, add: Vec<String>| {
            button(k, &key, format!("{words}  {detail}"))
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Small)
                .on(move |s, _| {
                    for id in &add {
                        s.toggle_core(id);
                    }
                })
        };
        let id = |i: usize| self.run.report.rows[i].id.clone();
        let chips = |title: &str, chips: Vec<El>| {
            let mut all = vec![note(k, title)];
            all.extend(chips);
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .flex_wrap()
                .children(all)
        };
        let help = "An opponent is open if no member of the core beats it. A tie stays open.";
        let title = if self.core.is_empty() {
            "Core".to_owned()
        } else {
            let names: Vec<_> = self.core.iter().map(|&i| self.name(i)).collect();
            names.join(" + ")
        };
        let closed = app.board.core_closed;
        let words = if closed { "Show more" } else { "Show less" };
        let mut head = vec![
            heading_at(k, title, 14.0).truncate().shrink(),
            spacer(),
            button(k, "core-toggle", words)
                .ghost()
                .size(ControlSize::Small)
                .on(|s, _| s.board.core_closed = !s.board.core_closed)
                .expanded(!closed)
                .label(format!("{words} of the core")),
        ];
        if !self.core.is_empty() {
            head.push(
                button(k, "core-clear", "Clear")
                    .ghost()
                    .size(ControlSize::Small)
                    .on(|s, _| s.board.core.clear()),
            );
        }
        let mut out = vec![center().children(head)];
        let no_team = super::balance::no_team(k, app);
        let warned = no_team.is_some();
        out.extend(no_team);
        if self.core.is_empty() && closed {
            return self.panel(out);
        }
        if self.core.is_empty() {
            out.push(note(
                k,
                "Tick up to three Pokémon to see the opponents that they do not beat.",
            ));
            let found = pairs(matrix, &self.rows, &self.opponents, &app.board.rules);
            let found = found
                .into_iter()
                .take(3)
                .enumerate()
                .map(|(i, ([a, b], open))| {
                    let words = format!("{} + {}", self.name(a), self.name(b));
                    chip(
                        format!("core-pair-{i}"),
                        words,
                        format!("{open} open"),
                        vec![id(a), id(b)],
                    )
                });
            let found: Vec<_> = found.collect();
            if !found.is_empty() {
                out.push(chips("Pairs with the fewest open opponents", found));
            }
            out.push(note(k, LIMITS));
            return self.panel(out);
        }
        if let Some(rule) = app.board.rules.broken(&self.core).filter(|_| !warned) {
            let words = format!("No full team can have this core. {rule}");
            out.push(
                note(k, words)
                    .key("core-broken")
                    .color(k.c.warning.fg)
                    .role("status"),
            );
        }
        out.push(if self.open.is_empty() {
            label(k, "No open opponents").help(help)
        } else {
            let total = self
                .opponents
                .iter()
                .filter(|o| !self.core.contains(o))
                .count();
            row().w_full().gap(6.0).children([
                note(k, format!("{} of {total} open", self.open.len())).help(help),
                label(k, self.names(&self.open)).key("core-open").shrink(),
            ])
        });
        if closed {
            return self.panel(out);
        }
        let counts: Vec<_> = (0..3)
            .map(|n| {
                let ratings = app.ratings_at(n);
                let open = ratings.map(|m| open(m, &self.core, &self.opponents).len());
                format!(
                    "{}: {}",
                    shield_words(n),
                    open.map_or("…".into(), |n| format!("{n} open"))
                )
            })
            .collect();
        out.push(note(k, counts.join("  ·  ")).key("core-shields"));
        if self.covers() && !self.open.is_empty() {
            let all: Vec<_> = (0..self.run.report.rows.len()).collect();
            let found = partners(matrix, &self.core, &self.opponents, &all, &app.board.rules);
            let found = found.into_iter().take(3).map(|partner| {
                let form = &self.run.report.rows[partner.form];
                let rank = form
                    .score
                    .map_or("–".into(), |_| format!("#{}", partner.form + 1));
                let beats = self.open.len() - partner.open.len();
                chip(
                    format!("core-add-{}", form.id),
                    format!("{rank} {}", form.name),
                    format!("{beats} of {}", self.open.len()),
                    vec![form.id.clone()],
                )
            });
            let found: Vec<_> = found.collect();
            if !found.is_empty() {
                out.push(chips("Beat the most of them", found));
            }
        }
        out.push(note(k, LIMITS));
        self.panel(out)
    }

    fn panel(&self, children: Vec<El>) -> El {
        col().key("core").w_full().gap(6.0).children(children)
    }
}

/// The choice of the forms on one side.
fn side(v: &V, side: Side) -> El {
    let (app, k) = (v.app, v.k);
    const TOPS: [(&str, usize); 3] = [("Top 12", 12), ("Top 24", 24), ("Top 48", 48)];
    let pick = match side {
        Side::Group => Some(&app.board.group),
        Side::Opponents => app.board.opponents.as_ref(),
    };
    let current = match pick {
        None => "Same as group".to_owned(),
        Some(Pick::Top(n)) => format!("Top {n}"),
        Some(Pick::Custom(_)) => format!("My list, {}", app.board_side(side).len()),
    };
    let mut labels: Vec<&str> = TOPS.iter().map(|(name, _)| *name).collect();
    if side == Side::Opponents {
        labels.insert(0, "Same as group");
    }
    if !labels.contains(&current.as_str()) {
        labels.insert(0, &current);
    }
    let (key, name) = match side {
        Side::Group => ("grid-group", "Group"),
        Side::Opponents => ("grid-opponents", "Opponents"),
    };
    let choose = select(v, key, &labels, Some(&current), move |s, name, _| {
        let top = TOPS.iter().find(|(n, _)| *n == name);
        if top.is_some() || name == "Same as group" {
            s.pick_board(side, top.map(|(_, n)| Pick::Top(*n)));
        }
    });
    let choose = keyed(build_select(v, choose), key).label(name);
    row()
        .items_center()
        .gap(2.0)
        .children([note(k, name), choose])
}

/// The Pokémon that match the search. Each one can join or leave both sides.
fn found(v: &V, run: &Run) -> Option<El> {
    let (app, k) = (v.app, v.k);
    let text = app.board.search.text.trim();
    if text.is_empty() {
        return None;
    }
    let mut out = kids![];
    if app.board_is_list() {
        let (ids, unknown) = app.board_listed();
        let show = |key: &str, words: &str, side: Side| {
            button(k, key, format!("Show {} Pokémon as {words}", ids.len()))
                .variant(ButtonVariant::Outline)
                .disabled(ids.is_empty())
                .on(move |s, _| s.show_listed(side))
        };
        out.push(center().children([
            show("grid-list-group", "the group", Side::Group),
            show("grid-list-opponents", "the opponents", Side::Opponents),
        ]));
        if !unknown.is_empty() {
            let names = unknown.join(", ");
            out.push(note(k, format!("Not in this run: {names}")).role("status"));
        }
    } else {
        let rows = &run.report.rows;
        let forms = super::quick_add::matching(app, text);
        let known = |form: &&Pokemon| rows.iter().any(|row| row.id == form.id);
        let forms: Vec<_> = forms.into_iter().filter(known).take(5).collect();
        if forms.is_empty() {
            out.push(note(k, "No match in this run").role("status"));
        }
        let sides = [(Side::Group, "Group"), (Side::Opponents, "Opponents")];
        let listed = sides.map(|(side, _)| app.board_side(side));
        for form in forms {
            let mut line = vec![label(k, form.name.clone()).grow(1.0)];
            for ((side, name), listed) in sides.iter().zip(&listed) {
                let (side, id) = (*side, form.id.clone());
                let on = listed.iter().any(|&i| rows[i].id == id);
                let check = Checkbox::new(on)
                    .on_toggle(move |s: &mut Studio| s.toggle_board(side, &id))
                    .label(*name)
                    .build(k);
                line.push(keyed(
                    check,
                    format!("grid-{}-{}", name.to_lowercase(), form.id),
                ));
            }
            out.push(center().gap(14.0).h(ROW).children(line));
        }
    }
    Some(rules::panel(k).key("grid-found").children(out))
}

fn controls(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let shields = segmented(
        &["0", "1", "2"],
        usize::try_from(app.board_shields()).ok(),
        "Shields for each side",
        |s, i, _| s.board.shields = Some(i as i32),
    )
    .width(Some(108.0))
    .build(k);
    let mut search = clearable(&app.board.search, |s| &mut s.board.search, |_| {})
        .placeholder("Find or paste Pokémon")
        .label("Find or paste Pokémon")
        .on_input_paste(|s: &mut Studio, content, _| s.paste_board(content.text()));
    if app.board_is_list() {
        search = search.on_submit(|s: &mut Studio, _| s.show_listed(Side::Group));
    } else if let Some(first) = super::quick_add::matching(app, &app.board.search.text)
        .into_iter()
        .find(|p| run.report.rows.iter().any(|row| row.id == p.id))
    {
        let id = first.id.clone();
        search = search.on_submit(move |s: &mut Studio, _| s.toggle_board(Side::Group, &id));
    }
    center().gap(12.0).flex_wrap().children([
        note(k, "Shields").help("This changes only this tab. It does not change the cup rules."),
        keyed(shields, "grid-shields"),
        side(v, Side::Group),
        side(v, Side::Opponents),
        col()
            .grow(1.0)
            .min_w(180.0)
            .child(keyed(search.build(k), "grid-search")),
    ])
}

pub fn matchups(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let shields = app.board_shields();
    let matrix = app.ratings_at(shields);
    let (core, opponents) = (app.board_core(), app.board_side(Side::Opponents));
    let gaps = matrix.map_or_else(Vec::new, |matrix| open(matrix, &core, &opponents));
    let grid = Grid {
        v,
        run,
        matrix,
        rows: app.board_rows(),
        opponents,
        open: gaps,
        core,
        shields,
    };
    let mut out = kids![controls(v, run)];
    if let Some(found) = found(v, run) {
        out.push(found);
    }
    if !app.board.error.is_empty() && matrix.is_none() {
        out.push(
            center().children([
                note(k, app.board.error.clone())
                    .color(k.c.danger.fg)
                    .role("alert"),
                button(k, "grid-retry", "Retry").on(|s, _| s.retry_board()),
            ]),
        );
        return col().w_full().grow(1.0).min_h(0.0).gap(12.0).children(out);
    }
    if grid.rows.is_empty() || grid.opponents.is_empty() {
        let side = if grid.rows.is_empty() {
            Side::Group
        } else {
            Side::Opponents
        };
        out.push(
            col()
                .w_full()
                .grow(1.0)
                .items_center()
                .justify_center()
                .gap(8.0)
                .children([
                    heading(k, "No Pokémon to compare"),
                    button(k, "grid-top", "Use the top 12")
                        .on(move |s, _| s.pick_board(side, Some(Pick::Top(12)))),
                ]),
        );
        return col().w_full().grow(1.0).min_h(0.0).gap(12.0).children(out);
    }
    out.push(grid.view());
    out.push(line(k));
    out.push(match matrix {
        Some(matrix) => grid.core_panel(matrix),
        None => note(
            k,
            format!("Running the battles at {}…", shield_words(shields)),
        )
        .role("status"),
    });
    col().w_full().grow(1.0).min_h(0.0).gap(10.0).children(out)
}
