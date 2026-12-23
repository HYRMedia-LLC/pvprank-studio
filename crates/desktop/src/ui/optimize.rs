//! The Optimize tab: the search for rule changes that meet the targets, and its alternatives.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::{ButtonVariant, ControlSize, Kit, SelectAppearance, Switch};
use studio_analysis::Balance;
use studio_optimizer::{MAX_EDITS, Options, Search, Stop, Trial};

use super::balance::{
    METRICS, comparison, difference, end, no_team, reading, roster_note, rule_changes,
    select_trial, target_details, target_help, targets, test_button, text_label,
};
use super::*;
use crate::draft::inputs;
use crate::studio::{AppliedTrial, Job, Run, Studio};

fn outcome(s: &Search) -> String {
    match s.stop {
        Stop::TargetsMet if s.improved => "Found a change that meets all three targets.".into(),
        Stop::TargetsMet => "All three targets are met. Keep the current rules.".into(),
        Stop::NoRoster => "No test ran, because the cup has no legal team.".into(),
        Stop::NoImprovement if s.improved => {
            "No more combinations to test. The first one gives the most for its number of edits."
                .into()
        }
        Stop::NoImprovement => {
            "No more combinations to test, and none is worth the change. Keep the current rules."
                .into()
        }
        Stop::EditLimit if s.improved => format!(
            "No result with up to {} edit{} meets all three targets. The first one gives the most for its number of edits.",
            s.edit_limit,
            plural(s.edit_limit)
        ),
        Stop::EditLimit => format!(
            "No result with up to {} edit{} is worth the change. Keep the current rules.",
            s.edit_limit,
            plural(s.edit_limit)
        ),
        Stop::Stopped => "Search stopped. Only completed tests are shown.".into(),
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// The name of alternative `index`. Only a result that meets more targets is the best one.
fn trial_name(search: &Search, index: usize, current: &Balance) -> String {
    if index > 0 || !search.improved {
        format!("#{}", index + 1)
    } else if search.trials[0].balance.met > current.met {
        "Best".into()
    } else {
        "Smaller gap".into()
    }
}

fn trial_picker(v: &V, search: &Search, index: usize, current: &Balance) -> El {
    let k = v.k;
    let total = search.trials.len();
    let labels: Vec<String> = search
        .trials
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let name = trial_name(search, i, current);
            format!("{name} · {} edit{}", t.edits, plural(t.edits))
        })
        .collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let choices = labels.clone();
    let pick = select(
        v,
        "trial-select",
        &refs,
        Some(&labels[index]),
        move |s, chosen, _| {
            if let Some(i) = choices.iter().position(|l| l == chosen) {
                s.select_trial(Some(i));
            }
        },
    )
    .appearance(SelectAppearance::Field)
    .label("Alternative")
    .width(190.0);
    center().children([
        keyed(build_select(v, pick), "trial-select"),
        spacer(),
        button(k, "trial-prev", "Previous")
            .disabled(index == 0)
            .on(select_trial(Some(index.saturating_sub(1)))),
        note(k, format!("{} / {total}", index + 1)),
        button(k, "trial-next", "Next")
            .disabled(index + 1 >= total)
            .on(select_trial(Some(index + 1))),
    ])
}

/// What each edit adds to the proposal.
fn edit_effects(k: &Kit, trial: &Trial) -> El {
    let mut head = vec![note(k, "Edit"), spacer()];
    head.extend(METRICS.map(|m| end(k, m.name, 92.0)));
    let mut out = vec![
        text_label(k, "Effect of each edit", 14.0),
        note(
            k,
            "Percentage points that the proposal gains or loses with this edit, if you keep the other edits. Minus is better.",
        ),
        center().children(head),
        line(k),
    ];
    for change in &trial.changes {
        let mut cells = vec![
            ts(k, change.action.clone(), 13.0, None)
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        ];
        cells.extend(METRICS.map(|m| {
            let [with, without] = [&trial.balance, &change.without].map(|b| (m.of)(b).value);
            let (points, _, tone) = difference(k, with, without);
            end(k, points, 92.0).color(tone)
        }));
        out.push(center().children(cells));
    }
    col().key("edit-effects").w_full().gap(6.0).children(out)
}

