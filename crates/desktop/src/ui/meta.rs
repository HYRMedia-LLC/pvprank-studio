//! The Meta tab: the simulated field over the rounds of the forecast.

use rune::{Color, El, ScrollSpec, col, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, ControlSize};
use studio_analysis::State as Forecast;

use super::balance::{inspect, row_el};
use super::*;
use crate::studio::Run;

pub fn meta(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let forecast = &run.report.forecast;
    let rows = &run.report.rows;
    let rounds = &forecast.rounds;
    let last = rounds.len().saturating_sub(1);
    let round = last.min(app.round);
    let field = &rounds[round];
    let previous = &rounds[round.saturating_sub(1)];
    let mut top: Vec<(usize, f64, f64)> = (0..rows.len())
        .map(|i| (i, field[i], previous[i]))
        .collect();
    top.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    top.truncate(20);
    let stable = forecast.state == Forecast::Stable;
    let result = match forecast.state {
        Forecast::Stable => format!("Stable after {last} rounds"),
        Forecast::Repeating => {
            format!(
                "Repeats every {} rounds",
                forecast
                    .period
                    .map_or_else(|| "null".into(), |p| p.to_string())
            )
        }
        Forecast::Unresolved => format!("Unresolved after {last} rounds"),
    };
    let nav = |key: &str, label: &str, disabled: bool, to: usize| {
        button(k, key, label)
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Large)
            .disabled(disabled)
            .on(move |s, _| s.round = to)
    };
    let tone: Color = if stable {
        k.c.success.fg
    } else {
        k.c.warning.fg
    };
    col().key("forecast").w_full().grow(1.0).min_h(0.0).gap(12.0).children([
        center().children([heading(k, "Simulated meta"), spacer(), label(k, result).color(tone)]),
        note(
            k,
            "Round 0 gives each form equal weight. Each round shifts half the field toward forms that win against the previous field. The percentages are model weights. They do not measure tournament usage.",
        ),
        center().children([
            label(k, format!("Round {round} of {last}")),
            spacer(),
            nav("first", "Start", round == 0, 0),
            nav("back", "Previous", round == 0, round.saturating_sub(1)),
            nav("forward", "Next", round == last, round + 1),
            nav("last", "Last", round == last, last),
        ]),
        note(k, "Top forms by weight  ·  Previous and selected round"),
        col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).gap(4.0).children(top.into_iter().map(
            |(i, weight, before)| {
                let r = &rows[i];
                let item = SidebarRow::new(r.name.clone())
                    .selected(app.details && app.inspector.open && app.selected == r.id)
                    .depth(0)
                    .height(40.0)
                    .detail(format!("{}%  →  {}%", fixed(100.0 * before, 2), fixed(100.0 * weight, 2)));
                row_el(k, format!("meta-{}", r.id), item, inspect(&r.id))
            },
        )),
    ])
}
