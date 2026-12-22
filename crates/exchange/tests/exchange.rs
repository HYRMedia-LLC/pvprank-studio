use pvpoke_rust::ranker;
use studio_analysis::{DATA_SHA256, ENGINE, METHOD};
use studio_exchange::{community, export};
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
        assert_eq!(cup.snapshot, DATA_SHA256);
        let format = gm.formats.iter().find(|f| f.cup == cup.id).unwrap();
        assert_eq!(cup.draft.cp, format.cp);
        assert_eq!(cup.draft.name, format.title);
        let mut source = gm.cup_by_name(&cup.id).unwrap().clone();
        source.name = ranker::CUSTOM_CUP.into();
        let config = ranker::custom_config(source, format.cp, Some(vec![]), vec![]);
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
        assert!(rows[19].contains(DATA_SHA256));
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
        assert!(text.contains(DATA_SHA256));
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
    let search = export(&draft, "search", None).unwrap();
    let (query, warnings) = search.split_once('\n').unwrap();
    assert!(query.starts_with("cp-1500&"));
    assert!(query.split([',', '&']).any(|s| s == "282"));
    assert!(warnings.contains("Shadow"));
    assert!(warnings.contains("Mega"));
    assert!(warnings.contains("gardevoir"));
    assert!(warnings.contains("dark"));
    assert!(warnings.contains("roster"));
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
