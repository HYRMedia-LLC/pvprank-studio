//! The Balance tab: the three targets, their gauges, and the rule changes of the last run.

use rune::{El, ScrollSpec, col, el, row, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, ControlSize, Kit, glyphs};
use std::collections::HashMap;
use studio_analysis::{Balance, Band, Target};
use studio_formats::Draft;

use super::*;
use crate::draft::inputs;
use crate::studio::{AppliedTrial, Job, Run, Studio};

fn grade(band: Band) -> &'static str {
    match band {
        Band::Excellent => "Excellent",
        Band::Good => "Good",
        Band::AboveTarget => "Above target",
        Band::NeedsReview => "Needs review",
        Band::Unavailable => "Unavailable",
    }
}

fn percent(n: Option<f64>) -> String {
    n.map_or_else(|| "N/A".into(), |n| format!("{}%", fixed(100.0 * n, 2)))
}

fn limit(n: f64) -> String {
    format!("{}%", (100.0 * n).round())
}

/// Keeps the displayed value consistent with the band at a rounding boundary.
pub(super) fn reading(t: &Target) -> String {
    let Some(value) = t.value else {
        return "N/A".into();
    };
    let rounded = percent(Some(value));
    if [t.excellent, t.good, t.review_above]
        .iter()
        .any(|c| value > *c && rounded == percent(Some(*c)))
    {
        format!(">{rounded}")
    } else {
        rounded
    }
}

/// A balance target: its element key, its name, what it measures, and its value in a report.
pub(super) struct Metric {
    key: &'static str,
    pub name: &'static str,
    meaning: &'static str,
    pub of: fn(&Balance) -> Target,
}

pub(super) const METRICS: [Metric; 3] = [
    Metric {
        key: "hardPairs",
        name: "Hard pairs",
        meaning: "One-sided matchups with a winning rating of 700 or more.",
        of: |b| b.hard_pairs,
    },
    Metric {
        key: "pressure",
        name: "Peak pressure",
        meaning: "How strongly the most dominant form limits your choices.",
        of: |b| b.pressure,
    },
    Metric {
        key: "cycleExposure",
        name: "Cycle exposure",
        meaning: "How common and decisive rock-paper-scissors matchups are.",
        of: |b| b.cycle_exposure,
    },
];

/// A warning for a cup that no team can play. Its measures can meet each target.
pub(super) fn no_team(k: &Kit, app: &Studio) -> Option<El> {
    let problem = app.board.no_team.as_ref()?;
    let text = format!("This cup has no legal team. {problem} Change the rules first.");
    Some(rankings::warning(k, text).key("no-team").role("status"))
}

pub(super) fn targets(k: &Kit, met: usize) -> El {
    let mut dots: Vec<El> = (0..METRICS.len())
        .map(|i| {
            el().w(7.0).h(7.0).radius(4.0).fill(if i < met {
                k.c.success.fg
            } else {
                k.c.border_base
            })
        })
        .collect();
    dots.push(note(k, format!("{met} of 3 targets met")));
    row().items_center().gap(6.0).children(dots)
}

/// The change from `old` to `new` in percentage points. A lower value is better.
pub(super) fn difference(
    k: &Kit,
    new: Option<f64>,
    old: Option<f64>,
) -> (String, &'static str, Color) {
    let Some(d) = new.zip(old).map(|(new, old)| (new - old) * 100.0) else {
        return ("N/A".into(), "", k.c.text_muted);
    };
    if d == 0.0 {
        return ("No change".into(), "", k.c.text_muted);
    }
    let size = if d.abs() < 0.005 {
        "<0.01".to_owned()
    } else {
        fixed(d.abs(), 2)
    };
    if d < 0.0 {
        (format!("−{size}"), "better", k.c.success.fg)
    } else {
        (format!("+{size}"), "worse", k.c.warning.fg)
    }
}

