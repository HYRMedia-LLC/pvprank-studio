//! What a designer changed between two drafts, in words.

use super::words::{capital, thousands};
use super::{Advanced, Draft, Filter, MoveOverride, TeamRules, form_name, snapshot};

/// The names that one line shows. A quick filter can ban more than a hundred forms.
const NAMES: usize = 8;

impl Draft {
    /// Whether both drafts rank the same forms with the same moves. The name, the matchup shields
    /// and the team rules do not change a rank, and neither does the order of a list.
    pub fn ranks_like(&self, other: &Self) -> bool {
        let key = |draft: &Self| {
            let mut draft = draft.clone();
            draft.name.clear();
            draft.shields = 1;
            draft.advanced = Some(Advanced {
                roster: None,
                selected: None,
                ..draft.advanced.unwrap_or_default()
            });
            draft.types.sort();
            draft.excluded_types.sort();
            draft.bans.sort();
            draft.exceptions.sort();
            draft.moves.sort_by(|a, b| a.id.cmp(&b.id));
            draft
        };
        key(self) == key(other)
    }
}

fn list(names: &[String], none: &str) -> String {
    if names.is_empty() {
        return none.into();
    }
    let shown = names[..names.len().min(NAMES)].join(", ");
    match names.len().saturating_sub(NAMES) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// The items of `a` that `b` lacks.
fn without<T: PartialEq + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    a.iter().filter(|x| !b.contains(x)).cloned().collect()
}

fn form(id: &str) -> String {
    let gm = snapshot().ok();
    gm.and_then(|gm| Some(form_name(gm, gm.pokemon_by_id(id)?)))
        .unwrap_or_else(|| capital(id))
}

fn league(cp: i32) -> String {
    match cp {
        10000 => "no CP limit".into(),
        cp => format!("{} CP", thousands(cp)),
    }
}

fn moves(set: &MoveOverride) -> String {
    let ids = std::iter::once(&set.fast).chain(&set.charged);
    ids.map(|id| capital(id)).collect::<Vec<_>>().join(", ")
}

