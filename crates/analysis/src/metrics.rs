use super::Balance;
use serde::Serialize;
use std::cmp::Ordering;

pub(super) const HARD_WIN: i32 = 700;
const MIN_COUNTER_MEAN_POINTS: f64 = 0.45;
const MAX_CYCLES: usize = 10;

/// The balance goals describe the strongest forms. A weak form that nobody picks loses by a
/// wide margin to most of the field, so an open cup could never meet the goals with it.
pub const CONTENDERS: usize = 200;

/// The measures of a field, without the forms outside `CONTENDERS`.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub measured: usize,
    pub hard_pairs: usize,
    pub pairs: usize,
    pub cycles: Vec<Cycle>,
    pub cycle_count: u64,
    pub hard_cycles: u64,
    pub cycle_exposure: Option<f64>,
    pub threats: Vec<Threat>,
}

impl Summary {
    /// The balance of a field with at least two forms.
    pub fn balance(&self) -> Balance {
        Balance::assess(
            self.hard_pairs as f64 / self.pairs as f64,
            self.threats[0].pressure,
            self.cycle_exposure,
        )
    }
}

#[derive(Clone, Debug, Default)]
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

/// Points of `a` against `b`: two for a win and one for a draw.
pub fn points(matrix: &[Vec<i32>], a: usize, b: usize) -> usize {
    match matrix[a][b].cmp(&matrix[b][a]) {
        Ordering::Greater => 2,
        Ordering::Equal => 1,
        Ordering::Less => 0,
    }
}

/// The wins and losses of each form against the whole field.
pub fn counts(matrix: &[Vec<i32>]) -> Vec<Counts> {
    let mut counts = vec![Counts::default(); matrix.len()];
    for i in 0..matrix.len() {
        for j in 0..matrix.len() {
            if i != j && matrix[i][j] > matrix[j][i] {
                counts[i].wins += 1;
                if matrix[i][j] >= HARD_WIN {
                    counts[i].hard_wins += 1;
                    counts[j].hard_losses += 1;
                }
            }
        }
    }
    counts
}

/// The members of `field` with the most points against it, in the order of `field`.
/// `points` has an entry for each row. The form ID decides a tie.
pub fn strongest(rows: &[String], points: &[usize], field: &[usize]) -> Vec<usize> {
    if field.len() <= CONTENDERS {
        return field.to_vec();
    }
    let better = |a: &usize, b: &usize| {
        points[*b]
            .cmp(&points[*a])
            .then_with(|| rows[*a].cmp(&rows[*b]))
    };
    let mut ranked = field.to_vec();
    ranked.select_nth_unstable_by(CONTENDERS, better);
    let last = ranked[..CONTENDERS]
        .iter()
        .copied()
        .max_by(better)
        .expect("CONTENDERS is not zero");
    field
        .iter()
        .copied()
        .filter(|i| better(i, &last).is_le())
        .collect()
}

/// Measures the strongest forms of a complete field.
pub fn metrics(rows: &[String], matrix: &[Vec<i32>]) -> Summary {
    let field: Vec<_> = (0..rows.len()).collect();
    let total = |a: &usize| {
        field
            .iter()
            .filter(|b| *b != a)
            .map(|b| points(matrix, *a, *b))
            .sum()
    };
    let totals: Vec<usize> = field.iter().map(total).collect();
    measure(rows, matrix, &strongest(rows, &totals, &field))
}

/// Measures the forms `field` against each other.
pub fn measure(rows: &[String], matrix: &[Vec<i32>], field: &[usize]) -> Summary {
    let n = field.len();
    let mut summary = Summary {
        measured: n,
        ..Summary::default()
    };
    if n < 2 {
        return summary;
    }

    // The optimizer calls this for many fields. One small block is faster to read than the matrix.
    let block: Vec<i32> = field
        .iter()
        .flat_map(|a| field.iter().map(|b| matrix[*a][*b]))
        .collect();
    let rating = |a: usize, b: usize| block[a * n + b];
    let mut half_points = vec![0usize; n];
    let mut hard_wins = vec![0usize; n];
    let mut wins = Vec::with_capacity(n * (n - 1) / 2);
    for i in 0..n {
        for j in i + 1..n {
            summary.pairs += 1;
            let (winner, loser) = match rating(i, j).cmp(&rating(j, i)) {
                Ordering::Greater => (i, j),
                Ordering::Less => (j, i),
                Ordering::Equal => {
                    half_points[i] += 1;
                    half_points[j] += 1;
                    continue;
                }
            };
            let rating = rating(winner, loser);
            half_points[winner] += 2;
            if rating >= HARD_WIN {
                hard_wins[winner] += 1;
                summary.hard_pairs += 1;
            }
            let severity = (rating.clamp(500, 1000) - 500) as usize;
            wins.push((severity, winner, loser));
        }
    }
    let mut starts = [0usize; 501];
    for (severity, ..) in &wins {
        starts[*severity] += 1;
    }
    let mut start = 0;
    for slot in starts.iter_mut().rev() {
        (*slot, start) = (start, start + *slot);
    }
    // The strongest win comes first. Wins with the same severity keep their order.
    let mut ordered = vec![(0, 0); wins.len()];
    for (severity, winner, loser) in wins {
        ordered[starts[severity]] = (winner, loser);
        starts[severity] += 1;
    }

    let opponents = (n - 1) as f64;
    let mean_points: Vec<_> = half_points
        .into_iter()
        .map(|points| points as f64 / (2.0 * opponents))
        .collect();
    let mut counters = vec![0; n];
    for &(winner, loser) in &ordered {
        if mean_points[winner] >= MIN_COUNTER_MEAN_POINTS {
            counters[loser] += 1;
        }
    }
    for (i, row) in field.iter().enumerate() {
        let w = mean_points[i];
        let h = hard_wins[i] as f64 / opponents;
        let c = counters[i] as f64 / opponents;
        let pressure = (2.0 * w - 1.0).max(0.0) * (1.0 + h) / 2.0 * (1.0 - c);
        summary.threats.push(Threat {
            id: rows[*row].clone(),
            pressure,
            counters: counters[i],
        });
    }
    summary
        .threats
        .sort_by(|a, b| b.pressure.total_cmp(&a.pressure));
    count_cycles_by_weakest_edge(rows, field, rating, &ordered, &mut summary);
    summary
}

