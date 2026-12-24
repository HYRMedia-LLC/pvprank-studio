//! Studio must give the same bytes as the ranking files on PvPRank. `published.json` has the
//! SHA-256 of each file. A changed hash needs new source data, never a tolerance.

use pvpoke_rust::damage::Type;
use pvpoke_rust::ranker::{RunOptions, encode, pipeline};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use studio_analysis::{Role, analyze, compare};
use studio_formats::{
    Draft, custom_ranking_setup, eligible, import_pvprank, league, leagues, official_cup,
    official_draft, ranking_setup, snapshot,
};

#[derive(Deserialize)]
struct Published {
    page: String,
    cp: i32,
    rules: String,
    files: BTreeMap<String, String>,
}

fn open(cp: i32, megas: bool) -> Draft {
    Draft {
        name: "Open".into(),
        cp,
        types: vec![],
        bans: vec![],
        megas,
        ..Draft::default()
    }
}

fn draft(rules: &str, cp: i32) -> Draft {
    match rules {
        "open" => open(cp, false),
        "mega" => open(cp, true),
        "spice-cup" => {
            serde_json::from_str(include_str!("../../../examples/spice-cup.json")).unwrap()
        }
        cup => official_draft(snapshot().unwrap(), cup).unwrap(),
    }
}

fn published() -> Vec<Published> {
    serde_json::from_str(include_str!("published.json")).unwrap()
}

