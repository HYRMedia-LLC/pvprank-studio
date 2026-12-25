mod support;

use serde_json::{Value, json};
use studio_formats::{
    Draft, check_roster, eligible, explain, export_pvpoke, import_pvprank, prepare_pvprank,
};

const FORMAT: &str = include_str!("../../../examples/pvprank.json");

fn rules() -> Value {
    serde_json::from_str::<Value>(FORMAT).unwrap()["rules"].take()
}

fn import(value: Value) -> Draft {
    import_pvprank(&value.to_string()).unwrap()
}

#[test]
fn duplicate_league_is_rejected_before_import() {
    let ambiguous = FORMAT.replacen(r#""league":"#, r#""league": 2500, "league":"#, 1);
    assert!(
        import_pvprank(&ambiguous)
            .unwrap_err()
            .contains("duplicate field")
    );
}

#[test]
fn format_rules_and_ranking_set_metadata_import_the_same_rules() {
    let draft = import_pvprank(FORMAT).unwrap();
    assert_eq!(
        draft,
        import(json!({"formatName":"Nightfall Cup","rules":rules(),"scores":[1,2]}))
    );
    let raw = import(rules());
    assert_eq!(
        draft,
        Draft {
            name: draft.name.clone(),
            ..raw
        }
    );
    assert_eq!(draft.level_cap, 51);
    assert_eq!(draft.excluded_types, ["fairy"]);
    assert_eq!(draft.bans, ["umbreon"]);
    assert_eq!(draft.exceptions, ["machamp"]);
    assert!(export_pvpoke(&draft).is_err());
    let edited: Draft = serde_json::from_str(&serde_json::to_string(&draft).unwrap()).unwrap();
    assert_eq!(draft, edited);
    let ids = eligible(&draft).unwrap();
    assert_eq!(ids.len(), 160);
    assert!(ids.contains(&"machamp_shadow".into()));
    assert!(!ids.contains(&"umbreon".into()));
    assert!(explain(&draft, "machamp_shadow").unwrap().reasons[0].contains("exception"));
    assert!(
        !explain(
            &Draft {
                shadows: false,
                ..draft.clone()
            },
            "machamp_shadow"
        )
        .unwrap()
        .eligible
    );
    let mut low = rules();
    low["includeLowStatProduct"] = json!(true);
    let all = eligible(&import(low)).unwrap();
    let excluded = all.iter().find(|id| !ids.contains(id)).unwrap();
    assert!(explain(&draft, excluded).unwrap().reasons[0].contains("stat product floor"));
}

#[test]
fn roster_uses_first_matching_price_floor_limits_and_distinct_dex_numbers() {
    let mut data = rules();
    data["teamRules"]["points"]["costs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"points":9,"pool":{"kind":"types","values":["fighting"]}}));
    let mut roster = [
        "machamp_shadow",
        "murkrow",
        "malamar",
        "drapion",
        "annihilape",
        "sableye",
    ]
    .map(String::from);
    let result = check_roster(&import(data), &roster, &[]).unwrap();
    assert_eq!(result.points, 15.5);
    assert!(result.violations[0].contains("budget"));
    let draft = import(rules());
    let result = check_roster(&draft, &roster, &[]).unwrap();
    assert!(result.legal);
    assert_eq!(result.points, 7.5);
    roster[4] = "machamp".into();
    roster[5] = "pangoro".into();
    let errors = check_roster(&draft, &roster, &[])
        .unwrap()
        .violations
        .join(" ");
    for text in ["budget", "Ghost picks", "one species"] {
        assert!(errors.contains(text), "{errors}");
    }
}

#[test]
fn team_defaults_factions_and_type_overlap_survive_import() {
    let mut data = rules();
    data["teamRules"] =
        json!({"uniqueTypes":true,"factions":[{"name":"Ice team","types":["ice"]}]});
    let draft = import(data);
    assert_eq!(
        draft
            .advanced
            .as_ref()
            .unwrap()
            .roster
            .as_ref()
            .unwrap()
            .limits[0]
            .max,
        Some(1)
    );
    let roster = [
        "machamp_shadow",
        "murkrow",
        "malamar",
        "drapion",
        "annihilape",
        "sableye",
    ]
    .map(String::from);
    let errors = check_roster(&draft, &roster, &[])
        .unwrap()
        .violations
        .join(" ");
    assert!(errors.contains("Ice team") && errors.contains("share the"));
}

#[test]
fn unsupported_or_partial_input_fails_without_discarding_rules() {
    for (key, value) in [
        ("allowedSpecies", json!(["missing"])),
        ("allowedSpecies", json!(["umbreon"])),
        ("bannedTypes", json!(["dark"])),
        ("league", json!(1234)),
        ("levelCap", json!(52)),
        ("teamRules", json!({"maxMegas":7})),
        ("teamRules", json!({"maxShadows":2})),
        (
            "teamRules",
            json!({"points":{"floor":-1,"budget":4,"costs":[]}}),
        ),
        (
            "teamRules",
            json!({"limits":[{"name":"Empty","max":1,"pool":{"kind":"types","values":[]}}]}),
        ),
        ("newRule", json!(true)),
    ] {
        let mut data = rules();
        data[key] = value;
        assert!(import_pvprank(&data.to_string()).is_err(), "{data}");
    }
    assert!(
        import_pvprank("[{}]")
            .unwrap_err()
            .contains("rankings list")
    );
    assert!(import_pvprank("{}").is_err());
}

#[test]
fn publication_round_trips_roster_and_only_sends_public_fields() {
    let draft = import_pvprank(FORMAT).unwrap();
    let proposal = studio_formats::prepare_pvprank(&draft).unwrap();
    assert_eq!(draft, proposal.draft);
    assert_eq!(import(proposal.format), draft);
    let local = Draft {
        shields: 2,
        ..Default::default()
    };
    let proposal = studio_formats::prepare_pvprank(&local).unwrap();
    assert_ne!(proposal.draft, local);
    assert_eq!(proposal.draft.shields, 2);
    assert_eq!(proposal.format.as_object().unwrap().len(), 2);
    assert_eq!(proposal.format["rules"]["includeLowStatProduct"], true);
    assert!(proposal.format.get("moves").is_none());
    assert!(proposal.format.get("shields").is_none());
    assert_eq!(
        eligible(&local).unwrap(),
        eligible(&proposal.draft).unwrap()
    );
    assert_eq!(
        studio_formats::prepare_pvprank(&proposal.draft)
            .unwrap()
            .draft,
        proposal.draft
    );
}

#[test]
fn publication_rejects_rule_loss_and_changed_exception_scope() {
    let mut draft = Draft::default();
    draft.exceptions.push("machamp".into());
    draft.types = vec!["ice".into()];
    assert!(studio_formats::prepare_pvprank(&draft).is_err());
    draft.advanced = Some(studio_formats::Advanced {
        selected: Some(Default::default()),
        ..Default::default()
    });
    assert!(
        studio_formats::prepare_pvprank(&draft)
            .unwrap_err()
            .contains("the selected three")
    );
    let roster: Draft =
        serde_json::from_str(include_str!("../../../examples/roster.json")).unwrap();
    assert!(studio_formats::prepare_pvprank(&roster).is_err());
}

#[test]
fn publication_sends_filters_as_bans_when_the_field_stays_the_same() {
    let mut draft: Draft = Draft {
        advanced: serde_json::from_value(serde_json::json!({"eligibility": {"and": [
            {"not": {"tag": "legendary"}}, {"generation": 1}
        ]}}))
        .unwrap(),
        ..Draft::default()
    };
    let proposal = studio_formats::prepare_pvprank(&draft).unwrap();
    assert_eq!(
        proposal.draft.advanced.unwrap().eligibility,
        draft.advanced.as_ref().unwrap().eligibility
    );
    assert!(proposal.notes[0].contains("bans"), "{:?}", proposal.notes);
    let mut remote = eligible(&import(proposal.format)).unwrap();
    let mut local = eligible(&draft).unwrap();
    remote.sort();
    local.sort();
    assert_eq!(remote, local);
    // A ban on Machamp would also cover Shadow Machamp.
    draft.advanced =
        serde_json::from_value(serde_json::json!({"eligibility": {"not": {"form": "machamp"}}}))
            .unwrap();
    let error = studio_formats::prepare_pvprank(&draft).unwrap_err();
    assert!(error.contains("Shadow form"), "{error}");
}

#[test]
fn a_rule_that_pvprank_cannot_hold_has_its_name_in_the_error() {
    use studio_formats::{Draft, prepare_pvprank};
    let draft = |advanced: serde_json::Value| -> Draft {
        Draft {
            advanced: Some(serde_json::from_value(advanced).unwrap()),
            ..Draft::default()
        }
    };
    let group = serde_json::json!({"uniqueDex": true, "limits": [
        {"name": "Slow", "max": 1, "filter": {"move": "CHARM"}},
    ]});
    for (advanced, words) in [
        (
            serde_json::json!({"selected": {"uniqueDex": true}}),
            "the selected three. Use each species one time.",
        ),
        (
            serde_json::json!({"roster": group}),
            "\"Pokémon with Charm\"",
        ),
        (
            serde_json::json!({"roster": {"points": [{"cost": 2, "filter": {"type": "fairy"}}]}}),
            "2 points: Fairy.",
        ),
    ] {
        let error = prepare_pvprank(&draft(advanced)).unwrap_err();
        assert!(error.contains(words), "{error}");
    }
}

/// PvPRank uses these two names for its own limits. It removes the spaces around a name first.
#[test]
fn a_limit_cannot_have_a_name_that_pvprank_keeps() {
    let import = |name: &str| {
        let mut data = rules();
        data["teamRules"]["limits"][0]["name"] = json!(name);
        import_pvprank(&data.to_string()).map(|_| ())
    };
    let prepare = |name: &str| {
        let limit = json!({"name": name, "max": 1, "filter": {"type": "dark"}});
        let roster = json!({"roster": {"uniqueDex": true, "limits": [limit]}});
        let draft = Draft {
            advanced: Some(serde_json::from_value(roster).unwrap()),
            ..Draft::default()
        };
        prepare_pvprank(&draft).map(|_| ())
    };
    for name in ["mega", "restricted", " mega", "restricted "] {
        for result in [import(name), prepare(name)] {
            let error = result.expect_err(name);
            assert!(error.contains("another name"), "{error}");
        }
    }
    for name in ["Mega", "megas", "Restricted", "restricted picks"] {
        assert_eq!((import(name), prepare(name)), (Ok(()), Ok(())), "{name}");
    }
}

#[test]
fn only_a_kept_name_with_its_spaces_is_refused() {
    let letters: Vec<char> = "megarstictdMR ".chars().collect();
    support::check(300, |random| {
        let mut name: Vec<char> = ["mega", "restricted"][random.below(2)].chars().collect();
        for _ in 0..random.below(3) {
            let (at, letter) = (random.below(name.len() + 1), random.below(letters.len()));
            name.insert(at, letters[letter]);
        }
        if random.below(4) == 0 {
            name.remove(random.below(name.len()));
        }
        let [before, after] = [0; 2].map(|_| " ".repeat(random.below(2)));
        let name = format!("{before}{}{after}", String::from_iter(name));
        let mut data = rules();
        data["teamRules"]["limits"][0]["name"] = json!(name);
        let kept = matches!(name.trim(), "mega" | "restricted");
        let result = import_pvprank(&data.to_string());
        assert_eq!(result.is_err(), kept, "{name:?}");
    });
}

/// The Team rules pane writes one choice without a list, and a name is optional.
#[test]
fn publication_completes_the_team_rules_of_the_editor() {
    use studio_formats::{Draft, prepare_pvprank};
    let mega = "Mega or Primal: at most 1.";
    let unique = "Use each species one time.";
    for (roster, added) in [
        (
            serde_json::json!({"limits": [{"max": 1, "filter": {"type": "dark"}}]}),
            vec![unique, mega],
        ),
        (
            serde_json::json!({"uniqueDex": true, "limits": [
                {"min": 1, "filter": {"type": "dark"}}, {"max": 0, "filter": {"tag": "mega"}},
            ]}),
            vec!["Dark: 1 to 6."],
        ),
        (
            serde_json::json!({"uniqueDex": true, "budget": 10,
                "points": [{"cost": 2, "filter": {"baseForm": "medicham"}}]}),
            vec![mega],
        ),
        (
            serde_json::json!({"uniqueDex": true, "limits": [{"min": 2, "max": 3, "filter": {"tag": "mega"}}]}),
            vec!["Mega or Primal: at most 3."],
        ),
        // Only the shape is different, so the draft stays.
        (
            serde_json::json!({"uniqueDex": true, "limits": [
                {"name": "Night", "max": 1, "filter": {"type": "dark"}}, {"max": 1, "filter": {"tag": "mega"}},
            ]}),
            vec![],
        ),
        (
            serde_json::json!({"factions": [["dark"], ["psychic"]]}),
            vec![unique, mega],
        ),
    ] {
        let draft = Draft {
            advanced: serde_json::from_value(serde_json::json!({ "roster": roster })).unwrap(),
            ..Draft::default()
        };
        let proposal = prepare_pvprank(&draft).unwrap();
        assert_eq!(proposal.added, added, "{roster}");
        assert_eq!(proposal.draft == draft, added.is_empty(), "{roster}");
        let again = prepare_pvprank(&proposal.draft).unwrap();
        assert_eq!(again.draft, proposal.draft);
        assert!(again.added.is_empty());
    }
}

#[test]
fn a_proposal_names_what_changes_on_pvprank() {
    let notes = |mut draft: Value| {
        for list in ["types", "excludedTypes", "bans", "exceptions", "moves"] {
            draft
                .as_object_mut()
                .unwrap()
                .entry(list)
                .or_insert(json!([]));
        }
        draft["shields"] = json!(1);
        draft["shadows"] = json!(true);
        draft["megas"] = json!(draft["megas"] == json!(true));
        let draft: Draft = serde_json::from_value(draft).unwrap();
        prepare_pvprank(&draft).unwrap().notes.join(" ")
    };
    let league = notes(json!({"name": "Open Great", "cp": 1500}));
    assert!(league.contains("PvPRank ranks this cup as a custom format"));
    let cup = json!({"name": "Fire Cup", "cp": 1500, "types": ["fire"]});
    assert_eq!(notes(cup), "");
    // PvPRank permits one Mega in a team, so no team of this cup is legal there.
    let megas = json!({"name": "Mega Cup", "cp": 1500, "megas": true,
        "advanced": {"eligibility": {"tag": "mega"}}});
    assert!(notes(megas).contains("No team can obey the rules of this cup on PvPRank."));
}
