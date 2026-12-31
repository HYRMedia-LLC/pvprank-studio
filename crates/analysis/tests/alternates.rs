use serde_json::json;
use studio_analysis::alternates::{Matchup, Outcome, Row, Scenarios, run};
use studio_analysis::matchups::ratings;
use studio_formats::{Draft, MoveOverride, snapshot};

fn matchup(forms: [&str; 2], shields: i32) -> Matchup {
    Matchup {
        forms: forms.map(String::from),
        shields,
        moves: [None, None],
        baits: None,
    }
}

/// A Great League draft without a type filter.
fn open() -> Draft {
    Draft {
        types: vec![],
        bans: vec![],
        ..Draft::default()
    }
}

#[test]
fn the_selected_result_is_the_one_of_the_matchup_analysis() {
    let mut fixed = open();
    fixed.moves = vec![MoveOverride {
        id: "gardevoir_shadow".into(),
        fast: "CHARM".into(),
        charged: vec!["SYNCHRONOISE".into(), "TRIPLE_AXEL".into()],
    }];
    let mega = Draft {
        megas: true,
        ..open()
    };
    let forms = ["gardevoir_shadow", "murkrow_shadow", "azumarill", "mew"];
    let megas = ["sableye_mega", "mewtwo_mega_y", "azumarill"];
    for (draft, forms) in [(open(), &forms[..]), (fixed, &forms), (mega, &megas)] {
        let ids: Vec<_> = forms.iter().map(|id| (*id).to_owned()).collect();
        for shields in 0..=2 {
            let matrix = ratings(&draft, &ids, shields).unwrap();
            for (a, b) in [(0, 1), (1, 0), (1, 2), (2, 0)] {
                let found = run(&draft, &matchup([forms[a], forms[b]], shields)).unwrap();
                let name = format!("{} {} {shields}", forms[a], forms[b]);
                assert_eq!(found.selected().rating, matrix[a][b], "{name}");
                let winner = found.selected().winner;
                assert_eq!(winner == Some(0), matrix[a][b] > matrix[b][a], "{name}");
                for side in &found.results.sides {
                    let selected: Vec<_> = side.rows.iter().filter(|row| row.selected).collect();
                    assert_eq!(selected.len(), 1, "{name}");
                    assert_eq!(selected[0].outcome, found.selected(), "{name}");
                }
            }
        }
    }
}

#[test]
fn a_selected_moveset_gives_the_result_of_a_run_with_these_fixed_moves() {
    for (megas, form) in [(false, "medicham"), (true, "sableye_mega")] {
        let draft = Draft { megas, ..open() };
        let forms = [form, "azumarill"];
        let first = run(&draft, &matchup(forms, 1)).unwrap();
        assert_eq!(first.baits, [1, 1]);
        let ids = forms.map(String::from);
        for row in first.results.sides[0].rows.iter().step_by(5) {
            let next = Matchup {
                moves: [Some(row.moveset.clone()), None],
                ..first.matchup.clone()
            };
            let found = run(&draft, &next).unwrap();
            assert_eq!(found.selected(), row.outcome);
            let mut fixed = draft.clone();
            fixed.moves.push(MoveOverride {
                id: form.into(),
                fast: row.moveset.fast.into(),
                charged: row.moveset.charged.iter().map(|m| (*m).into()).collect(),
            });
            let matrix = ratings(&fixed, &ids, 1).unwrap();
            assert_eq!(found.selected().rating, matrix[0][1]);
        }
        let bait = Matchup {
            baits: Some([0, 2]),
            ..first.matchup.clone()
        };
        let found = run(&draft, &bait).unwrap();
        assert_eq!(found.selected(), first.results.baits[0][2]);
        assert_eq!(found.results.baits, first.results.baits);
    }
}

#[test]
fn a_row_has_only_moves_that_the_cup_permits() {
    let gm = snapshot().unwrap();
    let no_charm = Draft {
        advanced: serde_json::from_value(json!({"eligibility": {"not": {"move": "CHARM"}}}))
            .unwrap(),
        ..open()
    };
    // Gardevoir can learn Charm, so the condition keeps it out of the cup.
    let pair = ["gardevoir", "medicham"];
    assert!(run(&open(), &matchup(pair, 1)).is_ok());
    assert!(run(&no_charm, &matchup(pair, 1)).is_err());
    let pair = ["medicham", "azumarill"];
    let found = run(&no_charm, &matchup(pair, 1)).unwrap();
    for (id, side) in pair.iter().zip(&found.results.sides) {
        let form = gm.pokemon_by_id(id).unwrap();
        let pairs = form.charged_moves.len() * (form.charged_moves.len() - 1) / 2;
        assert_eq!(side.rows.len(), form.fast_moves.len() * pairs);
        assert_eq!(side.movesets, side.rows.len());
        for Row { moveset, .. } in &side.rows {
            assert_ne!(moveset.fast, "CHARM");
            assert!(form.fast_moves.iter().any(|m| m == moveset.fast));
            let learns = |id: &&str| form.charged_moves.iter().any(|m| m == id);
            assert!(moveset.charged.iter().all(learns));
        }
    }
}

