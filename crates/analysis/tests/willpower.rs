use studio_analysis::{Report, analyze};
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
    assert_eq!(rank(&single, "gardevoir"), 5);
    let confusion = analyze(&allow_both("CONFUSION", 1)).unwrap();
    let charm = analyze(&allow_both("CHARM", 1)).unwrap();
    for (report, regular, shadow) in [(&confusion, 97, 110), (&charm, 7, 3)] {
        assert_eq!(report.rows.len(), 336);
        assert_eq!(rank(report, "gardevoir"), regular);
        assert_eq!(rank(report, "gardevoir_shadow"), shadow);
        assert!(!report.rows.iter().any(|r| r.id == "gardevoir_mega"));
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
            ("hawlucha", "malamar"),
            ("malamar", "medicham"),
            ("medicham", "hawlucha"),
        ] {
            assert!(rating(&r, a, b) > rating(&r, b, a));
        }
        assert_eq!(
            rating(&r, "gardevoir_shadow", "murkrow_shadow") > 500,
            shields != 0
        );
        if shields == 0 {
            assert_eq!(rank(&r, "gardevoir_shadow"), 112);
            assert_eq!(rank(&r, "gardevoir"), 85);
        }
    }
}

#[test]
fn ranking_and_shortlists_both_respect_nested_rules() {
    let draft = Draft {
        advanced: Some(serde_json::from_str(r#"{"eligibility":{"or":[{"form":"medicham"},{"form":"umbreon"},{"form":"malamar"}]}}"#).unwrap()),
        ..Draft::default()
    };
    assert_eq!(analyze(&draft).unwrap().rows.len(), 3);
    let shortlist = ["medicham", "umbreon", "murkrow"].map(String::from);
    let report = studio_analysis::evaluate(&draft, Some(shortlist.to_vec())).unwrap();
    assert_eq!(report.rows.len(), 2);
    assert!(report.rows.iter().all(|row| row.id != "murkrow"));
}
