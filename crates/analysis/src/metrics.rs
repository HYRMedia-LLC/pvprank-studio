use super::Balance;
use serde::Serialize;
use std::cmp::Ordering;

pub(super) const HARD_WIN: i32 = 700;
const MIN_COUNTER_MEAN_POINTS: f64 = 0.45;
const MAX_CYCLES: usize = 10;

/// The cycle examples come from this many of the highest-ranked forms.
const EXAMPLE_FORMS: usize = 50;

/// The balance goals describe the strongest forms. A weak form that nobody picks loses by a
/// wide margin to most of the field, so an open cup could never meet the goals with it.
pub const CONTENDERS: usize = 200;

/// The measures of a field, without the forms outside `CONTENDERS`.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub measured: usize,
    pub hard_pairs: usize,
    pub pairs: usize,
    /// Examples. `measure` leaves them out.
    pub cycles: Vec<Cycle>,
    pub cycle_count: u64,
    pub hard_cycles: u64,
    pub cycle_exposure: Option<f64>,
    pub threats: Vec<Threat>,
    /// The results of each row against the whole field. `measure` leaves them out.
    pub counts: Vec<Counts>,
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

/// The result of a battle for its first form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    HardLoss,
    Loss,
    Tie,
    Win,
    HardWin,
}

impl Outcome {
    /// The higher raw rating wins, as in the battles of PvPoke and of the engine. A rating of 500
    /// alone is not a tie: the two ratings can be 500 and 499 when time ends the battle.
    pub fn of(own: i32, other: i32) -> Self {
        match own.cmp(&other) {
            Ordering::Greater if own >= HARD_WIN => Self::HardWin,
            Ordering::Greater => Self::Win,
            Ordering::Equal => Self::Tie,
            Ordering::Less if other >= HARD_WIN => Self::HardLoss,
            Ordering::Less => Self::Loss,
        }
    }

    /// Two for a win and one for a draw.
    pub fn points(self) -> u8 {
        match self {
            Self::Win | Self::HardWin => 2,
            Self::Tie => 1,
            Self::Loss | Self::HardLoss => 0,
        }
    }
}

