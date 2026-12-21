//! The PvPRank tab of the library: public formats, a link preview and the roster summary.

use rune::{El, ScrollSpec, col};
use rune_kit::ButtonVariant;
use rune_kit::shell::SidebarRow;
use serde_json::Value;
use studio_formats::Draft;

use super::*;
use crate::studio::{FormatPreview, ImportKind, Studio};

/// The roster rules of an imported PvPRank format, one line each. PvPRank pools become a list
/// of base forms, types or tags in the imported draft.
pub fn team_summary(draft: &Draft) -> Vec<String> {
    let advanced = serde_json::to_value(&draft.advanced).unwrap_or(Value::Null);
    let Some(team) = advanced.get("roster").filter(|t| is_roster(t)) else {
        return vec![];
    };
    let names = |entries: &Value| {
        entries
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|item| item.as_object().into_iter().flat_map(|o| o.values()))
            .map(|v| title(v.as_str().unwrap_or_default()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let num = |v: Option<&Value>| {
        v.and_then(Value::as_f64)
            .map_or_else(|| "undefined".into(), plain_number)
    };
    let shared = if team.get("noSharedTypes").and_then(Value::as_bool) == Some(true) {
        "  ·  No shared types"
    } else {
        ""
    };
    let mut lines = vec![format!("One form per Pokédex number{shared}")];
    for limit in team["limits"].as_array().into_iter().flatten() {
        let name = limit["name"].as_str().unwrap_or_default();
        let max = num(limit.get("max"));
        let range = match limit
            .get("min")
            .and_then(Value::as_f64)
            .filter(|m| *m != 0.0)
        {
            Some(min) => format!("{} to {max}", plain_number(min)),
            None => format!("Maximum {max}"),
        };
        let pool = match limit["filter"].get("or") {
            Some(or) => format!("  ·  {}", names(or)),
            None => String::new(),
        };
        lines.push(format!("{name}   {range}{pool}"));
    }
    if let Some(factions) = team.get("factions").and_then(Value::as_array) {
        for (i, types) in factions.iter().enumerate() {
            let name = team
                .get("factionNames")
                .and_then(|n| n.get(i))
                .and_then(Value::as_str)
                .unwrap_or("undefined");
            let types: Vec<String> = types
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| title(t.as_str().unwrap_or_default()))
                .collect();
            lines.push(format!("Faction   {name}  ·  {}", types.join(", ")));
        }
    }
    if team.get("budget").is_some() {
        lines.push(format!(
            "Team budget   {} points  ·  Default cost {}",
            num(team.get("budget")),
            num(team.get("floor"))
        ));
        for price in team
            .get("points")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            lines.push(format!(
                "Cost {}   {}",
                num(price.get("cost")),
                names(&price["filter"]["or"])
            ));
        }
    }
    lines
}

/// The roster shape the summary reads. Other keys are allowed.
fn is_roster(t: &Value) -> bool {
    let opt = |key: &str, ok: &dyn Fn(&Value) -> bool| t.get(key).is_none_or(ok);
    let strings = |v: &Value| v.as_array().is_some_and(|a| a.iter().all(Value::is_string));
    let pool = |v: &Value| {
        v.as_array().is_some_and(|a| {
            a.iter().all(|r| {
                r.as_object()
                    .is_some_and(|o| o.values().all(Value::is_string))
            })
        })
    };
    let limit = |l: &Value| {
        l.get("name").is_some_and(Value::is_string)
            && l.get("min").is_none_or(Value::is_number)
            && l.get("max").is_some_and(Value::is_number)
            && l.get("filter")
                .is_some_and(|f| f.is_object() && f.get("or").is_none_or(pool))
    };
    let point = |p: &Value| {
        p.get("filter")
            .is_some_and(|f| f.get("or").is_some_and(pool))
            && p.get("cost").is_some_and(Value::is_number)
    };
    t.is_object()
        && opt("noSharedTypes", &Value::is_boolean)
        && opt("factionNames", &strings)
        && opt("factions", &|v| {
            v.as_array().is_some_and(|a| a.iter().all(strings))
        })
        && t.get("limits")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().all(limit))
        && opt("budget", &Value::is_number)
        && opt("floor", &Value::is_number)
        && opt("points", &|v| {
            v.as_array().is_some_and(|a| a.iter().all(point))
        })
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
        let lines = text.encode_utf16().count().div_ceil(60) + 1;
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
