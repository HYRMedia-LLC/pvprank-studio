//! The matchups of a group of forms: totals, the opponents that no form beats, and the forms that
//! help. A form is the number of its row in the matrix.

use super::{battle, metrics};
use studio_formats::{Draft, setup, snapshot};

/// The ratings between the forms `ids` of `draft`, in this order, when each side has `shields`.
pub fn ratings(draft: &Draft, ids: &[String], shields: i32) -> Result<Vec<Vec<i32>>, String> {
    let gm = snapshot()?;
    let draft = Draft {
        shields,
        ..draft.clone()
    };
    let super::Battle {
        ids: order, matrix, ..
    } = battle(gm, &setup(gm, &draft)?)?;
    let rows = ids
        .iter()
        .map(|id| {
            order
                .iter()
                .position(|other| other == id)
                .ok_or_else(|| format!("No battles for {id}."))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let row = |&a: &usize| rows.iter().map(|&b| matrix[a][b]).collect();
    Ok(rows.iter().map(row).collect())
}

/// The result of a battle for its first form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    HardLoss,
    Loss,
    Even,
    Win,
    HardWin,
}

pub fn outcome(matrix: &[Vec<i32>], form: usize, opponent: usize) -> Outcome {
    match metrics::points(matrix, form, opponent) {
        2 if matrix[form][opponent] >= metrics::HARD_WIN => Outcome::HardWin,
        2 => Outcome::Win,
        1 => Outcome::Even,
        _ if matrix[opponent][form] >= metrics::HARD_WIN => Outcome::HardLoss,
        _ => Outcome::Loss,
    }
}

/// The form of `group` with the best result against `opponent`. A member has no result.
pub fn best(matrix: &[Vec<i32>], group: &[usize], opponent: usize) -> Option<usize> {
    let strength = |&form: &usize| (outcome(matrix, form, opponent), matrix[form][opponent]);
    let members = group.iter().copied();
    members
        .max_by_key(strength)
        .filter(|_| !group.contains(&opponent))
}

/// The results of one form against some opponents.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    /// The average battle rating.
    pub average: f64,
}

/// The totals of `form`. A mirror match does not count.
pub fn totals(matrix: &[Vec<i32>], form: usize, opponents: &[usize]) -> Totals {
    let mut totals = Totals::default();
    let mut sum = 0.0;
    for &o in opponents.iter().filter(|o| **o != form) {
        match metrics::points(matrix, form, o) {
            2 => totals.wins += 1,
            1 => totals.draws += 1,
            _ => totals.losses += 1,
        }
        sum += f64::from(matrix[form][o]);
    }
    let count = totals.wins + totals.draws + totals.losses;
    if count > 0 {
        totals.average = sum / count as f64;
    }
    totals
}

/// A form that can join a group.
#[derive(Clone, Debug, PartialEq)]
pub struct Partner {
    pub form: usize,
    /// The opponents that the group with this form does not beat.
    pub open: Vec<usize>,
}

/// The `opponents` that no form of `group` beats. A member of the group is not an opponent.
pub fn open(matrix: &[Vec<i32>], group: &[usize], opponents: &[usize]) -> Vec<usize> {
    let beaten = |o: usize| {
        group
            .iter()
            .any(|&a| a == o || metrics::points(matrix, a, o) == 2)
    };
    opponents.iter().copied().filter(|&o| !beaten(o)).collect()
}

/// The `candidates` that beat the most opponents that `group` does not beat, best first. The first
/// candidate goes first in a tie.
pub fn partners(
    matrix: &[Vec<i32>],
    group: &[usize],
    opponents: &[usize],
    candidates: &[usize],
) -> Vec<Partner> {
    let left = open(matrix, group, opponents);
    let mut partners: Vec<_> = candidates
        .iter()
        .filter(|form| !group.contains(form))
        .map(|&form| Partner {
            form,
            open: open(matrix, &[form], &left),
        })
        .filter(|partner| partner.open.len() < left.len())
        .collect();
    partners.sort_by_key(|partner| partner.open.len());
    partners
}

/// The pairs of `group`, with the number of `opponents` that neither form beats, best first.
pub fn pairs(
    matrix: &[Vec<i32>],
    group: &[usize],
    opponents: &[usize],
) -> Vec<([usize; 2], usize)> {
    let mut pairs = vec![];
    for (i, &a) in group.iter().enumerate() {
        for &b in &group[i + 1..] {
            pairs.push(([a, b], open(matrix, &[a, b], opponents).len()));
        }
    }
    pairs.sort_by_key(|(_, open)| *open);
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partner_covers_the_opponents_that_the_group_does_not_beat() {
        // 0 beats 1. 4 beats 2. 3 beats 2 and has a draw with 5.
        let mut matrix = vec![vec![500; 6]; 6];
        for (winner, loser) in [(0, 1), (4, 2), (3, 2), (2, 0), (5, 0), (4, 5)] {
            matrix[winner][loser] = 700;
            matrix[loser][winner] = 300;
        }
        let opponents = [0, 1, 2, 5];
        assert_eq!(open(&matrix, &[0], &opponents), [2, 5]);
        let partners = partners(&matrix, &[0], &opponents, &[1, 2, 3, 4]);
        let names: Vec<_> = partners.iter().map(|p| (p.form, p.open.clone())).collect();
        assert_eq!(names, [(4, vec![]), (2, vec![5]), (3, vec![5])]);
    }
    #[test]
    fn totals_and_pairs_use_the_result_of_each_battle() {
        let matrix = vec![
            vec![500, 700, 300, 500],
            vec![300, 500, 600, 400],
            vec![700, 400, 500, 501],
            vec![500, 600, 499, 500],
        ];
        let result = totals(&matrix, 0, &[0, 1, 2, 3]);
        assert_eq!((result.wins, result.draws, result.losses), (1, 1, 1));
        assert_eq!(result.average, 500.0);
        let of = |a, b| outcome(&matrix, a, b);
        assert_eq!((of(0, 1), of(1, 0)), (Outcome::HardWin, Outcome::HardLoss));
        assert_eq!((of(1, 2), of(3, 2)), (Outcome::Win, Outcome::Loss));
        assert_eq!(best(&matrix, &[0, 2], 1), Some(0));
        assert_eq!(best(&matrix, &[0, 2], 2), None);
        let pairs = pairs(&matrix, &[0, 1, 2], &[0, 1, 2, 3]);
        assert_eq!(pairs, [([0, 2], 0), ([1, 2], 0), ([0, 1], 1)]);
    }

    #[test]
    fn ratings_keep_the_order_of_the_forms() {
        let draft = Draft::default();
        let report = crate::analyze(&draft).unwrap();
        let ids: Vec<_> = report.rows.iter().map(|row| row.id.clone()).collect();
        assert_eq!(ratings(&draft, &ids, 1).unwrap(), report.matrix);
        let two = Draft {
            shields: 2,
            ..draft.clone()
        };
        let other = crate::analyze(&two).unwrap();
        let ids: Vec<_> = other.rows.iter().map(|row| row.id.clone()).collect();
        assert_eq!(ratings(&draft, &ids, 2).unwrap(), other.matrix);
        assert!(ratings(&draft, &["missing".into()], 1).is_err());
    }
}
