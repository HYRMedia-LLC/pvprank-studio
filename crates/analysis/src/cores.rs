//! Which opponents a group of forms does not beat, and which forms help the group.

/// A form that can join a group.
#[derive(Clone, Debug, PartialEq)]
pub struct Partner {
    pub form: usize,
    /// The opponents that the group with this form does not beat.
    pub open: Vec<usize>,
}

/// The `opponents` that no form of `group` beats. The numbers are rows of `matrix`.
pub fn open(matrix: &[Vec<i32>], group: &[usize], opponents: &[usize]) -> Vec<usize> {
    let beaten = |o: usize| group.iter().any(|&a| a == o || matrix[a][o] > matrix[o][a]);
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
}
