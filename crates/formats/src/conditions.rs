//! The eligibility filter as a designer edits it: groups to permit and groups to exclude.

use super::{Advanced, Draft, Filter};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Type,
    TypeCount,
    Pokemon,
    Tag,
    Origin,
    Stage,
    Move,
    MoveType,
    Candy,
    Cost,
    Distance,
}

impl Filter {
    /// Choices of one kind are alternatives. A tree of filters has no kind.
    fn kind(&self) -> Option<Kind> {
        Some(match self {
            Self::And(_) | Self::Or(_) | Self::Not(_) => return None,
            Self::Type(_) => Kind::Type,
            Self::TypeCount(_) => Kind::TypeCount,
            Self::Form(_) | Self::BaseForm(_) | Self::Species(_) | Self::Family(_) => Kind::Pokemon,
            Self::Tag(_) => Kind::Tag,
            Self::Dex(_) | Self::Generation(_) => Kind::Origin,
            Self::Stage(_) => Kind::Stage,
            Self::Move(_) => Kind::Move,
            Self::MoveType(_) => Kind::MoveType,
            Self::Xl(_) => Kind::Candy,
            Self::Cost(_) => Kind::Cost,
            Self::Distance(_) => Kind::Distance,
        })
    }
}

/// The alternatives in `filter`.
fn any(filter: &Filter) -> &[Filter] {
    match filter {
        Filter::Or(any) => any,
        one => std::slice::from_ref(one),
    }
}

fn joined(mut filters: Vec<Filter>, join: fn(Vec<Filter>) -> Filter) -> Option<Filter> {
    match filters.len() {
        0 => None,
        1 => filters.pop(),
        _ => Some(join(filters)),
    }
}

/// One filter for each kind in `choices`.
pub(super) fn by_kind(choices: &[Filter]) -> Vec<Filter> {
    let mut groups: Vec<Vec<Filter>> = vec![];
    for choice in choices {
        match groups.iter_mut().find(|g| g[0].kind() == choice.kind()) {
            Some(group) if choice.kind().is_some() => group.push(choice.clone()),
            _ => groups.push(vec![choice.clone()]),
        }
    }
    let one = |group| joined(group, Filter::Or);
    groups.into_iter().filter_map(one).collect()
}

/// The conditions of a cup. A form enters if it matches a choice of each kind in `only`, no choice
/// in `never`, and each filter in `other`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conditions {
    pub only: Vec<Filter>,
    pub never: Vec<Filter>,
    /// Filters that do not fit the two lists.
    pub other: Vec<Filter>,
}

impl Conditions {
    pub fn of(draft: &Draft) -> Self {
        let mut conditions = Self::default();
        let Some(filter) = draft.advanced.as_ref().and_then(|a| a.eligibility.as_ref()) else {
            return conditions;
        };
        let one = std::slice::from_ref(filter);
        for filter in if let Filter::And(all) = filter {
            all
        } else {
            one
        } {
            let choices = any(filter);
            let kind = choices.first().and_then(Filter::kind);
            let taken = conditions.only.iter().any(|f| f.kind() == kind);
            match filter {
                Filter::Not(filter) if any(filter).iter().all(|f| f.kind().is_some()) => {
                    conditions.never.extend_from_slice(any(filter));
                }
                _ if kind.is_some() && !taken && choices.iter().all(|f| f.kind() == kind) => {
                    conditions.only.extend_from_slice(choices);
                }
                _ => conditions.other.push(filter.clone()),
            }
        }
        conditions
    }

    /// `draft` with these conditions.
    pub fn apply(&self, draft: &Draft) -> Draft {
        let mut all = by_kind(&self.only);
        if let Some(never) = joined(self.never.clone(), Filter::Or) {
            all.push(Filter::Not(never.into()));
        }
        all.extend(self.other.iter().cloned());
        let mut next = draft.clone();
        next.advanced.get_or_insert_default().eligibility = joined(all, Filter::And);
        next.advanced.take_if(|a| *a == Advanced::default());
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eligible;
    use serde_json::json;

    fn draft(filter: serde_json::Value) -> Draft {
        Draft {
            advanced: serde_json::from_value(json!({"eligibility": filter})).unwrap(),
            ..Draft::default()
        }
    }

    #[test]
    fn the_two_lists_keep_the_field() {
        let source = draft(json!({"and": [
            {"or": [{"generation": 1}, {"dex": [252, 300]}]},
            {"not": {"tag": "legendary"}},
            {"stage": 3},
            {"not": {"or": [{"moveType": "ice"}, {"baseForm": "hypno"}]}},
            {"or": [{"type": "psychic"}, {"stage": 3}]},
        ]}));
        let conditions = Conditions::of(&source);
        assert_eq!(conditions.only.len(), 3);
        assert_eq!(conditions.never.len(), 3);
        assert_eq!(conditions.other.len(), 1);
        let next = conditions.apply(&source);
        assert_eq!(Conditions::of(&next), conditions);
        assert_eq!(eligible(&next).unwrap(), eligible(&source).unwrap());
    }

    #[test]
    fn no_conditions_leave_no_advanced_rules() {
        let source = draft(json!({"tag": "starter"}));
        let next = Conditions::default().apply(&source);
        assert_eq!(next, Draft::default());
    }
}
