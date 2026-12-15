use serde::Serialize;
use std::cmp::Ordering;

const HARD_WIN: i32 = 700;
const MIN_COUNTER_MEAN_POINTS: f64 = 0.45;
const MAX_CYCLES: usize = 10;

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub hard_pairs: usize,
    pub pairs: usize,
    pub cycles: Vec<Cycle>,
    pub cycle_count: u64,
    pub hard_cycles: u64,
    pub cycle_exposure: Option<f64>,
    pub threats: Vec<Threat>,
    pub counts: Vec<Counts>,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub wins: usize,
    pub hard_wins: usize,
    pub hard_losses: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub ids: [String; 3],
    pub ratings: [i32; 3],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Threat {
    pub id: String,
    pub pressure: f64,
    pub counters: usize,
}

pub fn metrics(rows: &[String], matrix: &[Vec<i32>]) -> Summary {
    let n = rows.len();
    let mut summary = Summary {
        counts: vec![Counts::default(); n],
        ..Summary::default()
    };
    if n < 2 {
        return summary;
    }

    let mut half_points = vec![0usize; n];
    let mut wins_by_severity = vec![Vec::new(); 501];
    for i in 0..n {
        for j in i + 1..n {
            summary.pairs += 1;
            let (winner, loser) = match matrix[i][j].cmp(&matrix[j][i]) {
                Ordering::Greater => (i, j),
                Ordering::Less => (j, i),
                Ordering::Equal => {
                    half_points[i] += 1;
                    half_points[j] += 1;
                    continue;
                }
            };
            let rating = matrix[winner][loser];
            half_points[winner] += 2;
            summary.counts[winner].wins += 1;
            if rating >= HARD_WIN {
                summary.counts[winner].hard_wins += 1;
                summary.counts[loser].hard_losses += 1;
                summary.hard_pairs += 1;
            }
            let severity = (rating.clamp(500, 1000) - 500) as usize;
            wins_by_severity[severity].push((winner, loser));
        }
    }

    let opponents = (n - 1) as f64;
    let mean_points: Vec<_> = half_points
        .into_iter()
        .map(|points| points as f64 / (2.0 * opponents))
        .collect();
    let mut counters = vec![0; n];
    for &(winner, loser) in wins_by_severity.iter().flatten() {
        if mean_points[winner] >= MIN_COUNTER_MEAN_POINTS {
            counters[loser] += 1;
        }
    }
    for (i, id) in rows.iter().enumerate() {
        let w = mean_points[i];
        let h = summary.counts[i].hard_wins as f64 / opponents;
        let c = counters[i] as f64 / opponents;
        let pressure = (2.0 * w - 1.0).max(0.0) * (1.0 + h) / 2.0 * (1.0 - c);
        summary.threats.push(Threat {
            id: id.clone(),
            pressure,
            counters: counters[i],
        });
    }
    summary
        .threats
        .sort_by(|a, b| b.pressure.total_cmp(&a.pressure));
    count_cycles_by_weakest_edge(rows, matrix, &wins_by_severity, &mut summary);
    summary
}

