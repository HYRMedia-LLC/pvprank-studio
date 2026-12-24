use pvpoke_rust::ranker;
use studio_analysis::{ENGINE, METHOD};
use studio_exchange::{Import, community, export, read_import, search};
use studio_formats::{Draft, eligible, snapshot};

fn charm() -> Draft {
    serde_json::from_str(include_str!("../../../examples/charm.json")).unwrap()
}

#[test]
fn the_directory_preserves_the_snapshot_filters_and_cp() {
    let gm = snapshot().unwrap();
    let directory = community().unwrap();
    let ids: Vec<_> = directory.iter().map(|cup| cup.id.as_str()).collect();
    assert_eq!(ids, ["mountain", "gymbreakers", "euic2027"]);
    for cup in directory {
        assert!(cup.source.contains("pvpoke/pvpoke"));
        assert!(
            cup.source
                .contains("e19c05632673bfa9b5f4ea6e4516fb76e1c5297e")
        );
        assert_eq!(cup.snapshot, studio_formats::data().sha256);
        let format = gm.formats.iter().find(|f| f.cup == cup.id).unwrap();
        assert_eq!(cup.draft.cp, format.cp);
        assert_eq!(cup.draft.name, format.title);
        let mut source = gm.cup_by_name(&cup.id).unwrap().clone();
        source.name = ranker::CUSTOM_CUP.into();
        let config = ranker::custom_config(source, format.cp, Some(vec![]), None, vec![]);
        let expected = ranker::pokemon_list(gm, &config).unwrap();
        assert!(!expected.is_empty());
        if cup.id == "mountain" {
            assert_eq!(expected.len(), 326);
        }
        assert_eq!(eligible(&cup.draft).unwrap(), expected);
    }
}

#[test]
fn csv_preserves_rank_order_and_both_directions_of_a_battle() {
    let draft = charm();
    let rankings = export(&draft, "rankings", Some("13")).unwrap();
    let matrix = export(&draft, "matrix", Some("13")).unwrap();
    for csv in [&rankings, &matrix] {
        let mut lines = csv.lines();
        let header = lines.next().unwrap();
        assert!(
            header.contains(
                ",matchup_shields_per_side,matchup_starting_energy_per_side,overall_rank,"
            )
        );
        assert!(header.contains("moveset"));
        let rows: Vec<_> = lines.collect();
        assert_eq!(rows.len(), 336);
        assert!(rows[19].contains(",gardevoir_shadow,CHARM SYNCHRONOISE TRIPLE_AXEL,"));
        assert!(rows[19].contains(",1500,50,1,0,20,282,"));
        assert!(rows[19].contains(&studio_formats::data().sha256));
        assert!(rows[19].contains(ENGINE));
        assert!(rows[19].contains(METHOD));
        assert!(rows[19].contains(",13,"));
        assert!(rows[31].contains(",gardevoir,"));
    }
    // The forms after rank 247 have no official rank and no scores.
    let row = |n: usize| {
        rankings
            .lines()
            .nth(n)
            .unwrap()
            .split(',')
            .collect::<Vec<_>>()
    };
    assert!(rankings.starts_with("source,category,") && rankings.contains("\nStudio,overall,"));
    assert_eq!((row(20)[10], row(20)[14]), ("20", "86.7"));
    assert_eq!((row(247)[10], row(248)[10]), ("247", ""));
    assert!(row(248)[14..21].iter().all(|score| score.is_empty()));
    // Synchronoise needs an Elite TM. The columns name only the moves that the form uses.
    let header = rankings.lines().next().unwrap();
    assert!(header.ends_with(",elite_moves,legacy_moves"));
    assert_eq!(row(20)[24..], ["SYNCHRONOISE", ""]);
    assert!(matrix.contains("\nStudio,matchups,"));
    let mut lines = matrix.lines();
    let header = lines.next().unwrap().split(',').collect::<Vec<_>>();
    let rating = |attacker: &str, opponent: &str| {
        let index = header
            .iter()
            .position(|s| *s == format!("opponent_{opponent}_rating_points"))
            .unwrap();
        lines
            .clone()
            .find(|line| line.contains(&format!(",{attacker},")))
            .unwrap()
            .split(',')
            .nth(index)
            .unwrap()
    };
    assert_eq!(rating("gardevoir_shadow", "murkrow_shadow"), "778");
    assert_eq!(rating("murkrow_shadow", "gardevoir_shadow"), "221");
}

