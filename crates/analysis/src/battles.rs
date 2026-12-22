use super::{Balance, analyze, metrics};
use std::collections::HashMap;
use studio_formats::Draft;

/// The battles between a set of forms. A battle does not depend on the other forms in a field,
/// so the balance of any part of the set needs no new battles.
pub struct Battles {
    ids: Vec<String>,
    matrix: Vec<Vec<i32>>,
    index: HashMap<String, usize>,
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
    /// Runs the battles between all eligible forms of `draft`.
    pub fn run(draft: &Draft) -> Result<Self, String> {
        let report = analyze(draft)?;
        let ids: Vec<_> = report.rows.into_iter().map(|row| row.id).collect();
        let index = ids.iter().cloned().zip(0..).collect();
        Ok(Self {
            ids,
            matrix: report.matrix,
            index,
        })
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
        let total = |a| {
            let others = members.iter().filter(|b| **b != a);
            others.map(|b| metrics::points(&self.matrix, a, *b)).sum()
        };
        let points = (0..self.ids.len()).map(total).collect();
        Ok(Field { members, points })
    }

    /// `field` without the forms `gone`.
    pub fn without(&self, field: &Field, gone: &[usize]) -> Field {
        let mut next = field.clone();
        next.members.retain(|i| !gone.contains(i));
        for b in field.members.iter().filter(|i| gone.contains(i)) {
            for (a, points) in next.points.iter_mut().enumerate() {
                if a != *b {
                    *points -= metrics::points(&self.matrix, a, *b);
                }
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