/// Visits each form with its own ratings and the ratings of its opponents against it.
pub fn each_form(matrix: &[Vec<i32>], mut visit: impl FnMut(usize, &[i32], &[i32])) {
    // One pass over all rows collects the columns of some forms. One column at a time would load
    // a new part of memory for each rating.
    const FORMS: usize = 16;
    let n = matrix.len();
    let mut columns = vec![0; FORMS * n];
    for first in (0..n).step_by(FORMS) {
        let forms = first..n.min(first + FORMS);
        for (b, row) in matrix.iter().enumerate() {
            for (k, rating) in row[forms.clone()].iter().enumerate() {
                columns[k * n + b] = *rating;
            }
        }
        for (form, column) in forms.zip(columns.chunks(n)) {
            visit(form, &matrix[form], column);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub wins: usize,
    pub draws: usize,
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

/// The wins, draws and losses of each form against the whole field.
pub fn counts(matrix: &[Vec<i32>]) -> Vec<Counts> {
    let mut counts = vec![Counts::default(); matrix.len()];
    each_form(matrix, |form, own, others| {
        let count = |wanted: fn(Outcome) -> bool| {
            let outcomes = own.iter().zip(others).map(|(a, b)| Outcome::of(*a, *b));
            outcomes.map(|o| u32::from(wanted(o))).sum::<u32>() as usize
        };
        counts[form] = Counts {
            wins: count(|o| o > Outcome::Tie),
            // The form has a tie with itself.
            draws: count(|o| o == Outcome::Tie) - 1,
            hard_wins: count(|o| o == Outcome::HardWin),
            hard_losses: count(|o| o == Outcome::HardLoss),
        };
    });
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

/// Measures the strongest forms of a complete field. `rows` is in rank order.
pub fn metrics(rows: &[String], matrix: &[Vec<i32>]) -> Summary {
    let field: Vec<_> = (0..rows.len()).collect();
    let counts = counts(matrix);
    let points: Vec<_> = counts.iter().map(|c| 2 * c.wins + c.draws).collect();
    let field = strongest(rows, &points, &field);
    Summary {
        counts,
        cycles: examples(rows, matrix, &field),
        ..measure(rows, matrix, &field)
    }
}

/// Cycles between the highest-ranked forms. Each form is in one example, so that the examples
/// show different forms. A form shows the cycle with the most decisive weakest win.
fn examples(rows: &[String], matrix: &[Vec<i32>], field: &[usize]) -> Vec<Cycle> {
    let beats = |a: usize, b: usize| Outcome::of(matrix[a][b], matrix[b][a]) > Outcome::Tie;
    let mut free: Vec<_> = field.iter().copied().take(EXAMPLE_FORMS).collect();
    let mut cycles = vec![];
    while cycles.len() < MAX_CYCLES && !free.is_empty() {
        let a = free.remove(0);
        let mut best: Option<([usize; 3], [i32; 3])> = None;
        for &b in free.iter().filter(|b| beats(a, **b)) {
            for &c in free.iter().filter(|c| beats(b, **c) && beats(**c, a)) {
                let ratings = [matrix[a][b], matrix[b][c], matrix[c][a]];
                if best.is_none_or(|(_, old)| ratings.iter().min() > old.iter().min()) {
                    best = Some(([a, b, c], ratings));
                }
            }
        }
        if let Some((ids, ratings)) = best {
            free.retain(|i| !ids.contains(i));
            cycles.push(Cycle {
                ids: ids.map(|i| rows[i].clone()),
                ratings,
            });
        }
    }
    cycles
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
            let (winner, loser) = match Outcome::of(rating(i, j), rating(j, i)) {
                Outcome::Win | Outcome::HardWin => (i, j),
                Outcome::Loss | Outcome::HardLoss => (j, i),
                Outcome::Tie => {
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
    count_cycles_by_weakest_edge(n, rating, &ordered, &mut summary);
    summary
}

fn count_cycles_by_weakest_edge(
    n: usize,
    rating: impl Fn(usize, usize) -> i32,
    wins: &[(usize, usize)],
    summary: &mut Summary,
) {
    let mut severity_sum = 0u64;
    let mut beats = vec![vec![0u64; n.div_ceil(64)]; n];
    let mut loses_to = beats.clone();
    for &(a, b) in wins {
        for (&wins, &losses) in beats[b].iter().zip(&loses_to[a]) {
            let count = u64::from((wins & losses).count_ones());
            summary.cycle_count += count;
            if rating(a, b) >= HARD_WIN {
                summary.hard_cycles += count;
            }
            severity_sum += count * (rating(a, b).clamp(500, 1000) - 500) as u64;
        }
        beats[a][b / 64] |= 1 << (b % 64);
        loses_to[b][a / 64] |= 1 << (a % 64);
    }
    let n = n as u64;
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
    fn an_example_has_the_most_decisive_cycle_of_a_form_and_keeps_the_direction() {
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
        assert_eq!((result.cycle_count, result.hard_cycles), (2, 1));
        assert_eq!(result.cycle_exposure, Some(217.0 / 2000.0));
        // The other cycle has the same forms and a closer win.
        assert_eq!(result.cycles.len(), 1);
        assert_eq!(result.cycles[0].ids, ["a", "d", "c"]);
        assert_eq!(result.cycles[0].ratings, [740, 717, 801]);
    }

    #[test]
    fn examples_use_high_ranked_forms_one_time_each() {
        // Two rings of 49 forms. In a ring, a form beats the next 24 forms and loses to the others.
        // Each form of the first ring beats the second ring.
        let rows: Vec<_> = (0..98).map(|i| format!("{i:02}")).collect();
        let wins = |i: usize, j: usize| match i / 49 == j / 49 {
            true => (1..=24).contains(&((j + 49 - i) % 49)),
            false => i < j,
        };
        let matrix: Vec<Vec<_>> = (0..98)
            .map(|i| {
                (0..98)
                    .map(|j| if wins(i, j) { 720 } else { 280 })
                    .collect()
            })
            .collect();
        let result = metrics(&rows, &matrix);
        assert_eq!(result.cycles.len(), MAX_CYCLES);
        assert_eq!(result.cycles[0].ids[0], "00");
        let mut ids: Vec<_> = result.cycles.iter().flat_map(|c| &c.ids).collect();
        assert!(ids.iter().all(|id| id.as_str() < "49"));
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 3 * MAX_CYCLES);
        assert!(result.cycle_count > 1000);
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

    /// Prints the best time of some runs. Run it with `--release` and `--ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark"]
    fn benchmark() {
        fn best<T>(name: &str, mut work: impl FnMut() -> T) {
            let time = |_| {
                let start = std::time::Instant::now();
                std::hint::black_box(work());
                start.elapsed().as_secs_f64() * 1e3
            };
            let time = (0..40).map(time).fold(f64::INFINITY, f64::min);
            println!("bench {name} {time:.6}");
        }
        use crate::{Battles, matchups};
        use studio_formats::Draft;
        // The Great League with one ban, so that it is a custom cup.
        let draft = Draft {
            types: vec![],
            bans: vec!["ditto".into()],
            ..Draft::default()
        };
        let battles = Battles::run(&draft).unwrap();
        let rows = battles.ids().to_vec();
        let matrix = matchups::ratings(&draft, &rows, draft.shields).unwrap();
        assert!(rows.len() > 1400);
        best("win_counts", || counts(&matrix));
        best("metrics", || metrics(&rows, &matrix));
        best("forecast", || crate::forecast::forecast(&matrix));
        let field = battles.field(&rows).unwrap();
        assert_eq!(field.members().len(), rows.len());
        best("field_points", || battles.field(&rows).unwrap());
        best("field_without_200_forms", || {
            (0..200).fold(field.clone(), |field, i| battles.without(&field, &[i]))
        });
    }
}