fn band_color(k: &Kit, band: Band) -> Color {
    match band {
        Band::Unavailable => k.c.text_muted,
        Band::NeedsReview => k.c.danger.fg,
        Band::AboveTarget => k.c.warning.fg,
        Band::Excellent | Band::Good => k.c.success.fg,
    }
}

/// Cycle exposure is much smaller than the other percentages. It has its own scale.
fn gauge(k: &Kit, t: &Target, width: f32) -> Option<El> {
    let v = t.value?;
    let scale = if t.good < 0.1 { v.max(0.07) } else { 1.0 };
    let value = (width as f64 * v / scale).round() as i64;
    let goal = (width as f64 * t.good / scale).round() as i64;
    let tone = if v <= t.good {
        k.c.success.fg
    } else if t.band == Band::AboveTarget {
        k.c.warning.fg
    } else {
        k.c.danger.fg
    };
    let segment = |start: i64, end: i64| {
        (end > start).then(|| {
            el().w((end - start) as f32).h(3.0).fill(if start < value {
                tone
            } else {
                k.c.border_base
            })
        })
    };
    let parts = [
        segment(0, goal.min(value)),
        segment(value, goal),
        Some(el().w(2.0).h(7.0).fill(k.c.text_base)),
        segment(goal, value),
        segment(goal.max(value), width as i64),
    ];
    Some(row().items_center().children(parts.into_iter().flatten()))
}

pub(super) fn end(k: &Kit, s: impl Into<String>, w: f32) -> El {
    note(k, s).w(w).align(rune::Align::End)
}

/// The width of a change in percentage points and its word.
const CHANGE: f32 = 112.0;

/// The measures of `now` with their targets. With `before`, also its values and the change.
pub(super) fn comparison(
    k: &Kit,
    now: &Balance,
    before: Option<&Balance>,
    reference: &str,
    progress: bool,
) -> El {
    let mut head = vec![note(k, "Measure"), spacer()];
    if before.is_some() {
        head.push(end(k, reference, 66.0));
    }
    head.push(end(
        k,
        if before.is_some() && reference == "Current" {
            "Proposed"
        } else if progress {
            "So far"
        } else {
            "Current"
        },
        66.0,
    ));
    head.push(end(k, "Target", 54.0));
    if before.is_some() {
        head.push(end(k, "Change", CHANGE));
    }
    let mut out = vec![center().children(head), line(k)];
    for Metric {
        key,
        name,
        meaning,
        of,
    } in METRICS
    {
        let t = of(now);
        let mut title_row = vec![text_label(k, name, 13.0).help(meaning)];
        if t.value.is_some_and(|v| v <= t.good) {
            title_row.push(note(k, "✓").color(k.c.success.fg).label("Target met"));
        }
        let mut left = vec![row().items_center().gap(5.0).children(title_row)];
        left.extend(gauge(k, &t, if before.is_some() { 136.0 } else { 194.0 }));
        let mut cells = vec![col().grow(1.0).shrink().min_w(0.0).gap(5.0).children(left)];
        if let Some(b) = before {
            cells.push(end(k, reading(&of(b)), 66.0));
        }
        cells.push(
            text_label(k, reading(&t), 13.0)
                .color(band_color(k, t.band))
                .w(66.0)
                .align(rune::Align::End),
        );
        cells.push(end(k, format!("≤ {}", limit(t.good)), 54.0));
        if let Some(b) = before {
            let (points, word, tone) = difference(k, t.value, of(b).value);
            let unit = if word.is_empty() { "" } else { " pp " };
            cells.push(end(k, format!("{points}{unit}{word}"), CHANGE).color(tone));
        }
        out.push(
            col()
                .key(format!("metric-{key}"))
                .w_full()
                .gap(8.0)
                .children([center().children(cells), line(k)]),
        );
    }
    col().w_full().gap(6.0).children(out)
}

