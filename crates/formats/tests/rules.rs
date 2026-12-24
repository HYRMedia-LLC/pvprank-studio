use pvpoke_rust::ranker;
use studio_formats::{
    Advanced, Conditions, Draft, Filter, MoveOverride, TeamRules, export_pvpoke, import_pvpoke,
    ranking_setup, setup, snapshot,
};

fn ids(draft: &Draft) -> Vec<String> {
    ranker::pokemon_list(
        snapshot().unwrap(),
        &setup(snapshot().unwrap(), draft).unwrap(),
    )
    .unwrap()
}

#[test]
fn willpower_species_ban_covers_both_forms() {
    let mut draft = Draft::default();
    let baseline = ids(&draft);
    assert_eq!(baseline.len(), 334);
    assert!(!baseline.iter().any(|id| id.starts_with("gardevoir")));
    draft.bans[0] = "gardevoir_shadow".into();
    let regular = ids(&draft);
    assert_eq!(regular.len(), 335);
    assert!(regular.contains(&"gardevoir".into()));
    assert!(!regular.contains(&"gardevoir_shadow".into()));
    draft.bans.remove(0);
    let both = ids(&draft);
    assert_eq!(both.len(), 336);
    assert!(both.contains(&"gardevoir_shadow".into()));
}

fn import(json: &str) -> Draft {
    import_pvpoke(json).unwrap().value
}

fn export(draft: &Draft) -> String {
    export_pvpoke(draft).unwrap().value
}

#[test]
fn exchange_preserves_eligibility() {
    let original = Draft::default();
    let settings = export_pvpoke(&original).unwrap();
    // PvPoke always applies its stat product floor.
    assert!(
        settings.notes[0].contains("51 of the 334 forms"),
        "{:?}",
        settings.notes
    );
    let imported = import(&settings.value);
    assert_eq!(ids(&imported).len(), 283);
    let again = export_pvpoke(&imported).unwrap();
    assert!(again.notes.is_empty());
    assert_eq!(import(&again.value), imported);
}

// Field names and numeric flags follow the pinned PvPoke CustomRankingInterface.js.
const CUSTOM: &str = r#"{
    "name":"custom", "title":"Custom", "league":1500, "levelCap":50,
    "include":[{"filterType":"type","name":"Type","values":["dark"]},
               {"filterType":"id","name":"Species","values":["gardevoir"]}],
    "exclude":[{"filterType":"tag","name":"Tag","values":["mega","shadow"]},
               {"filterType":"type","values":["fairy"]},
               {"filterType":"id","values":["zorua"]}],
    "overrides":[{"speciesId":"gardevoir","fastMove":"CHARM","chargedMoves":["SYNCHRONOISE","TRIPLE_AXEL"]}],
    "useDefaultMovesets":1, "excludeLowPokemon":0
}"#;

#[test]
fn exact_exception_overrides_type_exclusions_and_keeps_moves() {
    let draft = import(CUSTOM);
    assert!(!draft.megas && !draft.shadows);
    assert_eq!(draft.types, ["dark"]);
    assert_eq!(draft.excluded_types, ["fairy"]);
    assert_eq!(draft.exceptions, ["gardevoir"]);
    assert_eq!(draft.bans, ["zorua"]);
    let eligible = ids(&draft);
    assert!(eligible.contains(&"gardevoir".into()));
    assert!(!eligible.contains(&"gardevoir_shadow".into()));
    assert!(!eligible.contains(&"zorua".into()));
    let imported = import(&export(&draft));
    assert_eq!(draft, imported);
    assert_eq!(eligible, ids(&imported));
    let mut config = setup(snapshot().unwrap(), &imported).unwrap();
    config.species = Some(vec!["gardevoir".into(), "umbreon".into()]);
    let result = ranker::run(snapshot().unwrap(), &config, ranker::RunOptions::default()).unwrap();
    let form = result.scenarios[0]
        .entries
        .iter()
        .find(|e| e.species_id == "gardevoir")
        .unwrap();
    assert_eq!(form.moveset.ids, ["CHARM", "SYNCHRONOISE", "TRIPLE_AXEL"]);
}

