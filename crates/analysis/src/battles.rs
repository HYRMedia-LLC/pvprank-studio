use super::{Balance, battle, metrics, metrics::Outcome};
use std::collections::HashMap;
use studio_formats::{Draft, custom_setup, snapshot};

/// The battles between a set of forms. A battle does not depend on the other forms in a field,
/// so the balance of any part of the set needs no new battles.
pub struct Battles {
    ids: Vec<String>,
    matrix: Vec<Vec<i32>>,
    index: HashMap<String, usize>,
    /// `given[b][a]` has the points of form `a` against form `b`, and zero for a mirror match.
    given: Vec<Vec<u8>>,
}

/// Some of the forms of a `Battles`.
#[derive(Clone)]
pub struct Field {
    /// In the order of `Battles`.
    members: Vec<usize>,
    /// The points of every form in `Battles` against the members.
    points: Vec<usize>,
}

impl Field {
    pub fn members(&self) -> &[usize] {
        &self.members
    }

    /// The same value for two fields of a `Battles` with the same members.
    pub fn key(&self) -> Vec<u64> {
        let mut key = vec![0; self.points.len().div_ceil(64)];
        for i in &self.members {
            key[i / 64] |= 1 << (i % 64);
        }
        key
    }
}

impl Battles {
    /// Runs the battles between all eligible forms of `draft`, with the moves of a custom cup.
    pub fn run(draft: &Draft) -> Result<Self, String> {
        let gm = snapshot()?;
        let super::Battle { ids, matrix, .. } = battle(gm, &custom_setup(gm, draft)?)?;
        Ok(Self::of(ids, matrix))
    }

    fn of(ids: Vec<String>, matrix: Vec<Vec<i32>>) -> Self {
        let index = ids.iter().cloned().zip(0..).collect();
        let mut given = vec![vec![0; ids.len()]; ids.len()];
        metrics::each_form(&matrix, |b, own, others| {
            for ((given, own), other) in given[b].iter_mut().zip(own).zip(others) {
                *given = Outcome::of(*other, *own).points();
            }
            given[b][b] = 0;
        });
        Self {
            ids,
            matrix,
            index,
            given,
        }
    }

    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn field(&self, ids: &[String]) -> Result<Field, String> {
        let mut members = ids
            .iter()
            .map(|id| {
                self.index(id)
                    .ok_or_else(|| format!("No battles for {id}."))
            })
            .collect::<Result<Vec<_>, _>>()?;
        members.sort_unstable();
        let mut points = vec![0; self.ids.len()];
        for b in &members {
            for (points, given) in points.iter_mut().zip(&self.given[*b]) {
                *points += usize::from(*given);
            }
        }
        Ok(Field { members, points })
    }

    /// `field` without the forms `gone`.
    pub fn without(&self, field: &Field, gone: &[usize]) -> Field {
        let mut next = field.clone();
        next.members.retain(|i| !gone.contains(i));
        for b in field.members.iter().filter(|i| gone.contains(i)) {
            for (points, given) in next.points.iter_mut().zip(&self.given[*b]) {
                *points -= usize::from(*given);
            }
        }
        next
    }

    /// The forms that the balance goals measure.
    pub fn strongest(&self, field: &Field) -> Vec<usize> {
        metrics::strongest(&self.ids, &field.points, &field.members)
    }

    /// The balance that `analyze` gives for a field of at least two forms.
    pub fn balance(&self, field: &Field) -> Balance {
        metrics::measure(&self.ids, &self.matrix, &self.strongest(field)).balance()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::check;

    #[test]
    fn the_counts_and_the_points_agree_with_each_battle() {
        // Ratings around each limit, and the result of a battle that time ends.
        const RATINGS: [i32; 9] = [0, 300, 499, 500, 501, 699, 700, 701, 1000];
        check(150, |random| {
            let n = 1 + random.below(40);
            let mut matrix = vec![vec![0; n]; n];
            for rating in matrix.iter_mut().flatten() {
                *rating = RATINGS[random.below(RATINGS.len())];
            }
            let wins = |a: usize, b: usize| a != b && matrix[a][b] > matrix[b][a];
            let hard = |a: usize, b: usize| wins(a, b) && matrix[a][b] >= 700;
            let count = |test: &dyn Fn(usize) -> bool| (0..n).filter(|b| test(*b)).count();
            for (a, counts) in metrics::counts(&matrix).iter().enumerate() {
                assert_eq!(counts.wins, count(&|b| wins(a, b)));
                let draws = count(&|b| a != b && matrix[a][b] == matrix[b][a]);
                assert_eq!(counts.draws, draws);
                assert_eq!(counts.hard_wins, count(&|b| hard(a, b)));
                assert_eq!(counts.hard_losses, count(&|b| hard(b, a)));
            }

            let ids: Vec<_> = (0..n).map(|i| format!("form {i}")).collect();
            let battles = Battles::of(ids.clone(), matrix.clone());
            let (gone, kept): (Vec<_>, Vec<_>) = (0..n).partition(|_| random.below(3) == 0);
            let some: Vec<_> = kept.iter().map(|i| ids[*i].clone()).collect();
            let all = battles.field(&ids).unwrap();
            for field in [battles.field(&some).unwrap(), battles.without(&all, &gone)] {
                assert_eq!(field.members, kept);
                for (a, points) in field.points.iter().enumerate() {
                    let won = kept.iter().filter(|b| wins(a, **b)).count();
                    let lost = kept.iter().filter(|b| wins(**b, a)).count();
                    let others = kept.iter().filter(|b| **b != a).count();
                    assert_eq!(*points, others + won - lost);
                }
            }
        });
    }
}