fn count_cycles_by_weakest_edge(
    rows: &[String],
    matrix: &[Vec<i32>],
    wins_by_severity: &[Vec<(usize, usize)>],
    summary: &mut Summary,
) {
    let mut severity_sum = 0u64;
    let mut beats = vec![vec![0u64; rows.len().div_ceil(64)]; rows.len()];
    let mut loses_to = beats.clone();
    for &(a, b) in wins_by_severity.iter().rev().flatten() {
        for (word, (&wins, &losses)) in beats[b].iter().zip(&loses_to[a]).enumerate() {
            let mut closing_vertices = wins & losses;
            let count = u64::from(closing_vertices.count_ones());
            summary.cycle_count += count;
            if matrix[a][b] >= HARD_WIN {
                summary.hard_cycles += count;
            }
            severity_sum += count * (matrix[a][b].clamp(500, 1000) - 500) as u64;
            while closing_vertices != 0 && summary.cycles.len() < MAX_CYCLES {
                let c = word * 64 + closing_vertices.trailing_zeros() as usize;
                closing_vertices &= closing_vertices - 1;
                let [i, j, k] = if a < b && a < c {
                    [a, b, c]
                } else if b < c {
                    [b, c, a]
                } else {
                    [c, a, b]
                };
                summary.cycles.push(Cycle {
                    ids: [i, j, k].map(|idx| rows[idx].clone()),
                    ratings: [matrix[i][j], matrix[j][k], matrix[k][i]],
                });
            }
        }
        beats[a][b / 64] |= 1 << (b % 64);
        loses_to[b][a / 64] |= 1 << (a % 64);
    }
    let n = rows.len() as u64;
    if n >= 3 {
        let triples = n * (n - 1) * (n - 2) / 6;
        summary.cycle_exposure = Some(severity_sum as f64 / (500 * triples) as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_pair_once_and_keeps_close_wins() {
        let rows = ["a", "b", "c", "d"].map(String::from);
        let result = metrics(
            &rows,
            &[
                vec![999, 699, 500, 299],
                vec![300, 999, 500, 700],
                vec![499, 500, 999, 500],
                vec![700, 300, 500, 999],
            ],
        );
        assert_eq!(result.pairs, 6);
        assert_eq!(result.hard_pairs, 2);
        let counts: Vec<_> = result
            .counts
            .iter()
            .map(|row| (row.wins, row.hard_wins, row.hard_losses))
            .collect();
        assert_eq!(counts, [(2, 0, 1), (1, 1, 0), (0, 0, 0), (1, 1, 1)]);
    }

    #[test]
    fn no_opponents_means_no_pressure_estimate() {
        for n in 0..=1 {
            let result = metrics(&vec!["a".into(); n], &vec![vec![500; n]; n]);
            assert_eq!(result.counts.len(), n);
            assert_eq!(result.pairs, 0);
            assert!(result.threats.is_empty());
            assert!(result.cycles.is_empty());
        }
    }

    #[test]
    fn a_counter_with_exactly_45_percent_qualifies() {
        let rows: Vec<_> = (0..11).map(|i| i.to_string()).collect();
        let mut matrix = vec![vec![500; 11]; 11];
        for (winner, loser) in [(1, 0), (2, 1), (3, 1)] {
            matrix[winner][loser] = 600;
            matrix[loser][winner] = 400;
        }
        let result = metrics(&rows, &matrix);
        assert_eq!(
            result
                .threats
                .iter()
                .find(|t| t.id == "0")
                .unwrap()
                .counters,
            1
        );
    }

    #[test]
    fn pressure_weights_draws_and_counts_only_viable_winners() {
        let rows = ["a", "b", "c", "d", "e", "f", "g"].map(String::from);
        let mut matrix = vec![vec![500; 7]; 7];
        for (winner, loser, rating) in [
            (0, 1, 700),
            (0, 2, 700),
            (0, 3, 501),
            (5, 0, 500),
            (6, 0, 600),
            (1, 6, 501),
            (2, 6, 501),
        ] {
            matrix[winner][loser] = rating;
            matrix[loser][winner] = 999 - rating;
        }
        let result = metrics(&rows, &matrix);
        let a = result.threats.iter().find(|t| t.id == "a").unwrap();
        assert_eq!(a.counters, 1);
        assert!((a.pressure - 5.0 / 54.0).abs() < 1e-12);
        assert!(
            result
                .threats
                .windows(2)
                .all(|pair| pair[0].pressure >= pair[1].pressure)
        );
    }

    #[test]
    fn ranks_cycles_by_the_weakest_win_and_keeps_the_direction() {
        let rows = ["a", "b", "c", "d"].map(String::from);
        let result = metrics(
            &rows,
            &[
                vec![500, 500, 198, 740],
                vec![499, 500, 999, 500],
                vec![801, 0, 500, 282],
                vec![259, 500, 717, 500],
            ],
        );
        assert_eq!(result.cycles.len(), 2);
        assert_eq!(result.hard_cycles, 1);
        assert_eq!(result.cycle_exposure, Some(217.0 / 2000.0));
        assert_eq!(result.cycles[0].ids, ["a", "d", "c"]);
        assert_eq!(result.cycles[0].ratings, [740, 717, 801]);
        assert_eq!(result.cycles[1].ids, ["a", "b", "c"]);
        assert_eq!(result.cycles[1].ratings, [500, 999, 801]);
    }

    #[test]
    fn reports_ten_distinct_examples_even_when_many_cycles_tie() {
        let rows: Vec<_> = (0..82).map(|i| i.to_string()).collect();
        let mut matrix = vec![vec![500; 82]; 82];
        matrix[68][69] = 720;
        matrix[69][68] = 280;
        for i in 70..82 {
            matrix[69][i] = 730;
            matrix[i][69] = 270;
            matrix[i][68] = 750;
            matrix[68][i] = 250;
        }
        let result = metrics(&rows, &matrix);
        assert_eq!(result.cycles.len(), 10);
        assert_eq!(result.cycle_count, 12);
        assert_eq!(result.hard_cycles, 12);
        assert_eq!(result.cycle_exposure, Some(2640.0 / (500.0 * 88560.0)));
        for (index, cycle) in result.cycles.iter().enumerate() {
            assert_eq!(
                cycle.ids,
                ["68".into(), "69".into(), (70 + index).to_string()]
            );
            assert_eq!(cycle.ratings, [720, 730, 750]);
        }
        assert_eq!(result.hard_pairs, 25);
        assert_eq!(result.pairs, 3321);
    }
}