#[test]
fn open_cup_exception_keeps_unrelated_forms() {
    let draft = Draft {
        types: vec![],
        exceptions: vec!["gardevoir_shadow".into()],
        shadows: false,
        advanced: Some(studio_formats::Advanced {
            stat_product_floor: true,
            ..Default::default()
        }),
        ..Draft::default()
    };
    let eligible = ids(&draft);
    assert!(eligible.contains(&"gardevoir_shadow".into()));
    assert!(!eligible.contains(&"gardevoir".into()));
    assert!(eligible.contains(&"umbreon".into()));
    assert_eq!(ids(&import(&export(&draft))), eligible);
}

#[test]
fn settings_reject_unsupported_or_ambiguous_rules() {
    for bad in [
        CUSTOM.replace("1500", "1800"),
        CUSTOM.replace("Cap\":50", "Cap\":51"),
        CUSTOM.replace("Movesets\":1", "Movesets\":0"),
        CUSTOM.replace("Pokemon\":0", "Pokemon\":2"),
        CUSTOM.replace("\"tag\"", "\"dex\""),
        CUSTOM.replace("\"Custom\"", "\"Custom\",\"roster\":{}"),
        CUSTOM.replace("CHARM", "COUNTER"),
        CUSTOM.replace("TRIPLE_AXEL", "SYNCHRONOISE"),
        CUSTOM.replace("TRIPLE_AXEL", "SURF"),
    ] {
        assert!(import_pvpoke(&bad).is_err(), "Accepted {bad}");
    }
}

/// The number of forms that a cup with these PvPoke filters permits, after a check that an export
/// and a new import give the same forms.
fn imported(include: &str, exclude: &str) -> (Draft, Vec<String>) {
    let json = format!(
        r#"{{"name":"custom","title":"Filters","league":1500,"levelCap":50,
        "include":[{include}],"exclude":[{exclude}],"overrides":[],"useDefaultMovesets":1}}"#
    );
    let draft = import(&json);
    let forms = ids(&draft);
    let again = import(&export(&draft));
    assert_eq!(ids(&again), forms, "{json}");
    (draft, forms)
}

