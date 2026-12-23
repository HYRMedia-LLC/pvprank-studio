use serde_json::{Value, json};
use studio_formats::{Draft, check_roster, eligible, explain, export_pvpoke};

fn rules(advanced: Value) -> Draft {
    Draft {
        advanced: Some(serde_json::from_value(advanced).unwrap()),
        ..Draft::default()
    }
}

#[test]
fn original_drafts_keep_their_serialized_shape() {
    let original = serde_json::to_value(Draft::default()).unwrap();
    assert!(original.get("levelCap").is_none());
    assert!(original.get("advanced").is_none());
    assert_eq!(
        serde_json::from_value::<Draft>(original).unwrap().level_cap,
        50
    );
}

#[test]
fn nested_regional_rules_and_exact_exceptions_respect_availability() {
    let mut draft = rules(json!({"eligibility":{"and":[
        {"species":"rattata"},
        {"or":[{"tag":"alolan"},{"tag":"galarian"}]},
        {"not":{"tag":"shadow"}}
    ]}}));
    draft.exceptions = vec!["gardevoir_shadow".into(), "ditto".into()];
    assert_eq!(
        eligible(&draft).unwrap(),
        ["gardevoir_shadow", "rattata_alolan"]
    );
    for (id, allowed, reason) in [
        ("rattata_alolan", true, "permits"),
        ("Alolan Rattata Shadow", false, "group: Shadow"),
        ("gardevoir", false, "ban"),
        ("gardevoir_shadow", true, "exception"),
        ("ditto", false, "unavailable"),
    ] {
        let explanation = explain(&draft, id).unwrap();
        assert_eq!(explanation.eligible, allowed, "{explanation:?}");
        assert!(
            explanation.reasons.join(" ").contains(reason),
            "{explanation:?}"
        );
    }
    assert!(explain(&draft, "gardevoir_xl").is_err());
}

#[test]
fn move_family_investment_and_origin_filters_match_the_default_build() {
    let mut draft = rules(json!({"eligibility":{"and":[
        {"family":"meditite"},{"generation":3},{"dex":[308,308]},{"stage":3},
        {"typeCount":2},{"type":"fighting"},{"type":"psychic"},{"move":"COUNTER"},
        {"moveType":"ice"},{"distance":3},{"cost":50000},{"xl":true},
        {"not":{"tag":"shadow"}}
    ]}}));
    assert_eq!(eligible(&draft).unwrap(), ["medicham"]);
    draft.level_cap = 40;
    assert!(eligible(&draft).unwrap().is_empty());
    draft.level_cap = 10;
    draft.exceptions.push("larvesta".into());
    let reason = explain(&draft, "larvesta").unwrap();
    assert!(!reason.eligible);
    assert!(reason.reasons.join(" ").contains("minimum level"));
}

fn six() -> [String; 6] {
    [
        "umbreon", "malamar", "murkrow", "hypno", "machamp", "medicham",
    ]
    .map(String::from)
}

#[test]
fn willpower_example_explains_the_missing_type_in_the_selected_three() {
    let draft = rules(json!({
        "eligibility": {"not": {"tag": "legendary"}},
        "roster": {
            "budget": 6,
            "points": [{"filter": {"type": "dark"}, "cost": 2}],
            "limits": [{"filter": {"tag": "shadow"}, "max": 1}]
        },
        "selected": {"limits": [{"filter": {"type": "psychic"}, "min": 1}]}
    }));
    let roster = [
        "murkrow_shadow",
        "murkrow",
        "annihilape",
        "metang",
        "morpeko_full_belly",
        "deoxys_defense",
    ]
    .map(String::from);
    let result = check_roster(&draft, &roster, &roster[..3]).unwrap();
    assert!(!result.legal);
    assert_eq!(result.points, 6.0);
    assert_eq!(
        result.violations,
        [
            "The selected team must include at least 1 Psychic-type Pokémon. No matches among Murkrow (Shadow), Murkrow, Annihilape."
        ]
    );

    let corrected = ["murkrow_shadow", "murkrow", "metang"].map(String::from);
    let result = check_roster(&draft, &roster, &corrected).unwrap();
    assert!(result.legal, "{result:?}");
    assert_eq!(result.points, 6.0);
    assert!(result.violations.is_empty());
}

