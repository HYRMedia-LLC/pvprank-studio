//! The Balance tab: the three targets, their gauges, and the rule changes of the last run.

use rune::{El, ScrollSpec, col, el, row, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, ControlSize, Kit};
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
fn reading(t: &Target) -> String {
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
struct Metric {
    key: &'static str,
    name: &'static str,
    meaning: &'static str,
    of: fn(&Balance) -> Target,
}

const METRICS: [Metric; 3] = [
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

fn end(k: &Kit, s: impl Into<String>, w: f32) -> El {
    note(k, s).w(w).align(rune::Align::End)
}

pub(super) fn comparison(
    k: &Kit,
    now: &Balance,
    before: Option<&Balance>,
    reference: &str,
    progress: bool,
) -> El {
    let proposed = before.is_some() && reference == "Current";
    let changes = before.is_some() && !proposed;
    let mut head = vec![note(k, "Balance"), spacer()];
    if before.is_some() {
        head.push(end(k, reference, 66.0));
    }
    head.push(end(
        k,
        if proposed {
            "Proposed"
        } else if progress {
            "Best"
        } else {
            "Current"
        },
        66.0,
    ));
    head.push(end(k, "Target", 54.0));
    if changes {
        head.push(end(k, "Change", 82.0));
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
        let old = before.and_then(|b| of(b).value);
        let delta = t.value.zip(old).map(|(v, o)| (v - o) * 100.0);
        let change = match delta {
            None => "N/A".to_owned(),
            Some(0.0) => "No change".to_owned(),
            Some(d) => format!(
                "{}{} pp",
                if d < 0.0 { "↓ " } else { "↑ " },
                if d.abs() < 0.005 {
                    "<0.01".to_owned()
                } else {
                    fixed(d.abs(), 2)
                }
            ),
        };
        let color = match t.band {
            Band::Unavailable => k.c.text_muted,
            Band::NeedsReview => k.c.danger.fg,
            Band::AboveTarget => k.c.warning.fg,
            _ => k.c.success.fg,
        };
        let mut title_row = vec![text_label(k, name, 13.0).help(meaning)];
        if t.value.is_some_and(|v| v <= t.good) {
            title_row.push(note(k, "✓").color(k.c.success.fg).label("Target met"));
        }
        let mut left = vec![row().items_center().gap(5.0).children(title_row)];
        left.extend(gauge(k, &t, if changes { 136.0 } else { 194.0 }));
        let mut cells = vec![col().grow(1.0).shrink().min_w(0.0).gap(5.0).children(left)];
        if let Some(b) = before {
            cells.push(end(k, reading(&of(b)), 66.0));
        }
        cells.push(
            text_label(k, reading(&t), 13.0)
                .color(color)
                .w(66.0)
                .align(rune::Align::End),
        );
        cells.push(end(k, format!("≤ {}", limit(t.good)), 54.0));
        if changes {
            let tone = match delta {
                Some(d) if d < 0.0 => k.c.success.fg,
                Some(d) if d != 0.0 => k.c.warning.fg,
                _ => k.c.text_muted,
            };
            cells.push(end(k, change, 82.0).color(tone));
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

/// A medium label at `size` points.
pub(super) fn text_label(k: &Kit, s: impl Into<String>, size: f32) -> El {
    rune::text(s)
        .font(sized(k.ty.small_medium, size, Some(MEDIUM)))
        .color(k.c.text_base)
        .wrap()
}

pub(super) fn target_details(k: &Kit, balance: &Balance, compact: bool) -> El {
    let mut out = Vec::new();
    if !compact {
        out.push(heading_at(k, "Balance targets", 15.0));
    }
    for Metric {
        name, meaning, of, ..
    } in METRICS
    {
        let t = of(balance);
        let goal = if compact {
            format!("  ·  Goal ≤ {}", limit(t.good))
        } else {
            String::new()
        };
        let mut item = vec![
            center().children([label(k, name), note(k, format!("{}{goal}", grade(t.band)))]),
            note(
                k,
                if t.value.is_none() {
                    "At least three forms are required."
                } else {
                    meaning
                },
            ),
        ];
        if !compact {
            item.push(note(
                k,
                format!(
                    "Excellent ≤ {}    ·    Good ≤ {}    ·    Needs review > {}",
                    limit(t.excellent),
                    limit(t.good),
                    limit(t.review_above)
                ),
            ));
        }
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
    let name = |id: String| {
        app.pokemon
            .iter()
            .find(|p| p.id == id)
            .map_or_else(|| title(&id), |p| p.name.clone())
    };
    let names = |ids: Vec<String>| ids.into_iter().map(name).collect::<Vec<_>>();
    let line_of = |label: &str, values: Vec<String>| {
        (!values.is_empty()).then(|| {
            row().w_full().gap(8.0).items_start().children([
                note(k, label).w(90.0),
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
                "Allow Shadow"
            } else {
                "Ban Shadow"
            }
            .to_owned(),
        );
    }
    if before.megas != after.megas {
        forms.push(
            if after.megas {
                "Allow Mega"
            } else {
                "Ban Mega"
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
                "Keeps {} of {} original species  ·  {} eligible after edits",
                counts.retained_species, counts.original_species, counts.species
            ),
        ),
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
        .disabled(app.stopping)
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
        .on(|s, _| s.optimize())
}

fn list_row(label: String, height: f32, selected: bool, detail: Option<String>) -> SidebarRow {
    let r = SidebarRow::new(label)
        .selected(selected)
        .depth(0)
        .height(height);
    match detail {
        Some(d) => r.detail(d),
        None => r,
    }
}

pub(super) fn row_el(
    k: &Kit,
    key: String,
    r: SidebarRow,
    select: impl Fn(&mut Studio, &mut Tx) + 'static,
) -> El {
    keyed(r.on_select(select).build(k), key)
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
        app.job.is_none() && app.previous.is_some() && run.draft == inputs(&app.editor)
    });
    let saved = app.saved.as_ref().is_some_and(|s| s.draft == run.draft);
    let shown = |id: &str| app.details && app.inspector.open && app.selected == id;
    let mut out = vec![
        center().children([
            heading(
                k,
                if applied.is_some() {
                    "Draft comparison"
                } else {
                    "Balance"
                },
            ),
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
                button(
                    k,
                    "save-trial",
                    if saved {
                        "Saved locally"
                    } else {
                        "Save revision"
                    },
                )
                .variant(ButtonVariant::Submit)
                .size(ControlSize::Large)
                .disabled(app.saving || saved)
                .on(|s, _| s.save(false)),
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
    out.push(target_details(k, &report.balance, false));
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
            "Select a form to inspect its losses. Counters here win against it and score at least 45% of possible points across the measured forms.",
        )
        .max_lines(3),
    );
    for threat in report.threats.iter().take(5) {
        let r = list_row(
            name(&threat.id),
            40.0,
            shown(&threat.id),
            Some(format!("{} counters", threat.counters)),
        )
        .badge(ratio(threat.pressure, 1.0));
        out.push(row_el(
            k,
            format!("threat-{}", threat.id),
            r,
            inspect(&threat.id),
        ));
    }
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
            "Each arrow points to the loser. Select a matchup to see both ratings. A cycle alone does not establish a balance problem."
        },
    ));
    for (index, cycle) in report.cycles.iter().enumerate() {
        let mut items = vec![note(k, format!("Cycle {}", index + 1))];
        for (i, id) in cycle.ids.iter().enumerate() {
            let opponent = &cycle.ids[(i + 1) % cycle.ids.len()];
            let key = format!("cycle-{index}-{i}");
            let selected = shown(id) && app.opponent == *opponent;
            let r = list_row(
                format!("{}  →  {}", name(id), name(opponent)),
                40.0,
                selected,
                Some(cycle.ratings[i].to_string()),
            );
            let (id, opponent) = (id.clone(), opponent.clone());
            items.push(row_el(k, key, r, move |s, _| {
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
        .children(out)
}