/// One line for each rule that differs between two drafts. The name and the matchup shields are
/// not rules.
pub fn changes(before: &Draft, after: &Draft) -> Vec<String> {
    let mut lines = vec![];
    let mut turned = |rule: &str, before: String, after: String| {
        if before != after {
            lines.push(format!("{rule}: {before} → {after}"));
        }
    };
    turned("League", league(before.cp), league(after.cp));
    let cap = |draft: &Draft| draft.level_cap.to_string();
    turned("Level cap", cap(before), cap(after));
    let types = |types: &[String], none| {
        let mut names: Vec<_> = types.iter().map(|t| capital(t)).collect();
        names.sort();
        if names.is_empty() {
            String::from(none)
        } else {
            names.join(", ")
        }
    };
    turned(
        "Allowed types",
        types(&before.types, "all"),
        types(&after.types, "all"),
    );
    turned(
        "Excluded types",
        types(&before.excluded_types, "none"),
        types(&after.excluded_types, "none"),
    );
    let allowed = |on: bool| String::from(if on { "allowed" } else { "not allowed" });
    turned(
        "Shadow forms",
        allowed(before.shadows),
        allowed(after.shadows),
    );
    turned("Mega forms", allowed(before.megas), allowed(after.megas));
    let default = Advanced::default();
    let old = before.advanced.as_ref().unwrap_or(&default);
    let new = after.advanced.as_ref().unwrap_or(&default);
    let on = |on: bool| String::from(if on { "on" } else { "off" });
    turned(
        "League stat product minimum",
        on(old.stat_product_floor),
        on(new.stat_product_floor),
    );
    turned(
        "Exceptions include Shadow forms",
        on(before.expand_exceptions()),
        on(after.expand_exceptions()),
    );
    let condition = |rule: &Option<Filter>| {
        rule.as_ref()
            .map_or_else(|| "none".into(), Filter::describe)
    };
    turned(
        "Condition",
        condition(&old.eligibility),
        condition(&new.eligibility),
    );

    let mut listed = |rule: &str, names: Vec<String>| {
        if !names.is_empty() {
            lines.push(format!("{rule}: {}", list(&names, "")));
        }
    };
    // A ban on a form also covers its Shadow form. An exception does not.
    let bans = |ids: Vec<String>| ids.into_iter().map(|id| Filter::BaseForm(id).describe());
    listed("Banned", bans(without(&after.bans, &before.bans)).collect());
    listed(
        "Ban removed",
        bans(without(&before.bans, &after.bans)).collect(),
    );
    let forms = |ids: Vec<String>| ids.iter().map(|id| form(id)).collect::<Vec<_>>();
    listed(
        "Exception added",
        forms(without(&after.exceptions, &before.exceptions)),
    );
    listed(
        "Exception removed",
        forms(without(&before.exceptions, &after.exceptions)),
    );
    for set in without(&after.moves, &before.moves) {
        listed(&format!("Moves of {}", form(&set.id)), vec![moves(&set)]);
    }
    for set in &before.moves {
        if !after.moves.iter().any(|m| m.id == set.id) {
            listed(
                &format!("Moves of {}", form(&set.id)),
                vec!["chosen by PvPRank".into()],
            );
        }
    }
    let rules = |team: &Option<TeamRules>| team.as_ref().map_or_else(Vec::new, TeamRules::describe);
    for (team, old, new) in [
        ("Roster", rules(&old.roster), rules(&new.roster)),
        ("Selected team", rules(&old.selected), rules(&new.selected)),
    ] {
        for (what, lines) in [
            ("rule added", without(&new, &old)),
            ("rule removed", without(&old, &new)),
        ] {
            for line in lines {
                listed(&format!("{team} {what}"), vec![line]);
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_changed_rule_reads_as_a_line_with_names() {
        let before = Draft::default();
        let after = Draft {
            name: "Copy".into(),
            shields: 0,
            level_cap: 40,
            types: vec!["psychic".into(), "dark".into()],
            bans: ["gardevoir_shadow", "zorua", "zoroark", "muk_alolan"]
                .map(String::from)
                .into(),
            exceptions: vec!["swalotm".into()],
            shadows: false,
            moves: vec![MoveOverride {
                id: "gardevoir".into(),
                fast: "CHARM".into(),
                charged: vec!["TRIPLE_AXEL".into()],
            }],
            advanced: serde_json::from_value(json!({
                "eligibility": {"not": {"type": "steel"}},
                "roster": {"uniqueDex": true}
            }))
            .unwrap(),
            ..before.clone()
        };
        assert_eq!(
            changes(&before, &after),
            [
                "Level cap: 50 → 40",
                "Allowed types: Dark, Fighting, Psychic → Dark, Psychic",
                "Shadow forms: allowed → not allowed",
                "Condition: none → not Steel",
                "Banned: Gardevoir (Shadow), Muk (Alolan) and its Shadow",
                "Ban removed: Gardevoir and its Shadow",
                "Exception added: Swalot (swalotm)",
                "Moves of Gardevoir: Charm, Triple Axel",
                "Roster rule added: Use each species one time.",
            ]
        );
        let back = changes(&after, &before);
        assert!(back.contains(&"Moves of Gardevoir: chosen by PvPRank".into()));
        assert!(back.contains(&"Roster rule removed: Use each species one time.".into()));
    }

    #[test]
    fn a_long_list_of_bans_gives_a_count() {
        let after = Draft {
            bans: (1..=20).map(|n| format!("form{n}")).collect(),
            ..Draft::default()
        };
        let lines = changes(&Draft::default(), &after);
        assert!(lines[0].ends_with("Form7, Form8 and 12 more"), "{lines:?}");
    }

    #[test]
    fn only_a_rule_that_can_change_a_rank_makes_two_drafts_rank_differently() {
        let draft = Draft::default();
        let mut same = draft.clone();
        same.name = "Copy".into();
        same.shields = 2;
        same.bans.reverse();
        same.advanced = serde_json::from_value(json!({"roster": {"uniqueDex": true}})).unwrap();
        assert!(draft.ranks_like(&same));
        same.bans.pop();
        assert!(!draft.ranks_like(&same));
        let mut other = draft.clone();
        other.advanced = serde_json::from_value(json!({"statProductFloor": true})).unwrap();
        assert!(!draft.ranks_like(&other));
    }
}