fn count_cycles_by_weakest_edge(
    rows: &[String],
    field: &[usize],
    rating: impl Fn(usize, usize) -> i32,
    wins: &[(usize, usize)],
    summary: &mut Summary,
) {
    let mut severity_sum = 0u64;
    let mut beats = vec![vec![0u64; field.len().div_ceil(64)]; field.len()];
    let mut loses_to = beats.clone();
    for &(a, b) in wins {
        for (word, (&wins, &losses)) in beats[b].iter().zip(&loses_to[a]).enumerate() {
            let mut closing_vertices = wins & losses;
            let count = u64::from(closing_vertices.count_ones());
            summary.cycle_count += count;
            if rating(a, b) >= HARD_WIN {
                summary.hard_cycles += count;
            }
            severity_sum += count * (rating(a, b).clamp(500, 1000) - 500) as u64;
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
                    ids: [i, j, k].map(|idx| rows[field[idx]].clone()),
                    ratings: [rating(i, j), rating(j, k), rating(k, i)],
                });
            }
        }
        beats[a][b / 64] |= 1 << (b % 64);
        loses_to[b][a / 64] |= 1 << (a % 64);
    }
    let n = field.len() as u64;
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
        let matrix = vec![
            vec![999, 699, 500, 299],
            vec![300, 999, 500, 700],
            vec![499, 500, 999, 500],
            vec![700, 300, 500, 999],
        ];
        let result = metrics(&rows, &matrix);
        assert_eq!(result.pairs, 6);
        assert_eq!(result.hard_pairs, 2);
        let counts: Vec<_> = counts(&matrix)
            .iter()
            .map(|row| (row.wins, row.hard_wins, row.hard_losses))
            .collect();
        assert_eq!(counts, [(2, 0, 1), (1, 1, 0), (0, 0, 0), (1, 1, 1)]);
    }

    #[test]
    fn no_opponents_means_no_pressure_estimate() {
        for n in 0..=1 {
            let result = metrics(&vec!["a".into(); n], &vec![vec![500; n]; n]);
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

    #[test]
    fn weak_forms_do_not_change_the_goals() {
        // Form i beats form j by a narrow margin when i is first, and any weak form by a wide one.
        let field = |weak: usize| {
            let n = CONTENDERS + weak;
            let rows: Vec<_> = (0..n).map(|i| format!("{i:04}")).collect();
            let rating = |i: usize, j: usize| match (i < j, i.max(j) < CONTENDERS) {
                (true, true) => 600,
                (false, true) => 399,
                (true, false) => 900,
                (false, false) => 99,
            };
            let matrix: Vec<Vec<_>> = (0..n)
                .map(|i| (0..n).map(|j| rating(i, j)).collect())
                .collect();
            (metrics(&rows, &matrix), counts(&matrix))
        };
        let (alone, _) = field(0);
        let (open, counts) = field(300);
        assert_eq!((alone.measured, open.measured), (CONTENDERS, CONTENDERS));
        assert_eq!((open.hard_pairs, open.pairs), (0, alone.pairs));
        assert_eq!(open.threats[0].pressure, alone.threats[0].pressure);
        assert!(open.threats.iter().all(|t| t.id.as_str() < "0200"));
        // The rankings still count each opponent.
        assert_eq!((counts[0].wins, counts[0].hard_wins), (499, 300));
    }

    #[test]
    fn the_form_id_decides_a_tie_for_the_last_place() {
        let rows: Vec<_> = (0..=CONTENDERS).rev().map(|i| format!("{i:04}")).collect();
        let field: Vec<_> = (0..rows.len()).collect();
        let picked = strongest(&rows, &vec![7; rows.len()], &field);
        // The first row has the last ID.
        assert_eq!(picked, field[1..]);
    }
}