/// Every alternative beside the current rules.
fn alternatives(k: &Kit, search: &Search, index: usize, current: &Balance) -> El {
    let cells = |name: El, edits: String, forms: String, balance: Option<&Balance>| {
        let measure =
            |i: usize| balance.map_or(METRICS[i].name.into(), |b| reading(&(METRICS[i].of)(b)));
        [
            name.grow(1.0).shrink().min_w(0.0),
            end(k, edits, 34.0),
            end(k, forms, 40.0),
            end(
                k,
                balance.map_or("Targets".into(), |b| format!("{} of 3", b.met)),
                48.0,
            ),
            end(k, measure(0), 62.0),
            end(k, measure(1), 82.0),
            end(k, measure(2), 90.0),
        ]
    };
    let table_line = || row().w_full().items_center().gap(6.0).px(6.0);
    let mut out = vec![
        text_label(k, "Alternatives", 14.0),
        table_line().children(cells(
            note(k, "Result"),
            "Edits".into(),
            "Forms".into(),
            None,
        )),
        line(k),
        table_line().h(26.0).children(cells(
            label(k, "Current rules"),
            "0".into(),
            count(search.original_forms),
            Some(current),
        )),
    ];
    for (i, t) in search.trials.iter().enumerate() {
        out.push(
            table_row(
                k,
                i == index,
                true,
                select_trial(Some(i)),
                None,
                cells(
                    label(k, trial_name(search, i, current)),
                    t.edits.to_string(),
                    count(t.forms),
                    Some(&t.balance),
                )
                .into(),
            )
            .key(format!("alternative-{i}"))
            .w_full()
            .items_center()
            .gap(6.0)
            .px(6.0)
            .h(26.0)
            .radius(6.0)
            .label(format!("Show alternative {}", i + 1)),
        );
    }
    col().key("alternatives").w_full().gap(4.0).children(out)
}

/// What the designer lets the search do.
fn search_options(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let options = &app.search_options;
    let labels: Vec<String> = (1..=MAX_EDITS).map(|n| n.to_string()).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let current = options.max_edits.to_string();
    let base = options.clone();
    let edits = select(
        v,
        "max-edits",
        &refs,
        Some(&current),
        move |s, chosen, _| {
            if let Ok(max_edits) = chosen.parse() {
                s.set_search_options(Options {
                    max_edits,
                    ..base.clone()
                });
            }
        },
    )
    .appearance(SelectAppearance::Field)
    .label("Maximum number of edits")
    .width(76.0);
    let mut out = vec![
        heading_at(k, "Search options", 15.0),
        center().children([
            label(k, "Maximum number of edits"),
            spacer(),
            keyed(build_select(v, edits), "max-edits"),
        ]),
    ];
    if run.draft.shadows {
        let next = Options {
            keep_shadows: !options.keep_shadows,
            ..options.clone()
        };
        out.push(
            center().children([
                label(k, "Keep Shadow forms"),
                note(k, "The search can still ban one Shadow form."),
                spacer(),
                keyed(
                    Switch::new(options.keep_shadows)
                        .control_size(ControlSize::Mini)
                        .on_toggle(move |s: &mut Studio| s.set_search_options(next.clone()))
                        .build(k),
                    "keep-shadows",
                )
                .label("Keep Shadow forms"),
            ]),
        );
    }
    let names = input(
        &app.never_ban,
        |s| &mut s.never_ban,
        Studio::never_ban_typed,
    )
    .placeholder("Pokémon names, with commas between them")
    .on_submit(|s: &mut Studio, _| s.add_never_ban())
    .label("Never ban");
    out.push(
        center().children([
            label(k, "Never ban"),
            keyed(names.build(k), "never-ban").grow(1.0),
            button(k, "never-ban-add", "Add")
                .disabled(app.never_ban.text.trim().is_empty())
                .on(|s, _| s.add_never_ban()),
        ]),
    );
    if !app.never_ban_error.is_empty() {
        out.push(
            note(k, app.never_ban_error.clone())
                .color(k.c.danger.fg)
                .role("alert")
                .key("never-ban-error"),
        );
    }
    if !options.never_ban.is_empty() {
        let kept = options.never_ban.iter().map(|id| {
            let name = super::quick_add::name_of(app, id);
            let mut next = options.clone();
            next.never_ban.retain(|other| other != id);
            button(k, &format!("never-ban-remove-{id}"), format!("{name}  ×"))
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Small)
                .on(move |s, _| s.set_search_options(next.clone()))
                .label(format!("Let the search ban {name}"))
        });
        out.push(row().w_full().gap(6.0).flex_wrap().children(kept));
        out.push(note(
            k,
            "A Pokémon here also keeps its own Shadow form, unless the search bans all Shadow forms.",
        ));
    }
    col().key("search-options").w_full().gap(8.0).children(out)
}