#[test]
fn points_use_first_match_and_selected_rules_only_apply_to_the_pick() {
    let mut draft = rules(json!({
        "roster":{"budget":5,"points":[
            {"filter":{"form":"umbreon"},"cost":1},
            {"filter":{"type":"dark"},"cost":2}
        ],"factions":[["dark"],["dark","fighting","psychic"]]},
        "selected":{"limits":[{"filter":{"type":"dark"},"max":1},{"filter":{"type":"fighting"},"min":1}]}
    }));
    let roster = six();
    for pick in [&roster[..0], &roster[3..]] {
        let result = check_roster(&draft, &roster, pick).unwrap();
        assert!(result.legal, "{result:?}");
        assert_eq!(result.points, 5.0);
    }
    let result = check_roster(&draft, &roster, &roster[..3]).unwrap();
    assert!(!result.legal);
    assert_eq!(result.violations.len(), 2);
    assert_eq!(
        result.violations[0],
        "The selected team must include at most 1 Dark-type Pokémon. Found 3 (Umbreon, Malamar, Murkrow)."
    );
    assert!(result.violations[1].contains("at least 1 Fighting-type Pokémon"));
    draft
        .advanced
        .as_mut()
        .unwrap()
        .roster
        .as_mut()
        .unwrap()
        .points
        .reverse();
    let result = check_roster(&draft, &roster, &[]).unwrap();
    assert!(!result.legal);
    assert_eq!(result.points, 6.0);
    assert!(result.violations[0].contains("budget"));
    let warning = export_pvpoke(&draft).unwrap_err();
    assert!(warning.contains("team rules, ") && warning.contains("selected three"));
}

#[test]
fn a_bad_selection_does_not_hide_roster_points_or_violations() {
    let mut draft: Draft =
        serde_json::from_str(include_str!("../../../examples/roster.json")).unwrap();
    let roster = six();
    let missing = ["hypno", "machamp", "missing"].map(String::from);
    let duplicate = ["hypno", "hypno", "machamp"].map(String::from);
    for selected in [&missing[..], &duplicate, &roster[..2]] {
        let check = check_roster(&draft, &roster, selected).unwrap();
        assert!(!check.legal);
        assert_eq!(check.points, 6.0);
        assert_eq!(check.violations.len(), 1);
    }
    draft
        .advanced
        .as_mut()
        .unwrap()
        .roster
        .as_mut()
        .unwrap()
        .budget = Some(5.0.try_into().unwrap());
    let check = check_roster(&draft, &roster, &missing).unwrap();
    assert_eq!(check.points, 6.0);
    assert!(check.violations.iter().any(|v| v.contains("budget")));
    assert!(check.violations.iter().any(|v| v.contains("missing")));
}

#[test]
fn six_eligible_forms_can_break_faction_and_shared_type_rules() {
    let draft = rules(
        json!({"roster":{"factions":[["dark","psychic"],["fighting"]],"noSharedTypes":true}}),
    );
    let roster = six();
    assert!(check_roster(&Draft::default(), &roster, &[]).unwrap().legal);
    let result = check_roster(&draft, &roster, &[]).unwrap();
    assert!(!result.legal);
    assert!(
        result
            .violations
            .iter()
            .any(|s| s.contains("Umbreon and Malamar share the dark type"))
    );
    assert!(
        result
            .violations
            .iter()
            .any(|s| s.contains("one faction") && s.contains("Machamp"))
    );
}

#[test]
fn invalid_teams_are_not_legal_without_custom_restrictions() {
    let draft = Draft::default();
    let roster = six();
    for pick in [
        vec!["malamar"; 3],
        vec!["malamar", "hypno", "gardevoir"],
        vec!["hypno"],
    ] {
        assert!(
            !check_roster(
                &draft,
                &roster,
                &pick.into_iter().map(String::from).collect::<Vec<_>>()
            )
            .unwrap()
            .legal
        );
    }
    assert!(!check_roster(&draft, &roster[..5], &[]).unwrap().legal);
    let mut wrong = roster;
    for id in ["malamar", "gardevoir", "unknown"] {
        wrong[0] = id.into();
        assert!(!check_roster(&draft, &wrong, &[]).unwrap().legal);
    }
}

