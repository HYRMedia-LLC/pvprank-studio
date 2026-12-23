use studio_analysis::{Report, Role, analyze, compare, shield_balances};
use studio_formats::{Draft, MoveOverride};

fn rank(report: &Report, id: &str) -> usize {
    report.rows.iter().position(|e| e.id == id).unwrap() + 1
}

fn rating(report: &Report, a: &str, b: &str) -> i32 {
    report.matrix[rank(report, a) - 1][rank(report, b) - 1]
}

fn allow_both(fast: &str, shields: i32) -> Draft {
    let mut d = Draft::default();
    d.bans.retain(|id| id != "gardevoir");
    d.shields = shields;
    d.moves = ["gardevoir", "gardevoir_shadow"]
        .into_iter()
        .map(|id| MoveOverride {
            id: id.into(),
            fast: fast.into(),
            charged: vec!["SYNCHRONOISE".into(), "TRIPLE_AXEL".into()],
        })
        .collect();
    d
}

#[test]
fn a_rule_and_a_move_change_are_distinct() {
    let old = analyze(&Draft::default()).unwrap();
    assert_eq!(old.rows.len(), 334);
    assert!(!old.rows.iter().any(|r| r.id.starts_with("gardevoir")));
    let mut d = allow_both("CHARM", 1);
    d.bans.push("gardevoir_shadow".into());
    let single = analyze(&d).unwrap();
    assert_eq!(single.rows.len(), 335);
    assert_eq!(rank(&single, "gardevoir"), 28);
    let confusion = analyze(&allow_both("CONFUSION", 1)).unwrap();
    let charm = analyze(&allow_both("CHARM", 1)).unwrap();
    for (report, regular, shadow) in [(&confusion, 123, 155), (&charm, 32, 20)] {
        assert_eq!(report.rows.len(), 336);
        assert_eq!(rank(report, "gardevoir"), regular);
        assert_eq!(rank(report, "gardevoir_shadow"), shadow);
        assert!(!report.rows.iter().any(|r| r.id == "gardevoir_mega"));
        assert_eq!(report.rankings.overall.len(), 247);
        assert_eq!((report.measured, report.pairs), (200, 200 * 199 / 2));
    }
    assert_eq!(rating(&charm, "gardevoir_shadow", "murkrow_shadow"), 778);
    assert_eq!(rating(&charm, "murkrow_shadow", "gardevoir_shadow"), 221);
}

#[test]
fn shield_changes_break_a_cycle_but_leave_another_intact() {
    for shields in 0..=2 {
        let r = analyze(&allow_both("CHARM", shields)).unwrap();
        for (a, b) in [
            ("annihilape", "muk_alolan"),
            ("muk_alolan", "malamar"),
            ("malamar", "annihilape"),
        ] {
            assert!(rating(&r, a, b) > rating(&r, b, a));
        }
        assert_eq!(
            rating(&r, "gardevoir_shadow", "murkrow_shadow") > 500,
            shields != 0
        );
        // The official ranks come from five roles. The local shield setting does not change them.
        assert_eq!(rank(&r, "gardevoir_shadow"), 20);
        assert_eq!(rank(&r, "gardevoir"), 32);
    }
}

#[test]
fn a_ranking_respects_nested_rules() {
    let draft = Draft {
        advanced: Some(serde_json::from_str(r#"{"eligibility":{"or":[{"form":"medicham"},{"form":"umbreon"},{"form":"malamar"}]}}"#).unwrap()),
        ..Draft::default()
    };
    let report = analyze(&draft).unwrap();
    let mut ids: Vec<_> = report.rows.iter().map(|row| row.id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, ["malamar", "medicham", "umbreon"]);
}

#[test]
fn the_shield_comparison_has_the_balance_of_each_run() {
    let balances = shield_balances(&Draft::default()).unwrap();
    for (shields, balance) in (0..).zip(balances) {
        let report = analyze(&Draft {
            shields,
            ..Draft::default()
        })
        .unwrap();
        assert_eq!(
            serde_json::to_value(balance).unwrap(),
            serde_json::to_value(report.balance).unwrap()
        );
    }
}

#[test]
fn variety_counts_species_once_and_both_types_of_a_form() {
    let draft = Draft {
        types: vec![],
        advanced: Some(serde_json::from_str(r#"{"eligibility":{"or":[{"form":"murkrow"},{"form":"murkrow_shadow"},{"form":"umbreon"},{"form":"malamar"}]}}"#).unwrap()),
        ..Draft::default()
    };
    let variety = analyze(&draft).unwrap().variety;
    assert_eq!(variety.species, 3);
    let types: Vec<_> = variety
        .types
        .iter()
        .map(|t| (t.name.as_str(), t.forms))
        .collect();
    assert_eq!(types, [("dark", 4), ("flying", 2), ("psychic", 1)]);
}

/// In a cup of ten Galarian forms, the engine gives the total 0 to each form, in the order of the
/// names. That is not a ranking.
#[test]
fn a_total_of_zero_for_each_form_is_not_a_rank() {
    let draft = Draft {
        advanced: serde_json::from_value(serde_json::json!({"eligibility": {"tag": "galarian"}}))
            .unwrap(),
        ..Draft::default()
    };
    let report = analyze(&draft).unwrap();
    assert!(report.rows.iter().all(|r| r.score.is_none()));
    assert_eq!(report.rank(0), None);
    let lists = &report.rankings;
    assert_eq!(lists.place(Role::Overall, "moltres_galarian"), None);
    assert!(lists.place(Role::Leads, "moltres_galarian").is_some());
    let reason = lists.empty(Role::Overall).unwrap();
    assert!(
        reason.contains("These lists have scores: Leads"),
        "{reason}"
    );
    assert_eq!(lists.empty(Role::Leads), None);
    assert!(compare(&report, &report).is_empty());
}