/// The measures of the run at each shield count.
fn shields(k: &Kit, app: &Studio) -> El {
    let mut head = vec![heading_at(k, "Shield counts", 15.0), spacer()];
    let Some(balances) = &app.shield_balances else {
        head.push(
            button(
                k,
                "compare-shields",
                if app.comparing_shields {
                    "Comparing…"
                } else {
                    "Compare 0, 1 and 2 shields"
                },
            )
            .disabled(app.comparing_shields || app.job.is_some())
            .on(|s, _| s.compare_shields()),
        );
        return col().w_full().gap(6.0).children([
            center().children(head),
            note(
                k,
                "The measures above use one shield count. A cup can meet the targets at one count and miss them at another.",
            ),
        ]);
    };
    let cell = |s: String| end(k, s, 84.0);
    let table_line = |name: El, cells: [El; 3], target: String| {
        center().children(
            [name, spacer()]
                .into_iter()
                .chain(cells)
                .chain([end(k, target, 54.0)]),
        )
    };
    let mut out = vec![
        center().children(head),
        table_line(
            note(k, "Measure"),
            ["0 shields", "1 shield", "2 shields"].map(|s| cell(s.into())),
            "Target".into(),
        ),
        line(k),
    ];
    for Metric { name, of, .. } in METRICS {
        let cells = balances.each_ref().map(|b| {
            let t = of(b);
            let met = if t.value.is_some_and(|v| v <= t.good) {
                "✓ "
            } else {
                ""
            };
            cell(format!("{met}{}", reading(&t))).color(band_color(k, t.band))
        });
        let good = of(&balances[0]).good;
        out.push(table_line(
            label(k, name),
            cells,
            format!("≤ {}", limit(good)),
        ));
    }
    out.push(line(k));
    out.push(table_line(
        label(k, "Targets met"),
        balances.each_ref().map(|b| cell(format!("{} of 3", b.met))),
        String::new(),
    ));
    col().key("shield-counts").w_full().gap(6.0).children(out)
}

/// A row that shows or hides what the targets measure.
pub(super) fn target_help(k: &Kit, open: bool) -> El {
    keyed(
        SidebarRow::new("What do the targets measure?")
            .selected(false)
            .depth(0)
            .height(28.0)
            .icon(if open {
                &glyphs::TRIANGLE_DOWN
            } else {
                &glyphs::TRIANGLE_RIGHT
            })
            .on_select(|s: &mut Studio, _| s.toggle_targets())
            .build(k),
        "target-help",
    )
}

/// Tells that the measures leave out the team rules, for a cup with team rules.
pub(super) fn roster_note(k: &Kit, draft: &Draft) -> Option<El> {
    let advanced = draft.advanced.as_ref()?;
    (advanced.roster.is_some() || advanced.selected.is_some()).then(|| {
        note(
            k,
            "The measures compare single Pokémon. No team rule changes a measure.",
        )
        .key("roster-note")
    })
}

/// A medium label at `size` points.
pub(super) fn text_label(k: &Kit, s: impl Into<String>, size: f32) -> El {
    rune::text(s)
        .font(sized(k.ty.small_medium, size, Some(MEDIUM)))
        .color(k.c.text_base)
        .wrap()
}

pub(super) fn target_details(k: &Kit, balance: &Balance) -> El {
    let mut out = Vec::new();
    for Metric {
        name, meaning, of, ..
    } in METRICS
    {
        let t = of(balance);
        let item = [
            center().children([label(k, name), note(k, grade(t.band))]),
            note(
                k,
                if t.value.is_none() {
                    "At least three forms are required."
                } else {
                    meaning
                },
            ),
            note(
                k,
                format!(
                    "Excellent ≤ {}    ·    Good ≤ {}    ·    Needs review > {}",
                    limit(t.excellent),
                    limit(t.good),
                    limit(t.review_above)
                ),
            ),
        ];
        out.push(col().w_full().gap(3.0).children(item));
    }
    col().w_full().gap(8.0).children(out)
}