#[test]
fn every_pvpoke_filter_imports() {
    let gm = snapshot().unwrap();
    let form = |id: &String| gm.pokemon_by_id(id).unwrap();
    // The first request to PvPoke for custom formats, in issue 25.
    let (draft, forms) = imported(
        "",
        r#"{"filterType":"tag","values":["legendary","mythical","shadow","mega"]}"#,
    );
    assert!(!draft.shadows && !draft.megas && draft.bans.is_empty());
    assert!(forms.len() > 500);
    for tag in ["legendary", "mythical", "shadow", "mega"] {
        assert!(!forms.iter().any(|id| form(id).has_tag(tag)), "{tag}");
    }
    // PvPoke issue 263: a range of Pokédex numbers. The form fields give text.
    let (_, forms) = imported(r#"{"filterType":"dex","values":["1","151",252,386]}"#, "");
    assert!(
        forms
            .iter()
            .all(|id| matches!(form(id).dex, 1..=151 | 252..=386))
    );
    assert!(forms.contains(&"medicham".into()) && forms.contains(&"haunter".into()));
    let (_, forms) = imported(
        r#"{"filterType":"move","values":["CHARM"]},{"filterType":"evolution","values":[3]}"#,
        r#"{"filterType":"cost","values":[100000]},{"filterType":"distance","values":[1]},{"filterType":"moveType","values":["ice"]}"#,
    );
    assert!(forms.contains(&"sylveon".into()));
    assert!(forms.iter().all(|id| {
        let p = form(id);
        p.evolution_stage() == 3 && p.third_move_cost != Some(100_000) && p.buddy_distance != 1
    }));
    let (draft, _) = imported(
        r#"{"filterType":"type","values":["dark"]},{"filterType":"type","values":["normal"]}"#,
        "",
    );
    assert_eq!(draft.types, ["dark"]);
}

#[test]
fn page_values_read_as_pvpoke_reads_them() {
    let forms = |json: &str| ids(&import(json));
    let all = forms(CUSTOM);
    for same in [
        CUSTOM.replace("\"zorua\"", "\"zorua\",\"\",\"zorua\""),
        CUSTOM.replace("\"Tag\"", "\"Tag\",\"leagues\":[1500]"),
        CUSTOM.replace(
            r#"{"filterType":"type","values":["fairy"]}"#,
            r#"{"filterType":"type","values":["fairy"]},{"filterType":"dex","values":[null]},
            {"filterType":"type","leagues":[500],"values":["dark"]}"#,
        ),
    ] {
        assert_eq!(forms(&same), all, "{same}");
    }
    let shadows = CUSTOM.replace("\"Species\"", "\"Species\",\"includeShadows\":true");
    assert!(!all.contains(&"gardevoir_shadow".into()));
    assert_eq!(forms(&shadows).len(), all.len() + 1);
    // PvPoke writes "none" for the box that keeps the forms with one type.
    let one_type = forms(&CUSTOM.replace("\"dark\"", "\"none\""));
    assert!(one_type.contains(&"umbreon".into()) && !one_type.contains(&"azumarill".into()));
    // The page writes the names of attacks in small letters.
    let (_, charm) = imported(r#"{"filterType":"move","values":["charm"]}"#, "");
    assert!(charm.contains(&"wigglytuff".into()));

    let odd = CUSTOM
        .replace("\"zorua\"", "\"zorua\",\"missingno\"")
        .replace(
            "\"overrides\":[{",
            r#""overrides":[{"speciesId":"umbreon","fastMove":"SNARL","chargedMoves":[]},{"weight":2,"#,
        );
    let odd = import_pvpoke(&odd).unwrap();
    assert_eq!(ids(&odd.value), all);
    let notes = odd.notes.join(" ");
    for text in ["missingno", "umbreon", "weights", "low performers"] {
        assert!(notes.contains(text), "{notes}");
    }
}

#[test]
fn a_list_of_forms_is_the_whole_cup() {
    let (draft, forms) = imported(
        r#"{"filterType":"id","values":["medicham","azumarill","machamp_shadow"]}"#,
        r#"{"filterType":"tag","values":["shadow"]}"#,
    );
    // PvPoke does not apply an exclusion to a form that the cup names.
    assert_eq!(forms.len(), 3);
    assert!(draft.exceptions.is_empty() && draft.shadows);
    // The empty type box of PvPoke matches no form, so only the named form enters.
    let (_, forms) = imported(
        r#"{"filterType":"type","values":[]},{"filterType":"id","includeShadows":1,"values":["machamp"]}"#,
        "",
    );
    assert_eq!(forms, ["machamp", "machamp_shadow"]);
    let nothing = CUSTOM
        .replace("[\"gardevoir\"]", "[]")
        .replace("[\"dark\"]", "[]");
    assert!(import_pvpoke(&nothing).unwrap_err().contains("no Pokémon"));
}

#[test]
fn a_combination_that_pvpoke_reads_differently_is_refused() {
    // PvPoke counts each matching tag, so two tags can replace the missing Fire type.
    let json = CUSTOM.replace(
        r#"{"filterType":"id","name":"Species","values":["gardevoir"]}"#,
        r#"{"filterType":"tag","values":["starter","shadow"]}"#,
    );
    let json = json.replace(r#"["mega","shadow"]"#, r#"["mega"]"#);
    let error = import_pvpoke(&json).unwrap_err();
    assert!(error.contains("differently"), "{error}");
}

#[test]
fn banned_forms_keep_inert_but_validated_overrides() {
    let mut draft = Draft::default();
    draft.moves.push(MoveOverride {
        id: "gardevoir".into(),
        fast: "CONFUSION".into(),
        charged: vec!["SYNCHRONOISE".into(), "TRIPLE_AXEL".into()],
    });
    assert_eq!(ids(&draft), ids(&Draft::default()));
    draft.moves.push(draft.moves[0].clone());
    assert!(setup(snapshot().unwrap(), &draft).is_err());
    draft.moves.pop();
    draft.moves[0].fast = "COUNTER".into();
    assert!(setup(snapshot().unwrap(), &draft).is_err());
    assert!(export_pvpoke(&draft).is_err());
}

#[test]
fn local_scenarios_keep_symmetric_shields_and_zero_energy() {
    for shields in [0, 1, 2] {
        let draft = Draft {
            shields,
            ..Draft::default()
        };
        let cfg = setup(snapshot().unwrap(), &draft).unwrap();
        let scenarios = cfg.scenarios.unwrap();
        assert_eq!(scenarios.len(), 1);
        assert_eq!(scenarios[0].shields, [shields; 2]);
        assert_eq!(scenarios[0].energy, [0; 2]);
        assert_eq!(cfg.move_select_mode, ranker::MoveSelectMode::Force);
        // The official lists of the league and of its Megas select the moves. Every eligible form
        // battles, and only the list of the league decides which forms have a low score.
        assert_eq!(cfg.ranking_data.unwrap().len(), 1157 + 64);
        assert_eq!(cfg.all_overall.unwrap().len(), 1157);
        assert_eq!(cfg.exclude_low, Some(false));
        // The shields are a local setting. The ranking uses the five official roles.
        let ranking = ranking_setup(snapshot().unwrap(), &draft).unwrap();
        assert!(ranking.scenarios.is_none());
        assert_eq!(ranking.exclude_low, Some(true));
        let settings = export(&draft);
        assert!(settings.contains("\"excludeLowPokemon\": 1"));
    }
    assert!(
        setup(
            snapshot().unwrap(),
            &Draft {
                shields: 3,
                ..Draft::default()
            }
        )
        .is_err()
    );
}

#[test]
fn level_cap_survives_exchange_and_applies_to_the_arena() {
    let draft = import(&CUSTOM.replace("Cap\":50", "Cap\":40"));
    assert_eq!(
        setup(snapshot().unwrap(), &draft).unwrap().cup.level_cap,
        Some(40.0)
    );
    let imported = import(&export(&draft));
    assert_eq!(draft, imported);
    assert_eq!(ids(&draft), ids(&imported));
}

#[test]
fn conditions_export_as_pvpoke_filters() {
    let conditions = Conditions {
        only: vec![
            Filter::Generation(1),
            Filter::Generation(9),
            Filter::Stage(3),
        ],
        never: vec![
            Filter::Tag("legendary".into()),
            Filter::Move("CHARM".into()),
            Filter::Tag("regional".into()),
        ],
        other: vec![],
    };
    let mut draft = conditions.apply(&Draft::default());
    draft.advanced.as_mut().unwrap().stat_product_floor = true;
    assert_eq!(ids(&import(&export(&draft))), ids(&draft));
    let family = Conditions {
        only: vec![Filter::Family("eevee".into())],
        ..Default::default()
    };
    let error = export_pvpoke(&family.apply(&draft)).unwrap_err();
    assert!(error.contains("Eevee, evolution family"), "{error}");
}

#[test]
fn only_the_name_and_the_team_rules_keep_the_results() {
    let draft = Draft::default();
    let mut team = Draft {
        name: "Renamed".into(),
        advanced: Some(Advanced {
            roster: Some(TeamRules {
                unique_dex: true,
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..draft.clone()
    };
    assert!(draft.same_results(&team));
    team.shields = 0;
    assert!(!draft.same_results(&team));
    team.shields = draft.shields;
    team.bans.push("azumarill".into());
    assert!(!draft.same_results(&team));

    // New bans take the name and the team rules that the designer has now.
    let banned = Draft {
        bans: team.bans.clone(),
        ..draft.clone()
    };
    assert_eq!(banned.with_team_rules(&team), team);
    assert_eq!(draft.clone().with_team_rules(&draft), draft);
    let mut bare = team.clone();
    bare.advanced = None;
    assert_eq!(team.clone().with_team_rules(&bare), bare);
}
