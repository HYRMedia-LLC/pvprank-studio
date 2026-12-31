pub mod alternates;
mod battles;
mod forecast;
pub mod matchups;
mod metrics;
mod official;
mod targets;

#[cfg(test)]
#[path = "../../formats/tests/support/mod.rs"]
mod support;

pub use battles::{Battles, Field};
pub use official::{Rankings, Role, Scored};
pub use targets::{Balance, Band, Target};

pub use forecast::{Forecast, State};

pub use metrics::{CONTENDERS, Cycle, Threat};
use pvpoke_rust::{
    damage::Type,
    gamemaster::GameMaster,
    ranker::{self, Config, Matrix, RunObserver, RunOptions},
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use studio_formats::{Draft, engine_error, form_name, setup, snapshot};

pub const METHOD: &str = "quick-v3";
/// Methods of saved revisions that this build can open. A revision keeps only rules, so an older
/// method does not change them. `quick-v2` had a ranking of its own and did not use the official
/// moves. `quick-v1` measured the balance of every eligible form.
pub const METHODS: &[&str] = &[METHOD, "quick-v2", "quick-v1"];
pub const ENGINE: &str = "69cf72600c1e9d140761689ee56e8132c5bb73f9";
/// Engine pins that this version opens. A revision keeps only rules, so an older pin does not change
/// them. `7c1e1e33` and the pins before it select other moves for the Megas of a custom cup. Each
/// other matchup is the same. Compare results before adding a pin.
pub const ENGINES: &[&str] = &[
    ENGINE,
    "72a8a01f3c8cea17d56ce05aa1d466b5d39be2c3",
    "99f476e8049d67db436f603823831f5c975e3332",
    "eb44cf5e7bf0badfcb459b90072674bc3a13a8b6",
    "58af071b50dcb52f8e4b6a6c1220877e789420a6",
    "7c1e1e33b4cabeb5e0101f467ded1f1f50554f89",
    "78595dbacfe1940bea340514d87663f4d7623743",
    "f61b7a786a82c71b96d68f84e7e2e6ab20864159",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub types: Vec<String>,
    pub moves: Vec<String>,
    pub fast_options: Vec<String>,
    pub charged_options: Vec<String>,
    /// The options that need an Elite TM, or that only an event gave.
    pub elite_moves: Vec<String>,
    /// The options that PvPoke lists as legacy. No TM teaches them.
    pub legacy_moves: Vec<String>,
    /// The official Overall score. A form without a score has no official rank.
    pub score: Option<f64>,
    pub wins: usize,
    pub hard_wins: usize,
    pub hard_losses: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub balance: Balance,
    pub rankings: Rankings,
    /// The forms in the order of the official Overall ranking, then the eligible forms without
    /// a rank. The matrix has the same order.
    pub rows: Vec<Entry>,
    pub forecast: Forecast,
    /// How many of the strongest forms the measures below and the balance describe.
    pub measured: usize,
    pub hard_pairs: usize,
    pub pairs: usize,
    pub cycles: Vec<Cycle>,
    pub cycle_count: u64,
    pub hard_cycles: u64,
    pub cycle_exposure: Option<f64>,
    pub threats: Vec<Threat>,
    pub variety: Variety,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matrix: Vec<Vec<i32>>,
}

/// How varied the measured forms are. This is a count, not a target.
#[derive(Debug, Serialize)]
pub struct Variety {
    /// Each Pokédex number counts once.
    pub species: usize,
    /// The most common type first. A form with two types counts for both.
    pub types: Vec<TypeCount>,
}

#[derive(Debug, Serialize)]
pub struct TypeCount {
    pub name: String,
    pub forms: usize,
}

fn variety(gm: &GameMaster, measured: &[Threat]) -> Variety {
    let forms = || measured.iter().filter_map(|t| gm.pokemon_by_id(&t.id));
    let mut types: Vec<_> = Type::ALL
        .iter()
        .filter(|t| **t != Type::None)
        .map(|t| TypeCount {
            name: t.as_str().to_owned(),
            forms: forms().filter(|p| p.types.contains(t)).count(),
        })
        .filter(|t| t.forms > 0)
        .collect();
    types.sort_by_key(|t| std::cmp::Reverse(t.forms));
    Variety {
        species: forms().map(|p| p.dex).collect::<HashSet<_>>().len(),
        types,
    }
}

impl Report {
    /// The official Overall rank of the form in row `index`.
    pub fn rank(&self, index: usize) -> Option<usize> {
        (index < self.rankings.overall.len()).then_some(index + 1)
    }
}

fn align(ids: &[String], raw: &Matrix) -> Result<Vec<Vec<i32>>, String> {
    let n = ids.len();
    if n < 2 {
        return Err("Select at least two eligible forms to compare matchups.".into());
    }
    if raw.rows != raw.cols
        || raw.rows.len() != n
        || raw.ratings.len() != n
        || raw.ratings.iter().any(|row| row.len() != n)
        || ids.iter().collect::<HashSet<_>>().len() != n
    {
        return Err("The battle matrix does not cover the ranked field exactly once.".into());
    }
    let positions: HashMap<_, _> = raw.rows.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let order = ids
        .iter()
        .map(|id| {
            positions
                .get(id)
                .copied()
                .ok_or_else(|| format!("Missing battle results for {id}."))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(order
        .iter()
        .map(|&a| order.iter().map(|&b| raw.ratings[a][b]).collect())
        .collect())
}

/// The battles between the forms of `config`, without a ranking.
struct Battle {
    ids: Vec<String>,
    moves: Vec<Vec<String>>,
    matrix: Vec<Vec<i32>>,
}

fn battle(gm: &GameMaster, config: &Config) -> Result<Battle, String> {
    battle_observed(gm, config, None)
}

fn battle_observed(
    gm: &GameMaster,
    config: &Config,
    observer: Option<&dyn RunObserver>,
) -> Result<Battle, String> {
    let result = ranker::run_observed(
        gm,
        config,
        RunOptions {
            matrix: true,
            ..RunOptions::default()
        },
        observer,
    )
    .map_err(|e| engine_error(&e))?;
    let scenario = result
        .scenarios
        .into_iter()
        .next()
        .ok_or("The engine returned no scenario.")?;
    let raw = scenario.matrix.ok_or("The engine returned no matchups.")?;
    let (ids, moves): (Vec<_>, Vec<_>) = scenario
        .entries
        .into_iter()
        .map(|e| (e.species_id, e.moveset.ids))
        .unzip();
    let matrix = align(&ids, &raw)?;
    Ok(Battle { ids, moves, matrix })
}

/// The official rankings of a cup, and the matchups and balance of all its eligible forms.
pub fn analyze(draft: &Draft) -> Result<Report, String> {
    analyze_observed(draft, None)
}

struct Cancellation<F> {
    requested: F,
    stopped: AtomicBool,
}

impl<F: Fn() -> bool + Sync> RunObserver for Cancellation<F> {
    fn canceled(&self) -> bool {
        // A worker can abandon a row. The collector must then stop, even for a one-time request.
        if (self.requested)() {
            self.stopped.store(true, Ordering::Relaxed);
        }
        self.stopped.load(Ordering::Relaxed)
    }

    fn progress(&self, _: &str, _: usize, _: usize) {}
}

/// Return no report if the rules change before or during the analysis.
pub fn analyze_until(
    draft: &Draft,
    canceled: impl Fn() -> bool + Sync,
) -> Result<Option<Report>, String> {
    let observer = Cancellation {
        requested: canceled,
        stopped: AtomicBool::new(false),
    };
    if observer.canceled() {
        return Ok(None);
    }
    let result = analyze_observed(draft, Some(&observer));
    if observer.canceled() {
        return Ok(None);
    }
    result.map(Some)
}

fn analyze_observed(draft: &Draft, observer: Option<&dyn RunObserver>) -> Result<Report, String> {
    let gm = snapshot()?;
    let (rankings, battles) = std::thread::scope(|scope| {
        let rankings = scope.spawn(|| official::rankings(gm, draft, observer));
        let battles = battle_observed(gm, &setup(gm, draft)?, observer);
        let rankings = rankings
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        Ok::<_, String>((rankings?, battles?))
    })?;
    let scores: HashMap<&str, (usize, Option<f64>)> = rankings
        .overall
        .iter()
        .enumerate()
        .map(|(i, entry)| (entry.id.as_str(), (i, Some(entry.score))))
        .collect();
    let rank = |id: &String| scores.get(id.as_str()).map(|(rank, _)| *rank);
    let mut order: Vec<_> = (0..battles.ids.len()).collect();
    order.sort_by_key(|i| rank(&battles.ids[*i]).unwrap_or(usize::MAX));
    if order.iter().filter_map(|i| rank(&battles.ids[*i])).count() != rankings.overall.len() {
        return Err("The official ranking has a form that cannot enter the cup.".into());
    }
    let ids: Vec<_> = order.iter().map(|i| battles.ids[*i].clone()).collect();
    let matrix: Vec<Vec<_>> = order
        .iter()
        .map(|a| order.iter().map(|b| battles.matrix[*a][*b]).collect())
        .collect();
    let summary = metrics::metrics(&ids, &matrix);
    let rows = ids
        .into_iter()
        .zip(&order)
        .zip(&summary.counts)
        .map(|((id, i), counts)| {
            let form = gm
                .pokemon_by_id(&id)
                .ok_or_else(|| format!("Unknown ranked form {id}."))?;
            let types = form
                .types
                .into_iter()
                .filter(|t| *t != Type::None)
                .map(|t| t.as_str().to_owned())
                .collect();
            Ok(Entry {
                score: scores.get(id.as_str()).and_then(|(_, score)| *score),
                name: form_name(&id),
                types,
                moves: battles.moves[*i].clone(),
                fast_options: form.fast_moves.clone(),
                charged_options: form.charged_moves.clone(),
                elite_moves: form.elite_moves.clone(),
                legacy_moves: form.legacy_moves.clone(),
                wins: counts.wins,
                hard_wins: counts.hard_wins,
                hard_losses: counts.hard_losses,
                id,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Report {
        balance: summary.balance(),
        rankings,
        rows,
        forecast: forecast::forecast(&matrix),
        matrix,
        measured: summary.measured,
        variety: variety(gm, &summary.threats),
        hard_pairs: summary.hard_pairs,
        pairs: summary.pairs,
        threats: summary.threats,
        cycles: summary.cycles,
        cycle_count: summary.cycle_count,
        hard_cycles: summary.hard_cycles,
        cycle_exposure: summary.cycle_exposure,
    })
}

/// The balance that `analyze` gives when each side has `shields`.
pub fn balance_at(draft: &Draft, shields: i32) -> Result<Balance, String> {
    let gm = snapshot()?;
    let draft = Draft {
        shields,
        ..draft.clone()
    };
    let battles = battle(gm, &setup(gm, &draft)?)?;
    Ok(metrics::metrics(&battles.ids, &battles.matrix).balance())
}

/// The balance that `analyze` gives at 0, 1 and 2 shields per side.
pub fn shield_balances(draft: &Draft) -> Result<[Balance; 3], String> {
    let at = |shields| balance_at(draft, shields);
    Ok([at(0)?, at(1)?, at(2)?])
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change<'a> {
    pub id: &'a str,
    pub old_rank: Option<usize>,
    pub new_rank: Option<usize>,
}

pub fn compare<'a>(before: &'a Report, after: &'a Report) -> Vec<Change<'a>> {
    let (before, after) = (&before.rankings, &after.rankings);
    let (before, after) = (before.compared_with(after), after.compared_with(before));
    let mut ranks: std::collections::BTreeMap<&str, (Option<usize>, Option<usize>)> =
        std::collections::BTreeMap::new();
    for (i, row) in before.overall.iter().enumerate() {
        ranks.entry(&row.id).or_default().0 = Some(i + 1);
    }
    for (i, row) in after.overall.iter().enumerate() {
        ranks.entry(&row.id).or_default().1 = Some(i + 1);
    }
    ranks
        .into_iter()
        .filter_map(|(id, (old_rank, new_rank))| {
            (old_rank != new_rank).then_some(Change {
                id,
                old_rank,
                new_rank,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_row_can_stop_the_matrix_the_official_ranking_or_the_comparison() {
        struct StopAfterRow {
            scenario: &'static str,
            runs: AtomicUsize,
        }
        impl RunObserver for StopAfterRow {
            fn canceled(&self) -> bool {
                self.runs.load(Ordering::Relaxed) == 0
            }

            fn progress(&self, scenario: &str, done: usize, _: usize) {
                if scenario == self.scenario && done == 1 {
                    self.runs.fetch_sub(1, Ordering::Relaxed);
                }
            }
        }

        let draft = studio_formats::official_draft(snapshot().unwrap(), "gymbreakers").unwrap();
        for (scenario, runs) in [("custom", 1), ("leads", 1), ("leads", 2)] {
            let observer = StopAfterRow {
                scenario,
                runs: AtomicUsize::new(runs),
            };
            assert_eq!(
                analyze_observed(&draft, Some(&observer)).unwrap_err(),
                ranker::Error::Canceled.to_string()
            );
        }
    }

    #[test]
    fn one_stop_request_is_final_and_a_new_run_has_the_complete_report() {
        let draft = studio_formats::official_draft(snapshot().unwrap(), "gymbreakers").unwrap();
        let checks = AtomicUsize::new(0);
        let stopped = analyze_until(&draft, || checks.fetch_add(1, Ordering::Relaxed) == 32);
        assert!(stopped.unwrap().is_none());

        let expected = analyze(&draft).unwrap();
        let actual = analyze_until(&draft, || false).unwrap().unwrap();
        assert_eq!(
            serde_json::to_vec(&actual).unwrap(),
            serde_json::to_vec(&expected).unwrap()
        );
        let custom = Rankings::default();
        for role in Role::ALL {
            assert_eq!(
                actual.rankings.compared_with(&custom).list(role),
                expected.rankings.compared_with(&custom).list(role)
            );
        }
        let invalid = Draft { cp: -1, ..draft };
        assert_eq!(
            analyze_until(&invalid, || false).unwrap_err(),
            analyze(&invalid).unwrap_err()
        );
    }

    #[test]
    fn both_axes_follow_rank_order_and_malformed_matrices_fail() {
        let ids = ["a".into(), "b".into()];
        let mut matrix = Matrix {
            rows: ids.to_vec(),
            cols: ids.to_vec(),
            ratings: vec![vec![501, 778], vec![221, 499]],
        };
        assert_eq!(
            align(&["b".into(), "a".into()], &matrix).unwrap(),
            [[499, 221], [778, 501]]
        );
        assert!(align(&["b".into(), "b".into()], &matrix).is_err());
        assert!(align(&["a".into(), "c".into()], &matrix).is_err());
        matrix.ratings[0].pop();
        assert!(align(&ids, &matrix).is_err());
    }
}
