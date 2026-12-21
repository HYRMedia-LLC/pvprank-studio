//! The Optimize tab: the search for rule changes that meet the targets, and its alternatives.

use rune::{El, ScrollSpec, col, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, ControlSize, Kit, SelectAppearance, glyphs};
use studio_optimizer::{Search, Stop};

use super::balance::{
    comparison, rule_changes, select_trial, target_details, targets, test_button, text_label,
};
use super::*;
use crate::draft::inputs;
use crate::studio::{AppliedTrial, Job, Run, Studio};

fn revisited(n: usize) -> String {
    format!(
        "Revisited {n} earlier {}",
        if n == 1 { "choice" } else { "choices" }
    )
}

fn outcome(s: &Search) -> String {
    match s.stop {
        Stop::TargetsMet if s.improved => "Found a change that meets all three targets.".into(),
        Stop::TargetsMet => "All three targets are met. Keep the current rules.".into(),
        Stop::MissingExposure => {
            "Add a third eligible form to test cycle exposure and optimize the cup.".into()
        }
        Stop::NoImprovement => "No more combinations to test with these edits.".into(),
        Stop::SearchLimit => format!(
            "Stopped after {} tests without a better result.",
            s.backtrack_limit
        ),
        Stop::Stopped => "Search stopped. Only completed tests are shown.".into(),
    }
}

fn trial_picker(v: &V, search: &Search, index: usize) -> El {
    let k = v.k;
    let total = search.trials.len();
    let labels: Vec<String> = search
        .trials
        .iter()
        .enumerate()
        .map(|(i, t)| {
            format!(
                "{} · {}{}",
                if i == 0 && search.improved {
                    "Best".to_owned()
                } else {
                    format!("#{}", i + 1)
                },
                t.edits,
                if t.edits == 1 { " edit" } else { " edits" }
            )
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
    .width(158.0);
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

fn disclosure(k: &Kit, key: &str, label: &str, open: bool) -> El {
    keyed(
        SidebarRow::new(label)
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
        key.to_owned(),
    )
}

pub fn optimize(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let suggestions = app.suggestions.as_deref();
    let progress = app.progress.as_ref();
    let stale = run.draft != inputs(&app.editor);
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
        (Some(s), Some(_), Some(i)) => out.push(trial_picker(v, s, i)),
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
    let mut review = Vec::new();
    if let Some(p) = progress {
        review.push(
            text_label(
                k,
                format!(
                    "{} tested  ·  Best so far  ·  {} edit{}",
                    p.tested,
                    p.edits,
                    if p.edits == 1 { "" } else { "s" }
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
        if p.backtracks > 0 {
            review.push(note(k, revisited(p.backtracks)));
        }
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
    if item.is_some() {
        review.push(disclosure(
            k,
            "search-details",
            "Rule experiments",
            app.show_targets,
        ));
    }
    if let Some(s) = suggestions {
        let tested = if s.trials.is_empty() {
            String::new()
        } else {
            format!("{} alternatives tested. ", s.trials.len())
        };
        review.push(
            label(k, format!("{tested}{}", outcome(s)))
                .role("status")
                .key("search-outcome"),
        );
        if s.backtracks > 0 && (item.is_none() || app.show_targets) {
            review.push(label(k, revisited(s.backtracks)).key("revisited"));
        }
    }
    if item.is_none() || app.show_targets {
        let text = if app.stopping {
            "Finishing the current step and keeping completed tests…".to_owned()
        } else if let Some(p) = progress.filter(|p| p.backtracks > 0) {
            format!(
                "Trying other combinations. Studio will stop in {} more tests unless it finds a better result.",
                p.remaining
            )
        } else if testing {
            if progress.is_some() {
                "Testing edits. If progress stalls, Studio will revisit earlier choices.".to_owned()
            } else {
                "Ranking the current draft…".to_owned()
            }
        } else if stale {
            "Test changes ranks your edited cup first. It then searches for rules that meet all three targets.".to_owned()
        } else if item.is_some() {
            "Studio lists the smallest total gap first. It measures each gap above a target as a fraction of that target.".to_owned()
        } else {
            "Lower is better. A rule change can improve one target and worsen another.".to_owned()
        };
        review.push(note(k, text));
    }
    if let Some(t) = item.filter(|_| app.show_targets) {
        review.push(note(k, t.action.clone()).selectable(true).wrap_anywhere());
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
    if !testing && !stale && item.is_none() {
        review.push(disclosure(
            k,
            "target-help",
            "What do the targets measure?",
            app.show_targets,
        ));
    }
    if !testing && !stale && app.show_targets {
        review.push(target_details(k, balance, true));
    }
    out.push(
        col()
            .key(format!("review-{index_key}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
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
                    .on(move |s, _| s.try_trial(i)),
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
