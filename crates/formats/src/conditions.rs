//! The eligibility filter as a designer edits it: groups to permit and groups to exclude.

use super::{Advanced, Draft, Filter, Type, data, eligibility, eligible, snapshot};
use std::{collections::HashSet, sync::LazyLock};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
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
    pub(super) fn kind(&self) -> Option<Kind> {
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
pub(super) fn any(filter: &Filter) -> &[Filter] {
    match filter {
        Filter::Or(any) => any,
        one => std::slice::from_ref(one),
    }
}

/// No filter, the only filter, or all `filters` in `join`.
pub(super) fn joined(mut filters: Vec<Filter>, join: fn(Vec<Filter>) -> Filter) -> Option<Filter> {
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

    fn filter(&self) -> Option<Filter> {
        let mut all = by_kind(&self.only);
        if let Some(never) = joined(self.never.clone(), Filter::Or) {
            all.push(Filter::Not(never.into()));
        }
        all.extend(self.other.iter().cloned());
        joined(all, Filter::And)
    }

    /// `draft` with these conditions.
    pub fn apply(&self, draft: &Draft) -> Draft {
        let mut next = draft.clone();
        next.advanced.get_or_insert_default().eligibility = self.filter();
        next.advanced.take_if(|a| *a == Advanced::default());
        next
    }

    fn list(&mut self, list: List) -> &mut Vec<Filter> {
        match list {
            List::Only => &mut self.only,
            List::Never => &mut self.never,
        }
    }

    /// These conditions after a press on `choice` in `list`. A choice is in one list at most.
    pub fn toggle(&self, list: List, choice: &Filter) -> Self {
        let mut next = self.clone();
        let had = next.list(list).contains(choice);
        next.only.retain(|f| f != choice);
        next.never.retain(|f| f != choice);
        if !had {
            next.list(list).push(choice.clone());
        }
        next
    }

    /// One line for each rule that a form must pass.
    pub fn lines(&self) -> Vec<Line> {
        let mut lines = vec![];
        for filter in by_kind(&self.only) {
            let mut without = self.clone();
            without.only.retain(|f| !any(&filter).contains(f));
            lines.push(Line {
                text: format!("Only {}", filter.describe()),
                without,
                fixed: false,
            });
        }
        if let Some(never) = joined(self.never.clone(), Filter::Or) {
            lines.push(Line {
                text: format!("No {}", never.describe()),
                without: Self {
                    never: vec![],
                    ..self.clone()
                },
                fixed: false,
            });
        }
        for (i, filter) in self.other.iter().enumerate() {
            let mut without = self.clone();
            without.other.remove(i);
            lines.push(Line {
                text: match filter {
                    Filter::Not(filter) => format!("No {}", filter.describe()),
                    filter => format!("Only {}", filter.describe()),
                },
                without,
                fixed: true,
            });
        }
        lines
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Only,
    Never,
}

/// A rule in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    /// The conditions without this rule.
    pub without: Conditions,
    /// The two lists cannot show this rule, so a designer can only remove it.
    pub fixed: bool,
}

/// How many forms can enter `draft` with each of the `options` in place of its conditions.
pub fn count(draft: &Draft, options: &[Conditions]) -> Result<Vec<usize>, String> {
    let gm = snapshot()?;
    let open = Conditions::default().apply(draft);
    let forms = eligible(&open)?
        .iter()
        .map(|id| Ok((draft.is_exception(id), eligibility::build(gm, draft, id)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let count = |option: &Conditions| {
        let filter = option.filter();
        let enters = |p| filter.as_ref().is_none_or(|filter| filter.matches(gm, p));
        forms
            .iter()
            .filter(|(named, p)| *named || enters(p))
            .count()
    };
    Ok(options.iter().map(count).collect())
}

/// The choices of each group, for a list that a designer reads.
pub fn choices() -> &'static [(&'static str, Vec<Filter>)] {
    static CHOICES: LazyLock<Vec<(&str, Vec<Filter>)>> = LazyLock::new(|| {
        let tags = [
            "legendary",
            "mythical",
            "ultrabeast",
            "starter",
            "regional",
            "shadoweligible",
            "alolan",
            "galarian",
            "hisuian",
            "paldean",
        ];
        let costs = [10_000, 50_000, 75_000, 100_000];
        vec![
            (
                "Category",
                tags.iter().map(|t| Filter::Tag((*t).into())).collect(),
            ),
            ("Generation", (1..=9).map(Filter::Generation).collect()),
            ("Evolution", (0..=3).map(Filter::Stage).collect()),
            (
                "Number of types",
                vec![Filter::TypeCount(1), Filter::TypeCount(2)],
            ),
            ("Attack type", types().map(Filter::MoveType).collect()),
            ("XL Candy", vec![Filter::Xl(true), Filter::Xl(false)]),
            ("Second attack cost", costs.map(Filter::Cost).into()),
            ("Buddy distance", [1, 3, 5, 20].map(Filter::Distance).into()),
        ]
    });
    &CHOICES
}

fn types() -> impl Iterator<Item = String> {
    let real = Type::ALL.into_iter().filter(|t| *t != Type::None);
    real.map(|t| t.as_str().to_owned())
}

/// The conditions that a text can find in the game data in use, with their words.
fn searched() -> &'static [(String, Filter)] {
    let data = data();
    data.conditions.get_or_init(|| {
        let mut all: Vec<Filter> = types().map(Filter::Type).collect();
        all.extend(choices().iter().flat_map(|(_, choices)| choices.clone()));
        let mut seen = HashSet::new();
        let known = data.gm.pokemon.iter().filter(|p| p.released);
        let moves = known.flat_map(|p| p.fast_moves.iter().chain(&p.charged_moves));
        let mut moves: Vec<_> = moves.filter(|id| seen.insert(*id)).cloned().collect();
        moves.sort();
        all.extend(moves.into_iter().map(Filter::Move));
        let words = |filter: Filter| (filter.describe().to_lowercase(), filter);
        all.into_iter().map(words).collect()
    })
}

/// The types, choices and attacks that have all the words of `text`, and the Pokédex numbers for a
/// text such as "1-151".
pub fn find(text: &str) -> Vec<Filter> {
    let numbers: Vec<_> = text.split('-').map(|n| n.trim().parse::<i32>()).collect();
    if let [Ok(first), Ok(last)] = numbers[..]
        && 1 <= first
        && first <= last
    {
        return vec![Filter::Dex([first, last])];
    }
    let text = text.to_lowercase();
    let query: Vec<_> = text.split_whitespace().collect();
    if query.is_empty() {
        return vec![];
    }
    searched()
        .iter()
        .filter(|(words, _)| has_words(words, &query))
        .map(|(_, filter)| filter.clone())
        .collect()
}

fn has_words(words: &str, query: &[&str]) -> bool {
    let starts = |q: &&str| words.split([' ', '-']).any(|word| word.starts_with(*q));
    query.iter().all(starts)
}

/// The Shadow and Mega groups that have all the words of `text`. A team rule can count them. The
/// conditions of a cup do not need them, because the cup has a switch for each.
pub fn find_forms(text: &str) -> Vec<Filter> {
    let text = text.to_lowercase();
    let query: Vec<_> = text.split_whitespace().collect();
    let groups = ["shadow", "mega"].map(|tag| Filter::Tag(tag.into()));
    let mut groups = groups.to_vec();
    groups.retain(|f| !query.is_empty() && has_words(&f.describe().to_lowercase(), &query));
    groups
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
    fn a_press_moves_a_choice_and_the_counts_match_the_field() {
        let starter = Filter::Tag("starter".into());
        let mut source = draft(json!({"or": [{"type": "psychic"}, {"stage": 3}]}));
        source.exceptions.push("machamp".into());
        let start = Conditions::of(&source);
        let only = start.toggle(List::Only, &starter);
        let gen1 = only.toggle(List::Only, &Filter::Generation(1));
        let never = gen1.toggle(List::Never, &starter);
        assert_eq!(never.only, [Filter::Generation(1)]);
        assert_eq!(never.never, std::slice::from_ref(&starter));
        assert_eq!(only.toggle(List::Only, &starter), start);
        let options = [Conditions::default(), start, only, gen1, never.clone()];
        let field = |c: &Conditions| eligible(&c.apply(&source)).unwrap().len();
        let expected: Vec<_> = options.iter().map(field).collect();
        assert_eq!(count(&source, &options).unwrap(), expected);
        let lines = never.lines();
        let text: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(
            text,
            [
                "Only Generation 1",
                "No Starter",
                "Only Psychic or Final evolution stage"
            ]
        );
        assert!(lines[2].fixed && lines[2].without.other.is_empty());
        assert!(lines[0].without.only.is_empty());
    }

    #[test]
    fn a_search_finds_types_groups_attacks_and_numbers() {
        assert_eq!(find("charm"), [Filter::Move("CHARM".into())]);
        assert_eq!(find("1-151"), [Filter::Dex([1, 151])]);
        assert_eq!(find("ultra b"), [Filter::Tag("ultrabeast".into())]);
        assert_eq!(find("fire")[0], Filter::Type("fire".into()));
        assert!(find("fire").contains(&Filter::MoveType("fire".into())));
        let tag = |name: &str| vec![Filter::Tag(name.into())];
        assert_eq!(find_forms("shadow"), tag("shadow"));
        assert_eq!(
            (find_forms("mega"), find_forms("Primal")),
            (tag("mega"), tag("mega"))
        );
        assert!(find_forms(" ").is_empty() && find_forms("shadow ball").is_empty());
        assert!(find(" ").is_empty() && find("151-1").is_empty());
        for (_, choices) in choices() {
            assert!(choices.iter().all(|c| c.kind() == choices[0].kind()));
        }
    }

    #[test]
    fn no_conditions_leave_no_advanced_rules() {
        let source = draft(json!({"tag": "starter"}));
        let next = Conditions::default().apply(&source);
        assert_eq!(next, Draft::default());
    }
}