#[test]
fn markdown_identifies_the_inputs_and_preserves_the_draft() {
    let mut draft = charm();
    draft.name = "<script>\n```\n# override".into();
    for kind in ["rulesheet", "report"] {
        let text = export(&draft, kind, Some("42")).unwrap();
        assert!(text.contains("Revision 42"));
        assert!(text.contains(&studio_formats::data().sha256));
        assert!(!text.lines().any(|line| line.starts_with("# override")));
        let (_, json) = text.split_once("```json\n").unwrap();
        let decoded: Draft = serde_json::from_str(json.split_once("\n```").unwrap().0).unwrap();
        assert_eq!(decoded, draft);
        if kind == "report" {
            assert!(text.contains("Quick"));
            assert!(text.contains("Limitations"));
            assert!(text.contains("all 336 eligible forms"));
            assert!(text.contains("the strongest 200. Of their 19900 distinct pairs"));
        }
    }
}

#[test]
fn a_report_tells_that_the_published_little_cup_uses_older_data() {
    let little = studio_formats::official_draft(studio_formats::snapshot().unwrap(), "little");
    let text = export(&little.unwrap(), "report", None).unwrap();
    assert!(text.contains("The list on PvPRank uses older data."));
}

#[test]
fn search_uses_the_eligible_species_and_calls_out_form_limits() {
    let draft = Draft {
        types: vec!["dark".into()],
        exceptions: vec!["gardevoir".into()],
        bans: vec![],
        shadows: false,
        ..Draft::default()
    };
    let hidden = search(&draft).unwrap();
    assert!(hidden.query.starts_with("cp-1500&"));
    assert!(hidden.query.split([',', '&']).any(|s| s == "282"));
    assert!(hidden.query.ends_with("&!shadow"));
    for text in [
        "Shadow",
        "Mega",
        "Exceptions: Gardevoir.",
        "Allowed types: Dark.",
    ] {
        assert!(hidden.warning.contains(text), "{text}");
    }
    assert!(!hidden.warning.contains("team rules"));
    let file = export(&draft, "search", None).unwrap();
    assert_eq!(file.lines().next(), Some(hidden.query.as_str()));

    // One Shadow form is enough to keep the Shadow forms in the search.
    let shadow = Draft {
        exceptions: vec!["gardevoir_shadow".into()],
        ..draft
    };
    let shown = search(&shadow).unwrap();
    assert!(!shown.query.contains("shadow"));
}

#[test]
fn a_rulesheet_has_each_rule_in_words() {
    let roster = include_str!("../../../examples/roster.json");
    let draft: Draft = serde_json::from_str(roster).unwrap();
    let text = export(&draft, "rulesheet", None).unwrap();
    let (words, _) = text.split_once("## Studio data").unwrap();
    for line in [
        "# Tournament rules for Willpower Six",
        "CP limit 1,500. Level limit 40.",
        "- Allowed types: Dark, Psychic, Fighting. One allowed type is sufficient.",
        "- No Legendary.",
        "- Banned: Gardevoir, Zorua, Zoroark. A ban of a regular form also bans its Shadow form.",
        "## Team of six",
        "- The team can cost 6 points.",
        "## Three Pokémon for a battle",
        "- Psychic: at least 1.",
    ] {
        assert!(words.contains(line), "{line}\n{words}");
    }
    assert!(!words.contains('{'));
}

#[test]
fn an_import_finds_the_kind_of_the_rules() {
    let pvprank = include_str!("../../../examples/pvprank.json");
    let Ok(Import::Pvprank(draft)) = read_import(pvprank) else {
        panic!("PvPRank");
    };
    assert_eq!(draft.name, "Nightfall Cup");
    let settings = studio_formats::export_pvpoke(&charm()).unwrap().value;
    let Ok(Import::Pvpoke(converted)) = read_import(&format!("\n{settings}\n")) else {
        panic!("PvPoke");
    };
    assert_eq!(converted.value.types, charm().types);
    let project = r#"{"version": 1, "project": {}, "sha256": ""}"#;
    assert!(matches!(read_import(project), Ok(Import::Project)));
    for other in [
        "",
        "Azumarill, Medicham",
        "[]",
        "{}",
        "[{\"speciesId\": \"azumarill\"}]",
    ] {
        let Err(message) = read_import(other) else {
            panic!("{other}");
        };
        for name in ["Studio project", "PvPoke", "PvPRank"] {
            assert!(message.contains(name));
        }
    }
}

#[test]
fn invalid_inputs_fail_before_export() {
    assert!(export(&Draft::default(), "other", None).is_err());
    assert!(export(&Draft::default(), "rankings", Some("=1+2")).is_err());
    let bad = Draft {
        cp: 42,
        ..Draft::default()
    };
    for kind in ["rankings", "matrix", "report", "search", "rulesheet"] {
        assert!(export(&bad, kind, None).is_err());
    }
}
