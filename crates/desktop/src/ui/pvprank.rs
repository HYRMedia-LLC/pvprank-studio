//! The PvPRank tab of the library: public formats, a link preview and the roster summary.

use rune::{El, ScrollSpec, col};
use rune_kit::ButtonVariant;
use rune_kit::shell::SidebarRow;
use studio_formats::{Draft, Filter, PointValue};

use super::*;
use crate::studio::{FormatPreview, ImportKind, Studio};

/// The name of one entry of a PvPRank pool.
fn pool_entry(filter: &Filter) -> String {
    match filter {
        Filter::Type(s)
        | Filter::Form(s)
        | Filter::BaseForm(s)
        | Filter::Species(s)
        | Filter::Family(s)
        | Filter::Tag(s)
        | Filter::Move(s)
        | Filter::MoveType(s) => title(s),
        Filter::Dex([from, to]) => format!("Dex {from} to {to}"),
        Filter::Generation(n) => format!("Generation {n}"),
        Filter::TypeCount(n) => format!("{n} types"),
        Filter::Stage(n) => format!("Stage {n}"),
        Filter::Xl(xl) => if *xl { "XL" } else { "No XL" }.into(),
        Filter::Cost(n) => format!("Cost {n}"),
        Filter::Distance(n) => format!("Buddy distance {n}"),
        Filter::And(_) | Filter::Or(_) | Filter::Not(_) => "Custom filter".into(),
    }
}

