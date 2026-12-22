use pvpoke_rust::ranker;
use studio_formats::{
    Draft, MoveOverride, export_pvpoke, import_pvpoke, ranking_setup, setup, snapshot,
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

#[test]
fn exchange_preserves_eligibility() {
    let original = Draft::default();
    let settings = export_pvpoke(&original).unwrap();
    let imported = import_pvpoke(&settings).unwrap();
    assert_eq!(imported, original);
    assert_eq!(ids(&original), ids(&imported));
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
    let draft = import_pvpoke(CUSTOM).unwrap();
    assert!(!draft.megas && !draft.shadows);
    assert_eq!(draft.types, ["dark"]);
    assert_eq!(draft.excluded_types, ["fairy"]);
    assert_eq!(draft.exceptions, ["gardevoir"]);
    assert_eq!(draft.bans, ["zorua"]);
    let eligible = ids(&draft);
    assert!(eligible.contains(&"gardevoir".into()));
    assert!(!eligible.contains(&"gardevoir_shadow".into()));
    assert!(!eligible.contains(&"zorua".into()));
    let imported = import_pvpoke(&export_pvpoke(&draft).unwrap()).unwrap();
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
        ..Draft::default()
    };
    let eligible = ids(&draft);
    assert!(eligible.contains(&"gardevoir_shadow".into()));
    assert!(!eligible.contains(&"gardevoir".into()));
    assert!(eligible.contains(&"pikachu".into()));
    assert_eq!(
        ids(&import_pvpoke(&export_pvpoke(&draft).unwrap()).unwrap()),
        eligible
    );
}

#[test]
fn settings_reject_unsupported_or_ambiguous_rules() {
    for bad in [
        CUSTOM.replace("1500", "1800"),
        CUSTOM.replace("Cap\":50", "Cap\":51"),
        CUSTOM.replace("Movesets\":1", "Movesets\":0"),
        CUSTOM.replace("Pokemon\":0", "Pokemon\":2"),
        CUSTOM.replace("\"dark\"", "\"dragonfruit\""),
        CUSTOM.replace("\"dark\"", "\"none\""),
        CUSTOM.replace("\"zorua\"", "\"unknown\""),
        CUSTOM.replace("\"zorua\"", "\"zorua\",\"zorua\""),
        CUSTOM.replace("\"mega\"", "\"legendary\""),
        CUSTOM.replace("\"tag\"", "\"dex\""),
        CUSTOM.replace("\"Tag\"", "\"Tag\",\"leagues\":[1500]"),
        CUSTOM.replace("\"Species\"", "\"Species\",\"includeShadows\":true"),
        CUSTOM.replace("\"Custom\"", "\"Custom\",\"roster\":{}"),
        CUSTOM.replace("CHARM", "COUNTER"),
        CUSTOM.replace("TRIPLE_AXEL", "SYNCHRONOISE"),
        CUSTOM.replace("TRIPLE_AXEL", "SURF"),
        CUSTOM.replace(
            r#"{"filterType":"type","name":"Type","values":["dark"]},"#,
            "",
        ),
        CUSTOM
            .replace("\"id\",\"name\":\"Species\"", "\"type\",\"name\":\"Type\"")
            .replace("\"gardevoir\"]", "\"normal\"]"),
    ] {
        assert!(import_pvpoke(&bad).is_err(), "Accepted {bad}");
    }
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
        // The official list of the league selects the moves. Every eligible form battles.
        assert_eq!(cfg.ranking_data.unwrap().len(), 1157);
        assert_eq!(cfg.exclude_low, Some(false));
        // The shields are a local setting. The ranking uses the five official roles.
        let ranking = ranking_setup(snapshot().unwrap(), &draft).unwrap();
        assert!(ranking.scenarios.is_none());
        assert_eq!(ranking.exclude_low, Some(true));
        let settings = export_pvpoke(&draft).unwrap();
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
    let draft = import_pvpoke(&CUSTOM.replace("Cap\":50", "Cap\":40")).unwrap();
    assert_eq!(
        setup(snapshot().unwrap(), &draft).unwrap().cup.level_cap,
        Some(40.0)
    );
    let imported = import_pvpoke(&export_pvpoke(&draft).unwrap()).unwrap();
    assert_eq!(draft, imported);
    assert_eq!(ids(&draft), ids(&imported));
}