pub fn optimize(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let suggestions = app.suggestions.as_deref();
    let progress = app.progress.as_ref();
    let stale = !run.draft.same_results(&inputs(&app.editor));
    let current = &run.report.balance;
    let item = app.trial();
    let testing = app.job == Some(Job::Optimize);
    let balance = item
        .map(|t| &t.balance)
        .or(progress.map(|p| &p.balance))
        .unwrap_or(current);
    let index_key = app.trial_index.map_or(-1, |i| i as i64);
    let mut out = Vec::new();
    match (suggestions, item, app.trial_index) {
        (Some(s), Some(_), Some(i)) => out.push(trial_picker(v, s, i, current)),
        _ => {
            let mut head = vec![
                heading(
                    k,
                    if testing {
                        "Rule experiments"
                    } else {
                        "Balance targets"
                    },
                ),
                spacer(),
            ];
            if !stale || progress.is_some() {
                head.push(targets(k, balance.met));
            }
            out.push(center().children(head));
        }
    }
    out.extend(no_team(k, app));
    let mut review = Vec::new();
    if let Some(p) = progress {
        review.push(
            text_label(
                k,
                format!(
                    "{} tested  ·  Smallest gap so far  ·  {} edit{}",
                    count(p.tested),
                    p.edits,
                    plural(p.edits)
                ),
                13.0,
            )
            .role("status")
            .key(if p.tested > 0 {
                "search-progress"
            } else {
                "search-start"
            }),
        );
    }
    if !stale || progress.is_some() {
        review.push(comparison(
            k,
            balance,
            item.map(|_| current),
            "Current",
            progress.is_some(),
        ));
    }
    if let (Some(s), Some(t)) = (suggestions, item) {
        let counts = AppliedTrial {
            edits: t.edits,
            retained_species: t.retained_species,
            original_species: s.original_species,
            species: t.species,
            forms: t.forms,
            original_forms: s.original_forms,
        };
        review.push(rule_changes(
            k,
            app,
            &run.draft,
            &t.draft,
            counts,
            Some(balance.met),
        ));
    }
    if let Some(s) = suggestions {
        let tested = if s.tested == 0 {
            String::new()
        } else {
            format!("{} alternatives tested. ", count(s.tested))
        };
        review.push(
            result_text(k, label(k, format!("{tested}{}", outcome(s))))
                .role("status")
                .key("search-outcome"),
        );
    }
    let text = if app.stopping {
        "Finishing the current step and keeping completed tests…"
    } else if testing && progress.is_some() {
        "Testing combinations with one more edit at each step."
    } else if testing {
        "Ranking the current draft…"
    } else if stale {
        "Test changes ranks your edited cup first. It then searches for rules that meet all three targets."
    } else if item.is_some() && suggestions.is_some_and(|s| s.improved) {
        "The gap is how far the measures are above their targets. Each other result has the smallest gap for its number of edits. Studio never lifts your bans or turns Shadow or Mega on."
    } else if item.is_some() {
        "Each result makes the gap to the targets a little smaller, but not enough for its number of edits."
    } else {
        "Lower is better. A rule change can improve one measure and make another worse."
    };
    review.push(note(k, text));
    review.extend(roster_note(k, &run.draft));
    if let (Some(s), Some(t), Some(i)) = (suggestions, item, app.trial_index) {
        if t.edits > 1 {
            review.push(edit_effects(k, t));
        }
        review.push(alternatives(k, s, i, current));
    }
    if item.is_none() && !testing {
        review.push(search_options(v, run));
    }
    if item.is_none() && !testing {
        let mut actions = Vec::new();
        if suggestions.is_some_and(|s| !s.trials.is_empty()) {
            actions.push(
                button(k, "view-results", "View results")
                    .variant(ButtonVariant::Outline)
                    .on(select_trial(Some(0))),
            );
        }
        actions.push(spacer());
        actions.push(test_button(k, app, "optimize", true));
        review.push(center().children(actions));
    }
    if !testing && !stale {
        review.push(target_help(k, app.show_targets));
        if app.show_targets {
            review.push(target_details(k, balance));
        }
    }
    out.push(
        col()
            .key(format!("review-{index_key}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            // The scroll area cuts a border at its edge.
            .padding(1.0)
            .gap(10.0)
            .children(review),
    );
    if item.is_some() || testing {
        let mut actions = Vec::new();
        if item.is_some() {
            actions.push(
                button(k, "back-targets", "Back to targets")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Large)
                    .on(select_trial(None)),
            );
        }
        actions.push(spacer());
        actions.push(test_button(k, app, "optimize", false));
        if let (Some(_), Some(i)) = (item, app.trial_index) {
            actions.push(
                button(k, &format!("try-{i}"), "Try & rank")
                    .variant(ButtonVariant::Submit)
                    .size(ControlSize::Large)
                    .disabled(app.job.is_some() || stale)
                    .on(move |s, tx| {
                        s.try_trial(i);
                        focus_on(tx, "balance-title");
                    }),
            );
        }
        out.push(center().children(actions));
    }
    col()
        .key("experiments")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .children(out)
}