#[test]
fn only_the_selected_row_has_a_move_that_the_draft_refuses() {
    let draft = open();
    let first = run(&draft, &matchup(["caterpie_shadow", "machamp_shadow"], 1)).unwrap();
    let rows = |found: &Scenarios| found.results.sides[0].rows.clone();
    let kept = rows(&first).into_iter().find(|row| row.selected).unwrap();
    assert!(kept.moveset.charged.contains(&"FRUSTRATION"));
    // A press on the selected row must not add its move to the other rows.
    let again = Matchup {
        moves: [Some(kept.moveset), None],
        ..first.matchup.clone()
    };
    for found in [first, run(&draft, &again).unwrap()] {
        let others: Vec<_> = rows(&found).into_iter().filter(|r| !r.selected).collect();
        assert_eq!(others.len(), 2);
        for row in others {
            assert_eq!(row.moveset.charged, ["STRUGGLE"]);
        }
        let mut theirs = found.results.sides[1].rows.iter();
        assert!(!theirs.any(|row| row.moveset.charged.contains(&"FRUSTRATION")));
    }
}

/// The scenarios of a small matchup with these winners: at the selected baits, at one other bait, and of the
/// other rows of each side.
fn scenarios(
    selected: Option<usize>,
    bait: Option<usize>,
    others: [&[Option<usize>]; 2],
) -> Scenarios {
    let mut found = run(&open(), &matchup(["medicham", "azumarill"], 1)).unwrap();
    let outcome = |winner| Outcome {
        rating: 500,
        winner,
    };
    found.results.baits = [[outcome(selected); 3]; 3];
    found.results.baits[0][2] = outcome(bait);
    for (side, others) in found.results.sides.iter_mut().zip(others) {
        side.rows.truncate(1 + others.len());
        for (row, winner) in side
            .rows
            .iter_mut()
            .zip([&selected].into_iter().chain(others))
        {
            row.selected = std::ptr::eq(winner, &selected);
            row.outcome = outcome(*winner);
        }
        side.movesets = side.rows.len();
    }
    found
}

#[test]
fn the_answer_tells_what_changes_the_winner() {
    let (you, them, tie) = (Some(0), Some(1), None);
    let cases: [(_, _, [&[_]; 2], _); 16] = [
        (
            them,
            them,
            [&[you, you, them], &[you]],
            "You lose 1-1, but 2 of your 3 other movesets win.",
        ),
        (
            them,
            them,
            [&[you, tie, them], &[]],
            "You lose 1-1, but 1 of your 3 other movesets wins.",
        ),
        (
            them,
            you,
            [&[you], &[]],
            "You lose 1-1, but your other moveset wins.",
        ),
        (
            them,
            you,
            [&[them, tie], &[]],
            "You lose 1-1, but other baits win.",
        ),
        (
            them,
            you,
            [&[], &[you]],
            "You lose 1-1, but other baits win.",
        ),
        (
            them,
            tie,
            [&[them, tie], &[you]],
            "You lose 1-1. None of your 2 other movesets win.",
        ),
        (
            them,
            them,
            [&[them], &[you]],
            "You lose 1-1. Your other moveset does not win.",
        ),
        (them, them, [&[], &[you]], "You lose 1-1."),
        (
            tie,
            them,
            [&[you, them], &[]],
            "You tie 1-1, but 1 of your 2 other movesets wins.",
        ),
        (
            tie,
            tie,
            [&[tie, them], &[]],
            "You tie 1-1. None of your 2 other movesets win.",
        ),
        (
            you,
            them,
            [&[them], &[them, them, you]],
            "You win 1-1, but 2 of their 3 other movesets beat you.",
        ),
        (
            you,
            you,
            [&[them], &[them, tie]],
            "You win 1-1, but 1 of their 2 other movesets beats you.",
        ),
        (
            you,
            you,
            [&[], &[them]],
            "You win 1-1, but their other moveset beats you.",
        ),
        (
            you,
            them,
            [&[them], &[tie, you]],
            "You win 1-1, but you lose with other baits.",
        ),
        (
            you,
            tie,
            [&[them], &[tie, you]],
            "You win 1-1. None of their 2 other movesets beat you.",
        ),
        (you, you, [&[them], &[]], "You win 1-1."),
    ];
    for (selected, bait, others, answer) in cases {
        assert_eq!(scenarios(selected, bait, others).answer(), answer);
    }
    let one = scenarios(you, you, [&[], &[you]]);
    assert_eq!(
        one.answer(),
        "You win 1-1. Their other moveset does not beat you."
    );
}

#[test]
fn a_notice_tells_which_combinations_did_not_run() {
    let notices = |forms| run(&open(), &matchup(forms, 1)).unwrap().notices();
    assert!(notices(["medicham", "azumarill"]).is_empty());
    assert_eq!(
        notices(["mew", "azumarill"]),
        ["This matchup has too many combinations, so the moves of one side change at a time."]
    );
    assert_eq!(
        notices(["azumarill", "smeargle"]),
        ["Smeargle has too many movesets to compare, so it keeps its selected moves."]
    );
}

#[test]
fn equal_ratings_do_not_need_a_bait_grid() {
    let mut found = scenarios(Some(1), Some(0), [&[], &[]]);
    assert!(!found.baits_matter());
    found.results.baits[2][1].rating = 501;
    assert!(found.baits_matter());
}
