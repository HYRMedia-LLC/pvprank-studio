use serde_json::json;
use studio_analysis::alternates::{Matchup, Moveset, Outcome, Row, Scenarios, Way, run, way_name};
use studio_analysis::matchups::ratings;
use studio_formats::{Draft, MoveOverride, snapshot};

fn matchup(forms: [&str; 2], shields: i32) -> Matchup {
    Matchup {
        forms: forms.map(String::from),
        shields,
        moves: [None, None],
        baits: None,
        plays: [None, None],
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
        side.plays.clear();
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

/// Florges against Galarian Corsola with fixed moves.
fn florges(shields: i32, plays: [Way; 2]) -> Matchup {
    let moves = |fast, charged: [&'static str; 2]| {
        let charged = charged.to_vec();
        Some(Moveset { fast, charged })
    };
    Matchup {
        moves: [
            moves("FAIRY_WIND", ["CHILLING_WATER", "MOONBLAST"]),
            moves("ASTONISH", ["NIGHT_SHADE", "POWER_GEM"]),
        ],
        plays,
        ..matchup(["florges", "corsola_galarian"], shields)
    }
}

const WATER: &str = "CHILLING_WATER";
const BLAST: &str = "MOONBLAST";

#[test]
fn the_ways_to_play_have_the_result_of_each_order() {
    let ways = |shields| {
        let found = run(&open(), &florges(shields, [None, None])).unwrap();
        let plays = found.results.sides[0].plays.iter();
        let plays: Vec<_> = plays.map(|p| (p.moves, p.outcome.rating)).collect();
        (plays, found)
    };
    let (none, found) = ways(0);
    let want = [
        (None, 348),
        (Some([BLAST; 2]), 568),
        (Some([WATER; 2]), 348),
    ];
    assert_eq!(none, want);
    assert!(found.lists_ways(0));
    assert_eq!(
        found.answer(),
        "You lose 0-0, but you win with Moonblast first."
    );
    let (one, _) = ways(1);
    let want = [
        (None, 550),
        (Some([WATER; 2]), 550),
        (Some([WATER, BLAST]), 536),
        (Some([BLAST, WATER]), 395),
        (Some([BLAST; 2]), 341),
    ];
    assert_eq!(one, want);

    // The selected way gives the answer and the rows.
    let mut found = run(&open(), &florges(0, [Some([BLAST; 2]), None])).unwrap();
    assert_eq!(found.selected().rating, 568);
    let side = &found.results.sides[0];
    let row = side.rows.iter().find(|row| row.selected).unwrap();
    assert_eq!(row.outcome, found.selected());
    assert!(row.lowest <= 348 && row.highest >= 568);
    let selected: Vec<_> = side.plays.iter().filter(|p| p.selected).collect();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].moves, Some([BLAST; 2]));

    // The selected way stays in the list when each way has the same result.
    let outcome = found.selected();
    for side in &mut found.results.sides {
        side.plays.iter_mut().for_each(|p| p.outcome = outcome);
    }
    assert!(found.lists_ways(0) && !found.lists_ways(1));

    let absent = florges(0, [Some(["SURF"; 2]), None]);
    let error = run(&open(), &absent).unwrap_err();
    assert_eq!(error, "Florges does not have Surf.");
}

#[test]
fn a_way_to_play_has_a_name() {
    assert_eq!(way_name(None), "Simulator's choice");
    assert_eq!(way_name(Some([BLAST; 2])), "Moonblast first");
    assert_eq!(
        way_name(Some([WATER, BLAST])),
        "Chilling Water, then Moonblast"
    );
}

#[test]
fn a_way_to_play_comes_first_in_the_answer() {
    let mut found = run(&open(), &florges(1, [None, None])).unwrap();
    // Each case has the selected winner, and the ways of each side with the best one for the side first.
    let (you, them, tie) = (Some(0), Some(1), None);
    let [gem, shade] = ["POWER_GEM", "NIGHT_SHADE"];
    type Ways<'a> = &'a [(Way, i32, Option<usize>)];
    let cases: [(_, [Ways; 2], _); 7] = [
        (
            them,
            [
                &[
                    (Some([WATER, BLAST]), 600, you),
                    (Some([BLAST; 2]), 550, you),
                ],
                &[(Some([gem; 2]), 300, them)],
            ],
            "You lose 1-1, but you win with Chilling Water, then Moonblast.",
        ),
        (
            tie,
            [&[(Some([BLAST; 2]), 550, you)], &[]],
            "You tie 1-1, but you win with Moonblast first.",
        ),
        (
            you,
            [
                &[(Some([BLAST; 2]), 300, them)],
                &[
                    (Some([gem, shade]), 300, them),
                    (Some([gem; 2]), 400, them),
                    (Some([shade; 2]), 600, you),
                ],
            ],
            "You win 1-1, but you lose if they use Power Gem, then Night Shade.",
        ),
        (
            you,
            [&[], &[(Some([gem; 2]), 400, them)]],
            "You win 1-1, but you lose if they use Power Gem first.",
        ),
        (
            you,
            [
                &[
                    (Some([WATER; 2]), 550, you),
                    (Some([BLAST, WATER]), 395, them),
                    (Some([BLAST; 2]), 341, them),
                ],
                &[(Some([gem; 2]), 550, you)],
            ],
            "You win 1-1, but you lose with Moonblast first.",
        ),
        // Only a way of the player changes the answer, not the choice of the simulator.
        (them, [&[(None, 600, you)], &[]], "You lose 1-1."),
        (
            you,
            [&[(None, 300, them)], &[(None, 300, them)]],
            "You win 1-1.",
        ),
    ];
    let row = found.results.sides[0].plays[0].clone();
    for side in &mut found.results.sides {
        side.rows.retain(|row| row.selected);
    }
    for (winner, ways, answer) in cases {
        let rating = 500;
        found.results.baits = [[Outcome { rating, winner }; 3]; 3];
        for (side, ways) in found.results.sides.iter_mut().zip(ways) {
            let plays = ways.iter().map(|&(moves, rating, winner)| {
                let mut row = row.clone();
                (row.moves, row.outcome) = (moves, Outcome { rating, winner });
                row
            });
            side.plays = plays.collect();
        }
        assert_eq!(found.answer(), answer);
    }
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
