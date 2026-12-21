use serde::Serialize;

const TOLERANCE: f64 = 0.001;
const LIMIT: usize = 50;

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Stable,
    Repeating,
    Unresolved,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub state: State,
    pub period: Option<usize>,
    pub rounds: Vec<Vec<f64>>,
}

fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() * 0.5
}

fn period(rounds: &[Vec<f64>]) -> Option<usize> {
    (2..=10.min(rounds.len() / 3)).find(|&p| {
        let window = &rounds[rounds.len() - 3 * p..];
        window
            .windows(2)
            .any(|pair| distance(&pair[0], &pair[1]) > TOLERANCE)
            && (0..p).all(|i| {
                let (a, b, c) = (&window[i], &window[i + p], &window[i + 2 * p]);
                distance(a, b) <= TOLERANCE
                    && distance(b, c) <= TOLERANCE
                    && distance(a, c) <= TOLERANCE
            })
    })
}

fn response(outcomes: &[Vec<f64>], field: &[f64]) -> Vec<f64> {
    let mut next: Vec<_> = outcomes
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let points: f64 = row
                .iter()
                .zip(field)
                .map(|(result, weight)| result * weight)
                .sum();
            let mean = points / (1.0 - field[i]);
            (8.0 * (mean - 0.5)).exp()
        })
        .collect();
    let sum: f64 = next.iter().sum();
    for (w, prev) in next.iter_mut().zip(field) {
        *w = 0.5 * (*w / sum + prev);
    }
    next
}

pub(super) fn forecast(matrix: &[Vec<i32>]) -> Forecast {
    let n = matrix.len();
    let mut outcomes = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            let points = match matrix[i][j].cmp(&matrix[j][i]) {
                std::cmp::Ordering::Greater => 1.0,
                std::cmp::Ordering::Less => 0.0,
                std::cmp::Ordering::Equal => 0.5,
            };
            outcomes[i][j] = points;
            outcomes[j][i] = 1.0 - points;
        }
    }
    let mut rounds = vec![vec![1.0 / n as f64; n]];
    let mut consecutive = 0;
    for _ in 0..LIMIT {
        let current = rounds.last().unwrap();
        let next = response(&outcomes, current);
        consecutive = if distance(current, &next) < TOLERANCE {
            consecutive + 1
        } else {
            0
        };
        rounds.push(next);
        if consecutive >= 3 {
            return Forecast {
                state: State::Stable,
                period: None,
                rounds,
            };
        }
        if let Some(period) = period(&rounds) {
            return Forecast {
                state: State::Repeating,
                period: Some(period),
                rounds,
            };
        }
    }
    Forecast {
        state: State::Unresolved,
        period: None,
        rounds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balanced_cycle_is_a_stable_distribution() {
        let r = forecast(&[vec![0, 620, 250], vec![380, 1000, 700], vec![750, 300, 0]]);
        assert_eq!(r.state, State::Stable);
        assert_eq!(r.rounds.len(), 4);
        assert_eq!(r.rounds[0], r.rounds[3]);
    }
    #[test]
    fn a_clear_winner_gains_weight_and_mirrors_have_no_weight() {
        let r = forecast(&[vec![0, 501], vec![499, 1000]]);
        let target = 1.0 / (1.0 + (-8.0f64).exp());
        assert_eq!(r.state, State::Stable);
        assert!((r.rounds[1][0] - 0.5 * (target + 0.5)).abs() < 1e-12);
        for weights in &r.rounds {
            assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
    #[test]
    fn repeating_phases_require_three_cycles_with_real_movement() {
        let mut rounds = vec![vec![0.5, 0.5]];
        let a = vec![0.2, 0.8];
        let b = vec![0.8, 0.2];
        for _ in 0..2 {
            rounds.extend([a.clone(), b.clone()]);
            assert_eq!(period(&rounds), None);
        }
        rounds.extend([a.clone(), b]);
        assert_eq!(period(&rounds), Some(2));
        assert_eq!(period(&vec![a; 12]), None);
    }
}