pub(super) fn rule_changes(
    k: &Kit,
    app: &Studio,
    before: &Draft,
    after: &Draft,
    counts: AppliedTrial,
    met: Option<usize>,
) -> El {
    let added = |a: &[String], b: &[String]| -> Vec<String> {
        b.iter().filter(|x| !a.contains(x)).cloned().collect()
    };
    let names = |ids: Vec<String>| {
        ids.iter()
            .map(|id| super::quick_add::name_of(app, id))
            .collect::<Vec<_>>()
    };
    let line_of = |label: &str, values: Vec<String>| {
        (!values.is_empty()).then(|| {
            row().w_full().gap(8.0).items_start().children([
                note(k, label).w(110.0),
                ts(k, values.join(", "), 13.0, None)
                    .wrap_anywhere()
                    .grow(1.0)
                    .shrink(),
            ])
        })
    };
    let mut forms = Vec::new();
    if before.shadows != after.shadows {
        forms.push(
            if after.shadows {
                "Allow Shadows"
            } else {
                "Ban Shadows"
            }
            .to_owned(),
        );
    }
    if before.megas != after.megas {
        forms.push(
            if after.megas {
                "Allow Megas"
            } else {
                "Ban Megas"
            }
            .to_owned(),
        );
    }
    let mut head = vec![
        text_label(
            k,
            format!(
                "{}{}",
                counts.edits,
                if counts.edits == 1 {
                    " rule change"
                } else {
                    " rule changes"
                }
            ),
            14.0,
        ),
        spacer(),
    ];
    if let Some(met) = met {
        head.push(targets(k, met));
    }
    let mut out = vec![
        center().children(head),
        note(
            k,
            format!(
                "{} to {} forms  ·  {} of {} species stay{}",
                count(counts.original_forms),
                count(counts.forms),
                count(counts.retained_species),
                count(counts.original_species),
                match counts.species - counts.retained_species {
                    0 => String::new(),
                    new => format!("  ·  {new} new"),
                }
            ),
        )
        .key("trial-cost"),
    ];
    out.extend(
        [
            line_of("Forms", forms),
            line_of("Ban", names(added(&before.bans, &after.bans))),
            line_of("Lift ban", names(added(&after.bans, &before.bans))),
            line_of(
                "Exceptions",
                names(added(&before.exceptions, &after.exceptions)),
            ),
            line_of(
                "Remove exceptions",
                names(added(&after.exceptions, &before.exceptions)),
            ),
        ]
        .into_iter()
        .flatten(),
    );
    col().w_full().gap(6.0).children(out)
}

pub(super) fn test_button(k: &Kit, app: &Studio, key: &str, primary: bool) -> El {
    if app.job == Some(Job::Optimize) {
        return button(
            k,
            "stop-search",
            if app.stopping {
                "Stopping…"
            } else {
                "Stop search"
            },
        )
        // The button keeps the focus while the search stops.
        .on(|s, _| s.stop_search());
    }
    button(k, key, "Test changes")
        .variant(if primary {
            ButtonVariant::Submit
        } else {
            ButtonVariant::Neutral
        })
        .size(if primary {
            ControlSize::Large
        } else {
            ControlSize::Regular
        })
        .disabled(app.job.is_some())
        .on(|s, tx| {
            s.optimize();
            focus_on(tx, "stop-search");
        })
}

/// A Pokémon with a measure. A press shows more.
pub(super) fn form_row(
    k: &Kit,
    key: String,
    name: String,
    selected: bool,
    detail: String,
    select: impl Fn(&mut Studio, &mut Tx) + 'static,
) -> El {
    let spoken = format!("{name}, {detail}");
    let children = vec![
        label(k, name).truncate().grow(1.0).shrink(),
        note(k, detail),
        note_at(k, "›", 15.0),
    ];
    let content = center().h(32.0).px(8.0).children(children);
    table_row(k, selected, true, select, None, vec![content])
        .key(key)
        .w_full()
        .radius(6.0)
        .label(spoken)
}

/// A handler that shows the details of the Pokémon `id`.
pub(super) fn inspect(id: &str) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    let id = id.to_owned();
    move |s, _| s.inspect(id.clone())
}