#[test]
fn unknown_or_ambiguous_rules_fail_before_ranking() {
    for invalid in [
        json!({"eligibility":{"or":[]}}),
        json!({"eligibility":{"form":"not_real"}}),
        json!({"eligibility":{"move":"UNKNOWN_MOVE"}}),
        json!({"eligibility":{"tag":"not_real"}}),
        json!({"eligibility":{"dex":[20,3]}}),
        json!({"roster":{"factions":[["none"]]}}),
        json!({"roster":{"points":[{"filter":{"type":"bad"},"cost":1}]}}),
        json!({"selected":{"limits":[{"filter":{"type":"dark"},"max":4}]}}),
    ] {
        assert!(eligible(&rules(invalid)).is_err());
    }
    for invalid in [
        json!({"eligibility":{"unknown":[]}}),
        json!({"eligibility":{"type":"dark","tag":"shadow"}}),
        json!({"roster":{"budget":1,"extra":true}}),
        json!({"roster":{"points":[{"filter":{"type":"dark"},"cost":-1}]}}),
    ] {
        assert!(serde_json::from_value::<studio_formats::Advanced>(invalid).is_err());
    }
}

#[test]
fn a_roster_check_reads_names_and_gives_the_cost_of_each_member() {
    let draft = rules(
        json!({"roster": {"uniqueDex": true, "budget": 7, "floor": 1,
        "points": [{"filter": {"baseForm": "machamp"}, "cost": 3}]}}),
    );
    let names = [
        "Umbreon",
        "Malamar",
        "murkrow",
        "Hypno",
        "Shadow Machamp",
        "Medicham",
    ];
    let result = check_roster(&draft, &names.map(String::from), &[]).unwrap();
    assert!(!result.legal);
    assert_eq!(result.points, 8.0);
    assert_eq!(result.members[4].id, "machamp_shadow");
    assert_eq!(result.members[4].points, 3.0);
    assert_eq!(
        result.violations,
        ["The roster costs 8 points. The budget is 7."]
    );
    let names = [
        "Umbreon", "Malamar", "murkrow", "Hypno", "Machanp", "Medicham",
    ];
    let result = check_roster(&draft, &names.map(String::from), &[]).unwrap();
    assert!(result.violations[0].contains("Machamp"), "{result:?}");
}

#[test]
fn an_explanation_warns_about_a_form_that_a_player_cannot_have() {
    let draft = Draft {
        cp: 500,
        types: vec![],
        ..Draft::default()
    };
    let explanation = explain(&draft, "Kubfu").unwrap();
    assert!(explanation.eligible);
    assert!(
        explanation.reasons.join(" ").contains("lowest level is 15"),
        "{explanation:?}"
    );
}

#[test]
fn an_empty_or_a_double_entry_does_not_change_the_size_of_a_team() {
    let draft = Draft::default();
    let check = |roster: &str, selected: &str| {
        let list = |text: &str| -> Vec<String> { text.split(',').map(String::from).collect() };
        check_roster(&draft, &list(roster), &list(selected)).unwrap()
    };
    let six = "medicham,machamp,sableye,umbreon,drapion,malamar";
    for (roster, selected, violations) in [
        (six, "", 0),
        ("medicham,machamp,sableye,umbreon,drapion,malamar,", "", 0),
        ("medicham,machamp,sableye,umbreon,drapion,", "", 1),
        (
            "medicham,machamp,sableye,umbreon,drapion;mandibuzz,malamar",
            "",
            1,
        ),
        (six, "medicham,machamp,", 1),
        (six, "medicham,machamp,sableye", 0),
    ] {
        let result = check(roster, selected);
        assert_eq!(result.violations.len(), violations, "{roster}: {result:?}");
        assert_eq!(result.legal, violations == 0);
    }
}