/// The entries of a pool: a filter that matches any of them.
fn pool(filter: &Filter) -> Option<String> {
    let Filter::Or(entries) = filter else {
        return None;
    };
    Some(
        entries
            .iter()
            .map(pool_entry)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn points(value: PointValue) -> String {
    plain_number(value.value())
}

/// The roster rules of an imported PvPRank format, one line each. PvPRank pools become a list
/// of base forms, types or tags in the imported draft.
pub fn team_summary(draft: &Draft) -> Vec<String> {
    let Some(team) = draft.advanced.as_ref().and_then(|a| a.roster.as_ref()) else {
        return vec![];
    };
    let shared = if team.no_shared_types {
        "  ·  No shared types"
    } else {
        ""
    };
    let mut lines = vec![format!("One form per Pokédex number{shared}")];
    for limit in &team.limits {
        let name = limit.name.as_deref().unwrap_or("Limit");
        let range = match (limit.min.filter(|m| *m != 0), limit.max) {
            (Some(min), Some(max)) => format!("{min} to {max}"),
            (Some(min), None) => format!("At least {min}"),
            (None, Some(max)) => format!("Maximum {max}"),
            (None, None) => "Any number".into(),
        };
        let pool = pool(&limit.filter).map_or_else(String::new, |p| format!("  ·  {p}"));
        lines.push(format!("{name}   {range}{pool}"));
    }
    for (i, types) in team.factions.iter().enumerate() {
        let name = team
            .faction_names
            .get(i)
            .cloned()
            .unwrap_or_else(|| (i + 1).to_string());
        let types: Vec<String> = types.iter().map(|t| title(t)).collect();
        lines.push(format!("Faction   {name}  ·  {}", types.join(", ")));
    }
    if let Some(budget) = team.budget {
        lines.push(format!(
            "Team budget   {} points  ·  Default cost {}",
            points(budget),
            points(team.floor.unwrap_or_default())
        ));
        for price in &team.points {
            lines.push(format!(
                "Cost {}   {}",
                points(price.cost),
                pool(&price.filter).unwrap_or_else(|| pool_entry(&price.filter))
            ));
        }
    }
    lines
}

fn review(v: &V, preview: &FormatPreview) -> El {
    let k = v.k;
    let draft = &preview.draft;
    let list = |name: &str, entries: &[String]| {
        (!entries.is_empty()).then(|| {
            note(
                k,
                format!(
                    "{name}   {}",
                    entries
                        .iter()
                        .map(|e| title(e))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
            .selectable(true)
            .max_lines(entries.len().max(3))
        })
    };
    let types = if draft.types.is_empty() {
        "All types".to_owned()
    } else {
        draft
            .types
            .iter()
            .map(|t| title(t))
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    let floor = draft
        .advanced
        .as_ref()
        .is_some_and(|a| a.stat_product_floor);
    let mut body = vec![label(k, types)];
    body.extend(list("Excluded types", &draft.excluded_types));
    body.extend(list("Exceptions", &draft.exceptions));
    body.extend(list("Banned", &draft.bans));
    body.push(note(
        k,
        format!(
            "{}  ·  {}",
            if draft.shadows {
                "Shadows allowed"
            } else {
                "No Shadows"
            },
            if draft.megas {
                "Megas allowed"
            } else {
                "No Megas"
            }
        ),
    ));
    body.push(note(
        k,
        if floor {
            "League stat product minimum applies"
        } else {
            "Low stat product allowed"
        },
    ));
    body.push(label(k, "Roster of six"));
    for text in team_summary(draft) {
        let lines = text.chars().count().div_ceil(60) + 1;
        body.push(note(k, text).selectable(true).max_lines(lines));
    }
    col().w_full().grow(1.0).min_h(0.0).gap(12.0).children([
        heading(k, draft.name.clone()).max_lines(2),
        note(
            k,
            format!(
                "{}  ·  {} eligible forms",
                scenario_level(draft, true),
                count(preview.count)
            ),
        ),
        line(k),
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .gap(7.0)
            .children(body),
        center().children([
            button(k, "open-pvprank", "Open local copy")
                .variant(ButtonVariant::Submit)
                .on({
                    let draft = draft.clone();
                    move |s, _| s.open_format(draft.clone(), None)
                }),
            button(k, "back-pvprank", "Back").on(|s, _| s.back_to_formats()),
        ]),
    ])
}

pub fn panel(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    if let Some(preview) = &app.format_preview {
        return review(v, preview);
    }
    let link = input(&app.link, |s| &mut s.link, Studio::link_edited)
        .clear_button()
        .on_action(|s: &mut Studio, _| {
            s.link.replace_text("");
            s.link_edited();
        })
        .placeholder("https://pvprank.win/f/…")
        .disabled(app.exchanging);
    let mut out = vec![
        label(k, "Public format link or slug"),
        center().children([
            keyed(link.build(k), "pvprank-link").grow(1.0),
            button(k, "fetch-pvprank", "Preview")
                .variant(ButtonVariant::Submit)
                .disabled(app.exchanging || app.link.text.trim().is_empty())
                .on(|s, _| s.fetch_format(s.link.text.clone())),
        ]),
        center().children([
            button(
                k,
                "browse-pvprank",
                if app.published.is_some() {
                    "Refresh formats"
                } else {
                    "Browse public formats"
                },
            )
            .disabled(app.exchanging)
            .on(|s, _| s.browse_published()),
            button(k, "import-pvprank", "Import PvPRank JSON")
                .disabled(app.exchanging)
                .on(|s, tx| s.import(ImportKind::Pvprank, tx)),
        ]),
    ];
    match &app.published {
        Some(list) if !app.exchanging && list.is_empty() => {
            out.push(note(k, "No published formats."))
        }
        Some(list) if !app.exchanging => out.push(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .gap(4.0)
                .children(list.iter().map(|p| {
                    keyed(
                        SidebarRow::new(p.name.clone())
                            .selected(false)
                            .depth(0)
                            .subtitle(p.slug.clone())
                            .height(45.0)
                            .detail(format!("{}  ·  Level {}", cap(p.league), p.level_cap))
                            .on_select({
                                let slug = p.slug.clone();
                                move |s: &mut Studio, _| s.fetch_format(slug.clone())
                            })
                            .build(k),
                        format!("published-{}", p.slug),
                    )
                })),
        ),
        _ => {}
    }
    col().w_full().grow(1.0).min_h(0.0).gap(12.0).children(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_formats::{Advanced, TeamRules};

    fn summary(roster: serde_json::Value) -> Vec<String> {
        let roster: TeamRules = serde_json::from_value(roster).unwrap();
        team_summary(&Draft {
            advanced: Some(Advanced {
                roster: Some(roster),
                ..Advanced::default()
            }),
            ..crate::draft::blank()
        })
    }

    #[test]
    fn the_roster_summary_reads_the_typed_rules() {
        let lines = summary(serde_json::json!({
            "noSharedTypes": true,
            "limits": [
                {"name": "Dragons", "min": 1, "max": 2, "filter": {"or": [{"type": "dragon"}, {"tag": "mythical"}]}},
                {"filter": {"type": "steel"}},
                {"name": "Fairies", "min": 1, "filter": {"type": "fairy"}}
            ],
            "factionNames": ["Light"],
            "factions": [["fairy", "psychic"], ["dark"]],
            "budget": 10,
            "points": [{"cost": 2.5, "filter": {"or": [{"baseForm": "medicham"}]}}]
        }));
        assert_eq!(
            lines,
            [
                "One form per Pokédex number  ·  No shared types",
                "Dragons   1 to 2  ·  Dragon, Mythical",
                "Limit   Any number",
                "Fairies   At least 1",
                "Faction   Light  ·  Fairy, Psychic",
                "Faction   2  ·  Dark",
                "Team budget   10 points  ·  Default cost 0",
                "Cost 2.5   Medicham",
            ]
        );
        assert!(lines.iter().all(|l| !l.contains("undefined")));
    }
}
