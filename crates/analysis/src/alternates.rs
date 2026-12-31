//! The alternate scenarios of one matchup: the results with other moves, other baits and other ways to play.

use super::{matchups, metrics::HARD_WIN};
use pvpoke_rust::{
    alternates::{self, Alternates, Side},
    battle::Battle,
    pokemon::{Arena, Play, Pokemon, select_moveset},
    ranker,
    teamranker::rating,
};
use studio_formats::{Draft, capital, engine_error, form_name, setup, snapshot, thousands};

pub use pvpoke_rust::alternates::{Moveset, Outcome, Row};

/// The most battles of a run. Few matchups have more.
const LIMIT: usize = 100_000;

/// The names of the bait modes. The last mode also makes the opponent shield.
pub const BAITS: [&str; alternates::BAIT_MODES] = ["Off", "Selective", "Always works"];

/// The IDs of the charged moves to use while the other side has shields and after that. `None` is the choice of the
/// simulator.
pub type Way = Option<[&'static str; 2]>;

/// The name of a way to play.
pub fn way_name(way: Way) -> String {
    match way {
        None => "Simulator's choice".into(),
        Some([a, b]) if a == b => format!("{} first", capital(a)),
        Some([a, b]) => format!("{}, then {}", capital(a), capital(b)),
    }
}

/// A matchup of a cup, with the moves, the baits and the ways to play that the designer selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Matchup {
    /// The ID of your form, then the ID of the opponent.
    pub forms: [String; 2],
    /// The shields of each side.
    pub shields: i32,
    /// `None` keeps the moves of the matchup analysis.
    pub moves: [Option<Moveset<'static>>; 2],
    /// `None` keeps the baits of the matchup analysis.
    pub baits: Option<[usize; 2]>,
    /// The ways to play. Each one uses moves of the selected moveset.
    pub plays: [Way; 2],
}

/// The results of a `Matchup`. Each rating is the one of your form.
#[derive(Clone, Debug)]
pub struct Scenarios {
    /// The matchup that ran.
    pub matchup: Matchup,
    /// The selected baits.
    pub baits: [usize; 2],
    pub results: Alternates<'static>,
}

/// Leaves the charged moves that a draft can fix. The pool of the engine also has Return and Frustration. A run
/// adds the selected moveset when the pool does not have its moves.
fn keep_permitted_moves(p: &mut Pokemon) {
    let mut pool = std::mem::take(&mut p.charged_move_pool);
    pool.retain(|&m| p.data.charged_moves.iter().any(|id| id == p.mv(m).id()));
    p.charged_move_pool = pool;
}

/// Plays `matchup` with each permitted moveset, each bait and each way to play of both forms.
pub fn run(draft: &Draft, matchup: &Matchup) -> Result<Scenarios, String> {
    let gm = snapshot()?;
    let forms = ranker::pokemon(gm, &setup(gm, draft)?).map_err(|e| engine_error(&e))?;
    let league = Arena::new(draft.cp, f64::from(draft.level_cap));
    let prepare = |k: usize| {
        let id = &matchup.forms[k];
        let form = forms.iter().find(|p| p.species_id == *id);
        let mut p = form
            .cloned()
            .ok_or_else(|| format!("No battles for {id}."))?;
        if let Some(moves) = &matchup.moves[k] {
            // The extra charged move of a Mega stays. An empty slot refuses a move for the other one.
            let extra = std::mem::take(&mut p.charged_moves).get(2);
            select_moveset(&mut p, Some(moves.fast), Some(&moves.charged), &league)
                .map_err(|e| e.to_string())?;
            if extra.is_some() {
                p.charged_moves.set(2, extra);
            }
        }
        if let Some(way) = matchup.plays[k] {
            let slot = |id: &str| {
                let mut slots = p.charged_moves.iter();
                slots
                    .position(|m| m.is_some_and(|m| p.mv(m).id() == id))
                    .ok_or_else(|| format!("{} does not have {}.", p.species_name, capital(id)))
            };
            let [shielded, open] = way.map(slot);
            p.play = Some(Play {
                shielded: shielded?,
                open: open?,
            });
        }
        // The selection adds a move that is not in the pool.
        keep_permitted_moves(&mut p);
        if let Some(baits) = matchup.baits {
            p.bait_shields = baits[k] as i32;
        }
        p.set_shields(matchup.shields);
        Ok::<_, String>(p)
    };
    let pair = [prepare(0)?, prepare(1)?];
    let mut battle = Battle::new();
    (battle.cp, battle.level_cap) = (league.cp, league.level_cap);
    let results =
        alternates::run(&battle, &pair, LIMIT, rating, |_, _| Ok(())).map_err(|e| e.to_string())?;
    Ok(Scenarios {
        matchup: matchup.clone(),
        baits: pair.map(|p| p.bait_shields as usize),
        results,
    })
}

/// The result of your form, with the shapes and the colors of the matchup grid. At 300, the opponent has 699 or 700
/// and the rating does not tell which, so a hard loss at 300 shows as a loss.
pub fn grade(Outcome { rating, winner }: Outcome) -> matchups::Outcome {
    match winner {
        None => matchups::Outcome::Tie,
        Some(0) if rating >= HARD_WIN => matchups::Outcome::HardWin,
        Some(0) => matchups::Outcome::Win,
        Some(_) if rating < 1000 - HARD_WIN => matchups::Outcome::HardLoss,
        Some(_) => matchups::Outcome::Loss,
    }
}

impl Scenarios {
    /// The result with the selected moves and baits.
    pub fn selected(&self) -> Outcome {
        self.results.baits[self.baits[0]][self.baits[1]]
    }

    /// Whether another bait changes the rating of the selected moves.
    pub fn baits_matter(&self) -> bool {
        let selected = self.selected().rating;
        let mut all = self.results.baits.iter().flatten();
        all.any(|outcome| outcome.rating != selected)
    }

    /// Whether the panel lists the ways to play of `side`: one of them changes the result, or the designer selected
    /// one and can go back to the choice of the simulator.
    pub fn lists_ways(&self, side: usize) -> bool {
        let plays = &self.results.sides[side].plays;
        self.matchup.plays[side].is_some()
            || plays.windows(2).any(|two| two[0].outcome != two[1].outcome)
    }

    /// The end of the answer when a way to play changes the winner. The plays of a side have its best way first.
    fn changing_way(&self) -> Option<String> {
        let find = |side: usize, winner: usize| {
            let plays = self.results.sides[side].plays.iter();
            let mut ways = plays.filter(|p| p.moves.is_some() && p.outcome.winner == Some(winner));
            let way = if side == winner {
                ways.next()
            } else {
                ways.next_back()
            };
            way.map(|p| way_name(p.moves))
        };
        if self.selected().winner != Some(0) {
            return find(0, 0).map(|way| format!(", but you win with {way}."));
        }
        let theirs = find(1, 1).map(|way| format!(", but you lose if they use {way}."));
        theirs.or_else(|| find(0, 1).map(|way| format!(", but you lose with {way}.")))
    }

    /// One sentence that tells what changes the winner.
    pub fn answer(&self) -> String {
        let shields = self.matchup.shields;
        let winner = self.selected().winner;
        let won = winner == Some(0);
        let verb = match winner {
            Some(0) => "win",
            Some(_) => "lose",
            None => "tie",
        };
        let result = format!("You {verb} {shields}-{shields}");
        if let Some(what) = self.changing_way() {
            return result + &what;
        }
        // After a win, the movesets of the opponent tell what makes it a loss.
        let side = usize::from(won);
        let whose = ["your", "their"][side];
        let rows = self.results.sides[side].rows.iter();
        let others: Vec<_> = rows.filter(|row| !row.selected).collect();
        let changing = others.iter().filter(|row| row.outcome.winner == Some(side));
        let (all, some) = (others.len(), changing.count());
        let count = |n: usize| thousands(n as i32);
        let baits = || self.results.baits.iter().flatten();
        let what = match (won, all, some) {
            (false, 1, 1) => ", but your other moveset wins.".into(),
            (true, 1, 1) => ", but their other moveset beats you.".into(),
            (_, _, 1..) => {
                let verb = match (won, some) {
                    (false, 1) => "wins",
                    (false, _) => "win",
                    (true, 1) => "beats you",
                    (true, _) => "beat you",
                };
                format!(
                    ", but {} of {whose} {} other movesets {verb}.",
                    count(some),
                    count(all)
                )
            }
            (false, ..) if baits().any(|outcome| outcome.winner == Some(0)) => {
                ", but other baits win.".into()
            }
            (true, ..) if baits().any(|outcome| outcome.winner == Some(1)) => {
                ", but you lose with other baits.".into()
            }
            (_, 0, _) => ".".into(),
            (false, 1, _) => ". Your other moveset does not win.".into(),
            (true, 1, _) => ". Their other moveset does not beat you.".into(),
            (false, ..) => format!(". None of your {} other movesets win.", count(all)),
            (true, ..) => format!(". None of their {} other movesets beat you.", count(all)),
        };
        result + &what
    }

    /// Why the run does not have all combinations.
    pub fn notices(&self) -> Vec<String> {
        let kept = |side: &Side| side.rows.len() < side.movesets;
        let sides = self.results.sides.iter();
        let notices: Vec<_> = (sides.clone().zip(&self.matchup.forms))
            .filter(|(side, _)| kept(side))
            .map(|(_, id)| {
                format!(
                    "{} has too many movesets to compare, so it keeps its selected moves.",
                    form_name(id)
                )
            })
            .collect();
        if notices.is_empty() && sides.flat_map(|s| &s.rows).any(|row| row.beats.is_none()) {
            return vec!["This matchup has too many combinations, so the moves of one side change at a time.".into()];
        }
        notices
    }
}
