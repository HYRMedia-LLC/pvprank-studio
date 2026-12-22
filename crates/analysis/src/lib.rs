mod battles;
mod forecast;
mod metrics;
mod targets;

pub use battles::{Battles, Field};
pub use targets::{Balance, Band, Target};

pub use forecast::{Forecast, State};

pub use metrics::{CONTENDERS, Cycle, Threat};
use pvpoke_rust::{
    damage::Type,
    ranker::{self, Matrix, RunOptions},
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use studio_formats::{Draft, setup, snapshot};

pub const METHOD: &str = "quick-v2";
/// Methods of saved revisions that this build can open. A revision keeps only rules, so an older
/// method does not change them. `quick-v1` measured the balance of every eligible form.
pub const METHODS: &[&str] = &[METHOD, "quick-v1"];
pub const ENGINE: &str = "78595dbacfe1940bea340514d87663f4d7623743";
/// Engine pins with the same results for this method. Compare results before adding a pin.
pub const ENGINES: &[&str] = &[ENGINE, "f61b7a786a82c71b96d68f84e7e2e6ab20864159"];
pub const DATA_SHA256: &str = "68308dc5a862595c6b6a51ab4397201f2e1a1714a3c0609c6e50f1c60e4bf8e1";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub types: Vec<String>,
    pub moves: Vec<String>,
    pub fast_options: Vec<String>,
    pub charged_options: Vec<String>,
    pub rating: i32,
    pub wins: usize,
    pub hard_wins: usize,
    pub hard_losses: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub balance: Balance,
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matrix: Vec<Vec<i32>>,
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

pub fn analyze(draft: &Draft) -> Result<Report, String> {
    evaluate(draft, None)
}

pub fn evaluate(draft: &Draft, subset: Option<Vec<String>>) -> Result<Report, String> {
    let gm = snapshot()?;
    let mut config = setup(gm, draft)?;
    if let Some(mut ids) = subset {
        if let Some(allowed) = config.species.take() {
            let allowed: HashSet<_> = allowed.into_iter().collect();
            ids.retain(|id| allowed.contains(id));
        }
        config.species = Some(ids);
    }
    let result =
        ranker::run(gm, &config, RunOptions { matrix: true }).map_err(|e| e.to_string())?;
    let scenario = result
        .scenarios
        .into_iter()
        .next()
        .ok_or("The engine returned no scenario.")?;
    let raw = scenario.matrix.ok_or("The engine returned no matchups.")?;
    let ids: Vec<_> = scenario
        .entries
        .iter()
        .map(|e| e.species_id.clone())
        .collect();
    let aligned = align(&ids, &raw)?;
    let summary = metrics::metrics(&ids, &aligned);
    let counts = metrics::counts(&aligned);
    let rows = scenario
        .entries
        .into_iter()
        .zip(counts)
        .map(|(e, c)| {
            let form = gm
                .pokemon_by_id(&e.species_id)
                .ok_or_else(|| format!("Unknown ranked form {}.", e.species_id))?;
            let types = form
                .types
                .into_iter()
                .filter(|t| *t != Type::None)
                .map(|t| t.as_str().to_owned())
                .collect();
            Ok(Entry {
                id: e.species_id,
                name: e.species_name,
                types,
                moves: e.moveset.ids,
                fast_options: form.fast_moves.clone(),
                charged_options: form.charged_moves.clone(),
                rating: e.rating,
                wins: c.wins,
                hard_wins: c.hard_wins,
                hard_losses: c.hard_losses,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Report {
        balance: summary.balance(),
        rows,
        forecast: forecast::forecast(&aligned),
        matrix: aligned,
        measured: summary.measured,
        hard_pairs: summary.hard_pairs,
        pairs: summary.pairs,
        threats: summary.threats,
        cycles: summary.cycles,
        cycle_count: summary.cycle_count,
        hard_cycles: summary.hard_cycles,
        cycle_exposure: summary.cycle_exposure,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change<'a> {
    pub id: &'a str,
    pub old_rank: Option<usize>,
    pub new_rank: Option<usize>,
}

pub fn compare<'a>(before: &'a Report, after: &'a Report) -> Vec<Change<'a>> {
    let mut ranks: std::collections::BTreeMap<&str, (Option<usize>, Option<usize>)> =
        std::collections::BTreeMap::new();
    for (i, row) in before.rows.iter().enumerate() {
        ranks.entry(&row.id).or_default().0 = Some(i + 1);
    }
    for (i, row) in after.rows.iter().enumerate() {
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