#[test]
fn every_list_has_the_bytes_that_pvprank_publishes() {
    let gm = snapshot().unwrap();
    for cup in published() {
        let draft = draft(&cup.rules, cup.cp);
        let config = ranking_setup(gm, &draft).unwrap();
        let (run, overall) = pipeline(gm, &config, RunOptions::default()).unwrap();
        let mut files: Vec<_> = run
            .scenarios
            .iter()
            .map(|s| (s.slug.clone(), encode(&s.entries)))
            .collect();
        files.push(("overall".into(), encode(&overall.overall)));
        files.push(("consistency".into(), encode(&overall.consistency)));
        assert_eq!((files.len(), cup.files.len()), (7, 7));
        for (name, bytes) in files {
            let hash = hex(&Sha256::digest(&bytes));
            assert_eq!(hash, cup.files[&name], "{} {name}", cup.page);
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn a_report_keeps_the_official_order_and_shows_the_other_forms() {
    for (rules, cp, ranked) in [
        ("open", 10000, 410),
        ("euic2027", 1500, 289),
        ("little", 500, 529),
        ("spice-cup", 10000, 1179),
    ] {
        let draft = draft(rules, cp);
        let report = analyze(&draft).unwrap();
        assert_eq!(report.rankings.overall.len(), ranked, "{rules}");
        for role in Role::ALL {
            assert_eq!(report.rankings.list(role).len(), ranked, "{rules} {role:?}");
        }
        let (top, rest) = report.rows.split_at(ranked);
        for (row, entry) in top.iter().zip(&report.rankings.overall) {
            assert_eq!((&row.id, row.score), (&entry.id, Some(entry.score)));
        }
        assert!(rest.iter().all(|row| row.score.is_none()));
        assert_eq!(report.rows.len(), eligible(&draft).unwrap().len());
    }
}

#[test]
fn the_league_lists_are_the_published_lists() {
    let published = published();
    let mut checked = 0;
    for list in leagues() {
        assert_eq!(list.top.len(), 100, "{}", list.name);
        let Some(page) = published.iter().find(|cup| cup.page == list.source) else {
            assert_eq!(list.cp, 500);
            continue;
        };
        assert_eq!(list.sha256, page.files["overall"], "{}", list.name);
        let rankings = analyze(&open(list.cp, list.megas)).unwrap().rankings;
        let top: Vec<_> = rankings.overall.iter().take(100).map(|e| &e.id).collect();
        assert_eq!(top, list.top.iter().collect::<Vec<_>>(), "{}", list.name);
        checked += 1;
    }
    assert_eq!(checked, 6);
}

#[test]
fn only_the_same_rules_use_the_data_of_a_league_or_an_official_cup() {
    let mut master = open(10000, false);
    assert_eq!(official_cup(&master), Some("all"));
    master.shields = 2;
    master.advanced =
        serde_json::from_str(r#"{"statProductFloor":true,"roster":{"uniqueDex":true}}"#).unwrap();
    assert_eq!(official_cup(&master), Some("all"));
    assert_eq!(league(&master).unwrap().name, "Master League");
    master.bans.push("mewtwo".into());
    assert_eq!(official_cup(&master), None);
    // A ban does not change the league.
    assert_eq!(league(&master).unwrap().name, "Master League");
    master.megas = true;
    assert_eq!(league(&master).unwrap().name, "Mega Master League");
    for (level_cap, shadows) in [(40, true), (50, false)] {
        let other = Draft {
            level_cap,
            shadows,
            ..open(1500, false)
        };
        assert_eq!(official_cup(&other), None);
    }
    assert_eq!(official_cup(&open(500, false)), None);
    let mut little = draft("little", 500);
    assert_eq!(official_cup(&little), Some("little"));
    little.bans.pop();
    assert_eq!(official_cup(&little), None);
    for megas in [false, true] {
        assert_eq!(league(&open(500, megas)).unwrap().name, "Little Cup");
    }
    assert!(league(&open(1234, false)).is_err());
}

#[test]
fn a_pvprank_format_with_the_rules_of_a_league_ranks_as_a_custom_format() {
    let types = Type::ALL.iter().filter(|t| **t != Type::None);
    let format = serde_json::json!({"name": "Open format", "rules": {
        "league": 1500, "levelCap": 50, "allowedTypes": types.map(|t| t.as_str()).collect::<Vec<_>>(),
        "bannedTypes": [], "allowedSpecies": [], "bannedSpecies": [],
        "shadowAllowed": true, "megaAllowed": false, "includeLowStatProduct": true,
    }});
    let imported = import_pvprank(&format.to_string()).unwrap();
    // Studio 0.3.11 made this file from the same format. Its drafts must rank in the same way.
    let older: Draft = serde_json::from_str(include_str!("imported-0.3.11.json")).unwrap();
    let league = open(1500, false);
    assert_eq!(official_cup(&league), Some("all"));
    let first = |draft: &Draft| {
        let first = analyze(draft).unwrap().rankings.overall.remove(0);
        (first.id, first.score)
    };
    assert_eq!(first(&league), ("melmetal".into(), 94.0));
    for import in [&imported, &older] {
        assert_eq!(official_cup(import), None);
        assert_eq!(eligible(import).unwrap(), eligible(&league).unwrap());
        assert_eq!(first(import), ("mimikyu".into(), 98.0));
    }
}

/// PvPRank gives each Mega of a custom format the moves of PvPoke's Mega list. The open list has
/// no Megas, so without the Mega list the ranker selects other moves.
#[test]
fn a_custom_cup_gives_each_mega_the_moves_of_the_mega_list() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Listed {
        species_id: String,
        moveset: Vec<String>,
    }
    let gm = snapshot().unwrap();
    let files = studio_formats::data().bundle().files;
    for cp in [1500, 2500, 10000] {
        let list = &files[&format!("rankings/mega/overall/rankings-{cp}.json")];
        let list: Vec<Listed> = serde_json::from_str(list).unwrap();
        let mut custom = open(cp, true);
        custom.bans = vec!["ditto".into()];
        assert_eq!(official_cup(&custom), None);
        let config = ranking_setup(gm, &custom).unwrap();
        let (_, lists) = pipeline(gm, &config, RunOptions::default()).unwrap();
        let mut megas = 0;
        for entry in lists
            .overall
            .iter()
            .filter(|e| e.species_id.contains("_mega"))
        {
            let listed = list.iter().find(|l| l.species_id == entry.species_id);
            let Some(listed) = listed else { continue };
            // An entry of PvPoke can leave out the additional attack of a Mega.
            let same = entry.moveset.ids.starts_with(&listed.moveset);
            assert!(same, "{} at {cp} CP: {:?}", entry.species_id, entry.moveset);
            megas += 1;
        }
        assert!(megas > 20, "{megas} Megas at {cp} CP");
    }
}

/// The ranks of a league come from hand-set data. A custom cup has none, so a comparison of the
/// two uses the custom ranks of the league, and each change comes from the ban.
#[test]
fn a_ban_in_an_official_cup_compares_with_the_custom_ranks_of_the_cup() {
    let gm = snapshot().unwrap();
    for cup in ["all", "mega"] {
        let league = open(1500, cup == "mega");
        assert_eq!(official_cup(&league), Some(cup));
        let mut edited = league.clone();
        edited.bans = vec!["ditto".into()];
        let (before, after) = (analyze(&league).unwrap(), analyze(&edited).unwrap());

        let config = custom_ranking_setup(gm, &league).unwrap();
        let (_, lists) = pipeline(gm, &config, RunOptions::default()).unwrap();
        let custom: Vec<_> = lists
            .overall
            .iter()
            .map(|e| (&e.species_id, e.score))
            .collect();
        let list = &before.rankings.compared_with(&after.rankings).overall;
        assert_eq!(
            list.iter().map(|e| (&e.id, e.score)).collect::<Vec<_>>(),
            custom
        );
        // Two official lists, or two custom lists, need no other method.
        let same = before.rankings.compared_with(&before.rankings);
        assert_eq!(same.overall, before.rankings.overall);
        assert_ne!(same.overall, *list);
        let same = after.rankings.compared_with(&before.rankings);
        assert_eq!(same.overall, after.rankings.overall);

        // Undo gives the same changes in the other direction.
        let there = compare(&before, &after);
        let back = compare(&after, &before);
        assert_eq!(there.len(), back.len());
        for (a, b) in there.iter().zip(&back) {
            assert_eq!(
                (a.id, a.old_rank, a.new_rank),
                (b.id, b.new_rank, b.old_rank)
            );
        }
    }
}