pub(super) fn select_trial(index: Option<usize>) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    move |s, _| s.select_trial(index)
}

pub fn balance(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let report = &run.report;
    let names: HashMap<&str, &str> = report
        .rows
        .iter()
        .map(|r| (r.id.as_str(), r.name.as_str()))
        .collect();
    let name = |id: &str| names.get(id).map_or_else(|| title(id), |n| (*n).to_owned());
    let others = report.rows.len().saturating_sub(1);
    let dominant: Vec<_> = report
        .rows
        .iter()
        .filter(|r| r.hard_wins * 2 > others)
        .collect();
    let base = app.baseline();
    let applied = app.applied_trial.filter(|_| {
        app.job.is_none() && app.previous.is_some() && run.draft.same_results(&inputs(&app.editor))
    });
    let saved = app.current_revision().is_some();
    let shown = |id: &str| app.details && app.inspector.open && app.selected == id;
    let mut out = vec![
        center().children([
            result_text(
                k,
                heading(
                    k,
                    if applied.is_some() {
                        "Draft comparison"
                    } else {
                        "Balance"
                    },
                ),
            )
            .key("balance-title"),
            spacer(),
            targets(k, report.balance.met),
        ]),
        comparison(
            k,
            &report.balance,
            base.map(|b| &b.report.balance),
            if app.pinned.is_some() {
                "Pinned"
            } else {
                "Previous"
            },
            false,
        ),
    ];
    if let Some(warning) = no_team(k, app) {
        out.insert(1, warning);
    }
    if let Some(applied) = applied {
        if app.pinned.is_some() {
            out.push(note(
                k,
                "The scores use your pinned run. The rule changes below use your previous draft.",
            ));
        }
        if let Some(previous) = &app.previous {
            out.push(rule_changes(
                k,
                app,
                &previous.draft,
                &run.draft,
                applied,
                None,
            ));
        }
        out.push(
            center().children([
                button(k, "undo-trial", "Undo")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Large)
                    .disabled(app.saving || app.past.is_empty())
                    .on(|s, _| s.undo()),
                spacer(),
                if saved {
                    result_text(k, label(k, "Saved locally"))
                        .role("status")
                        .key("trial-saved")
                } else {
                    button(k, "save-trial", "Save revision")
                        .variant(ButtonVariant::Submit)
                        .size(ControlSize::Large)
                        .disabled(app.saving)
                        .on(|s, tx| {
                            s.save(false);
                            tx.focus_when_shown("trial-saved", tx.focus_visible());
                        })
                },
            ]),
        );
    }
    if let Some(base) = base {
        out.push(
            note(
                k,
                format!(
                    "Compared with {}  ·  {} → {} forms  ·  pp = percentage points",
                    base.draft.name,
                    count(base.report.rows.len()),
                    count(report.rows.len())
                ),
            )
            .max_lines(2),
        );
        if base.draft.shields != run.draft.shields {
            out.push(
                note(
                    k,
                    format!(
                        "Shields changed from {} to {} per side. This can change the results.",
                        base.draft.shields, run.draft.shields
                    ),
                )
                .color(k.c.warning.fg)
                .max_lines(2),
            );
        }
    }
    out.push(
        center().children([
            note(
                k,
                if report.measured < report.rows.len() {
                    format!(
                        "Experimental  ·  Strongest {} of {} forms  ·  Lower is better.",
                        report.measured,
                        count(report.rows.len())
                    )
                } else {
                    "Experimental  ·  Equal weights  ·  Lower is better.".to_owned()
                },
            )
            .key("measured"),
            spacer(),
            test_button(k, app, "test-balance", false),
        ]),
    );
    out.extend(roster_note(k, &run.draft));
    out.push(target_help(k, app.show_targets));
    if app.show_targets {
        out.push(target_details(k, &report.balance));
    }
    out.push(line(k));
    out.push(shields(k, app));
    out.push(line(k));
    out.push(heading_at(k, "Highest pressure", 15.0));
    if let Some(peak) = report.threats.first() {
        out.push(
            note(
                k,
                format!(
                    "{} has the highest pressure. Pressure rises with wins and hard wins. It falls when more strong opponents can beat the form.",
                    name(&peak.id)
                ),
            )
            .max_lines(3),
        );
    }
    if !dominant.is_empty() {
        let list: Vec<&str> = dominant.iter().take(3).map(|r| r.name.as_str()).collect();
        out.push(
            note(
                k,
                format!(
                    "{} form{} over half the field by a hard win. Check {}.",
                    dominant.len(),
                    if dominant.len() == 1 {
                        " beats"
                    } else {
                        "s beat"
                    },
                    list.join(", ")
                ),
            )
            .color(k.c.warning.fg)
            .max_lines(3),
        );
    }
    out.push(
        note(
            k,
            "Select a form to see the battles that it loses. A counter wins against it and scores at least 45% of the possible points across the measured forms.",
        )
        .max_lines(3),
    );
    for threat in report.threats.iter().take(5) {
        let id = threat.id.clone();
        out.push(form_row(
            k,
            format!("threat-{id}"),
            name(&id),
            shown(&id),
            format!(
                "{} counter{}  ·  {} pressure",
                threat.counters,
                if threat.counters == 1 { "" } else { "s" },
                ratio(threat.pressure, 1.0)
            ),
            move |s, _| s.show_losses(id.clone()),
        ));
    }
    out.push(line(k));
    out.push(heading_at(k, "Variety", 15.0));
    out.push(
        note(
            k,
            format!(
                "The {} measured forms come from {} species. A form with two types counts for both types. This is not a target.",
                count(report.measured),
                count(report.variety.species)
            ),
        )
        .key("variety"),
    );
    out.push(
        center()
            .flex_wrap()
            .gap(14.0)
            .children(report.variety.types.iter().map(|t| {
                row()
                    .items_center()
                    .gap(5.0)
                    .children([type_name(k, &t.name), label(k, count(t.forms))])
            })),
    );
    out.push(line(k));
    out.push(heading_at(k, "Counter cycles", 15.0));
    out.push(center().children([
        note(k, count(report.cycle_count as usize)),
        note(k, "cycles"),
        note(
            k,
            format!(
                " · {} with three hard wins",
                count(report.hard_cycles as usize)
            ),
        ),
    ]));
    out.push(
        note(
            k,
            if report.cycle_exposure.is_none() {
                "Cycle exposure needs at least three forms."
            } else {
                "Cycle exposure uses the weakest win in each cycle and zero for other groups of three. It averages these values across all groups."
            },
        )
        .max_lines(3),
    );
    out.push(note(
        k,
        if report.cycles.is_empty() {
            "This scenario has no counter cycles."
        } else {
            "The examples use the highest-ranked forms, and each form one time. Each arrow points to the loser. Select a matchup to see both ratings. A cycle alone does not establish a balance problem."
        },
    ));
    for (index, cycle) in report.cycles.iter().enumerate() {
        let mut items = vec![note(k, format!("Cycle {}", index + 1))];
        for (i, id) in cycle.ids.iter().enumerate() {
            let opponent = &cycle.ids[(i + 1) % cycle.ids.len()];
            let key = format!("cycle-{index}-{i}");
            let selected = shown(id) && app.opponent == *opponent;
            let words = format!("{}  →  {}", name(id), name(opponent));
            let rating = cycle.ratings[i].to_string();
            let (id, opponent) = (id.clone(), opponent.clone());
            items.push(form_row(k, key, words, selected, rating, move |s, _| {
                s.show_match(id.clone(), opponent.clone())
            }));
        }
        out.push(
            col()
                .key(format!("cycle-{index}"))
                .w_full()
                .gap(3.0)
                .px(10.0)
                .py(8.0)
                .fill(k.c.layer_01)
                .radius(8.0)
                .children(items),
        );
    }
    col()
        .key("balance")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .padding(1.0)
        .children(out)
}
