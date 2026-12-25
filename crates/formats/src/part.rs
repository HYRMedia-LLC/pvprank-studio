//! Whether some Pokémon can be a part of a legal team.

use super::roster::fits;
use super::team::{Team, too_few};
use super::{Draft, eligibility, snapshot};
use pvpoke_rust::damage::Type;
use pvpoke_rust::pokemon::Pokemon;
use pvpoke_rust::teamrules::over_budget;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

/// A search for forms that share no type. It does not use the rule for species.
#[derive(Default)]
pub(crate) struct Apart {
    /// The types of each form, with one bit for each type.
    forms: Vec<u32>,
    sets: BTreeSet<u32>,
    /// The types that no member uses and the open places of each search without a result.
    failed: RefCell<HashSet<(u32, usize)>>,
}

impl Apart {
    pub fn new(forms: impl Iterator<Item = [Type; 2]>) -> Self {
        let bit = |t: &Type| Type::ALL.iter().position(|other| other == t);
        let set = |types: [Type; 2]| {
            let real = types.iter().filter(|t| **t != Type::None);
            real.filter_map(bit).fold(0, |set, i| set | 1 << i)
        };
        let forms: Vec<u32> = forms.map(set).collect();
        Self {
            sets: forms.iter().copied().collect(),
            forms,
            failed: RefCell::default(),
        }
    }

    /// Whether a team of `size` with all of `members` can have no shared type.
    pub fn fits(&self, members: &[usize], size: usize) -> bool {
        let mut used = 0;
        for i in members {
            if used & self.forms[*i] != 0 {
                return false;
            }
            used |= self.forms[*i];
        }
        let all = self.sets.iter().fold(0, |all, set| all | set);
        self.fill(all & !used, size.saturating_sub(members.len()))
    }

    fn fill(&self, free: u32, places: usize) -> bool {
        if places == 0 {
            return true;
        }
        if free == 0 || self.failed.borrow().contains(&(free, places)) {
            return false;
        }
        let first = free.isolate_lowest_one();
        // A form that has only the first type uses the least. Without one, try each partner, or no
        // form with this type.
        let found = if self.sets.contains(&first) {
            self.fill(free & !first, places - 1)
        } else {
            let mut sets = self.sets.iter();
            sets.any(|set| {
                set & first != 0 && set & !free == 0 && self.fill(free & !set, places - 1)
            }) || self.fill(free & !first, places)
        };
        if !found {
            self.failed.borrow_mut().insert((free, places));
        }
        found
    }
}

/// One rule, as the forms of a cup that go against it and the number that a team can have.
enum Test {
    /// At most `most` members have a true mark.
    Marked {
        marks: Vec<bool>,
        most: usize,
        /// The forms of a team without a mark, and the group of each. A team has one form of a group.
        plain: HashSet<usize>,
        /// The groups in which each form has a mark.
        marked: HashSet<usize>,
    },
    /// The members fit one of the lists.
    OneOf(Vec<Vec<bool>>),
    /// The members and the cheapest other Pokémon cost `budget` or less. `order` has the forms
    /// from the lowest cost.
    Cost {
        costs: Vec<f64>,
        order: Vec<usize>,
        budget: f64,
    },
    /// The members are different species.
    Species,
    Types(Apart),
}

/// A rule of one team.
struct Rule {
    words: String,
    size: usize,
    /// The group of each form. A team can have one form of each group.
    groups: Rc<Vec<usize>>,
    test: Test,
}

/// The team rules of a draft for the forms of its cup.
#[derive(Default)]
pub struct Part {
    /// Why the cup cannot fill a team, whatever its members are.
    few: Option<String>,
    rules: Vec<Rule>,
}

impl Part {
    /// `ids` are all the forms of the cup.
    pub fn new(draft: &Draft, ids: &[String]) -> Result<Self, String> {
        let teams = [Team::Six, Team::Three].map(|team| (team, team.rules(draft)));
        if teams.iter().all(|(_, rules)| *rules == Default::default()) {
            return Ok(Self {
                few: too_few(Team::Six, ids.len(), false),
                rules: vec![],
            });
        }
        let gm = snapshot()?;
        let forms = ids
            .iter()
            .map(|id| eligibility::build(gm, draft, id))
            .collect::<Result<Vec<_>, _>>()?;
        let mut part = Self::default();
        let species = teams[0].1.unique_dex;
        for (team, rules) in teams {
            let size = usize::from(team.size());
            // The three are a part of the six.
            let one = species || rules.unique_dex;
            let group = |(i, p): (usize, &Pokemon<'_>)| if one { p.data.dex as usize } else { i };
            let groups = Rc::new(forms.iter().enumerate().map(group).collect::<Vec<_>>());
            let count = |marks: &[bool]| {
                let marked = groups.iter().zip(marks).filter(|(_, mark)| **mark);
                marked.map(|(group, _)| *group).collect::<HashSet<_>>()
            };
            let say = |words: String| match team {
                Team::Six => words,
                Team::Three => format!("In battle: {words}"),
            };
            if part.few.is_none() {
                let all = count(&vec![true; forms.len()]).len();
                part.few = too_few(team, all, one).map(say);
            }
            let mut add = |words: String, test| {
                let words = say(words);
                let groups = groups.clone();
                part.rules.push(Rule {
                    words,
                    size,
                    groups,
                    test,
                });
            };
            if rules.unique_dex {
                add("Use each species one time.".into(), Test::Species);
            }
            if rules.no_shared_types {
                let types = Apart::new(forms.iter().map(|p| p.data.types));
                add(
                    "No two Pokémon can share a type.".into(),
                    Test::Types(types),
                );
            }
            let at_most = |marks: Vec<bool>, most| {
                let plain = count(&marks.iter().map(|mark| !mark).collect::<Vec<_>>());
                let marked = &count(&marks) - &plain;
                Test::Marked {
                    marks,
                    most,
                    plain,
                    marked,
                }
            };
            for limit in &rules.limits {
                let marks: Vec<_> = forms.iter().map(|p| limit.filter.matches(gm, p)).collect();
                if let Some(min) = limit.min {
                    let marks = marks.iter().map(|mark| !mark).collect();
                    let most = size.saturating_sub(min.into());
                    add(limit.describe(), at_most(marks, most));
                }
                if let Some(max) = limit.max {
                    add(limit.describe(), at_most(marks, max.into()));
                }
            }
            if !rules.factions.is_empty() {
                let fits = |types: &Vec<String>| {
                    let marks = forms.iter().map(|p| fits(types, p));
                    marks.collect::<Vec<_>>()
                };
                // A faction that cannot fill a team is not an option.
                let fills = |marks: &Vec<bool>| count(marks).len() >= size;
                let lists = rules.factions.iter().map(fits).filter(fills).collect();
                add(
                    "The whole team must fit one faction.".into(),
                    Test::OneOf(lists),
                );
            }
            if let Some(budget) = rules.budget {
                let costs: Vec<_> = forms.iter().map(|p| rules.cost(gm, p)).collect();
                let mut order: Vec<_> = (0..costs.len()).collect();
                order.sort_by(|a, b| costs[*a].total_cmp(&costs[*b]));
                let words = format!("The team can cost {}.", super::points(budget));
                let budget = budget.value();
                add(
                    words,
                    Test::Cost {
                        costs,
                        order,
                        budget,
                    },
                );
            }
        }
        Ok(part)
    }

    /// Why no team can have all of `members`, in words: the cup cannot fill a team, or the team
    /// breaks a rule. A member is a position in the forms of the cup. Each rule is tested alone.
    pub fn broken(&self, members: &[usize]) -> Option<&str> {
        if self.few.is_some() {
            return self.few.as_deref();
        }
        let mut rules = self.rules.iter();
        let rule = rules.find(|rule| rule.breaks(members));
        rule.map(|rule| rule.words.as_str())
    }
}

impl Rule {
    fn breaks(&self, members: &[usize]) -> bool {
        let used: HashSet<_> = members.iter().map(|i| self.groups[*i]).collect();
        let open = self.size.saturating_sub(members.len());
        match &self.test {
            Test::Marked {
                marks,
                most,
                plain,
                marked,
            } => {
                let now = members.iter().filter(|i| marks[**i]).count();
                let left = |of: &HashSet<usize>| {
                    of.len() - used.iter().filter(|group| of.contains(group)).count()
                };
                now > *most || left(plain) + left(marked).min(most - now) < open
            }
            Test::OneOf(lists) => !lists.iter().any(|fits| members.iter().all(|i| fits[*i])),
            Test::Cost {
                costs,
                order,
                budget,
            } => {
                let mut cost: f64 = members.iter().map(|i| costs[*i]).sum();
                let (mut used, mut open) = (used, open);
                for form in order {
                    if open == 0 {
                        break;
                    }
                    if used.insert(self.groups[*form]) {
                        cost += costs[*form];
                        open -= 1;
                    }
                }
                over_budget(cost, *budget)
            }
            Test::Species => used.len() < members.len(),
            Test::Types(types) => !types.fits(members, self.size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eligible;
    use serde_json::json;

    #[test]
    fn a_part_of_a_team_breaks_a_rule_that_no_other_member_can_repair() {
        let ids = [
            "machamp",
            "machamp_shadow",
            "medicham",
            "annihilape",
            "charizard",
            "pawmot",
        ];
        let broken = |rules: serde_json::Value, members: &[usize]| {
            let draft = Draft {
                types: vec!["fire".into(), "fighting".into()],
                shadows: true,
                advanced: serde_json::from_value(rules).unwrap(),
                ..Draft::default()
            };
            let pool = eligible(&draft).unwrap();
            let at = |i: &usize| pool.iter().position(|id| id == ids[*i]).unwrap();
            let members: Vec<_> = members.iter().map(at).collect();
            let part = Part::new(&draft, &pool).unwrap();
            part.broken(&members).map(str::to_owned)
        };
        let six = |rules: serde_json::Value| json!({"roster": rules});
        assert_eq!(broken(json!({}), &[0, 1]), None);
        let species = six(json!({"uniqueDex": true}));
        assert_eq!(
            broken(species.clone(), &[0, 1]).unwrap(),
            "Use each species one time."
        );
        assert_eq!(broken(species, &[0, 2, 3]), None);
        let types = json!({"selected": {"noSharedTypes": true}});
        assert_eq!(
            broken(types.clone(), &[0, 4, 2]).unwrap(),
            "In battle: No two Pokémon can share a type."
        );
        // Each form has the Fire or the Fighting type, so these two leave none for a third.
        assert!(broken(types, &[0, 4]).is_some());
        let limit = |limit| six(json!({"limits": [limit]}));
        let most = limit(json!({"max": 1, "filter": {"type": "fighting"}}));
        assert_eq!(
            broken(most.clone(), &[0, 2]).unwrap(),
            "Fighting: at most 1."
        );
        assert_eq!(broken(most, &[0, 4]), None);
        // This cup has few forms that are not Fire, and a team can have one that is.
        let one = limit(json!({"max": 1, "filter": {"not": {"type": "electric"}}}));
        assert!(broken(one, &[5]).is_some());
        // Four places for other types remain, and each member can use one.
        let least = json!({"min": 2, "filter": {"type": "fire"}});
        assert_eq!(broken(limit(least.clone()), &[0, 2, 3]), None);
        let three = json!({"selected": {"limits": [least]}});
        assert_eq!(broken(three.clone(), &[0, 4]), None);
        assert_eq!(
            broken(three, &[0, 2]).unwrap(),
            "In battle: Fire: at least 2."
        );
        let factions = six(json!({"factions": [["fighting"], ["fire"]]}));
        assert!(broken(factions.clone(), &[0, 4]).is_some());
        assert_eq!(broken(factions, &[0, 2]), None);
        // This cup has fewer than six Electric forms, and Pawmot is one of them.
        let small = six(json!({"factions": [["electric"], ["fire"]]}));
        assert!(broken(small.clone(), &[5]).is_some());
        assert_eq!(broken(small, &[4]), None);
        // The other five Pokémon cost 1 or more each.
        let points = json!([{"cost": 6, "filter": {"baseForm": "medicham"}}]);
        let budget = |n| six(json!({"budget": n, "floor": 1, "points": points.clone()}));
        assert_eq!(broken(budget(11), &[2, 0]), None);
        // One Pokémon without a cost can be in the team one time only.
        let free = json!([{"cost": 0, "filter": {"form": "annihilape"}},
            {"cost": 6, "filter": {"baseForm": "medicham"}}]);
        let free = |n| six(json!({"budget": n, "floor": 1, "points": free.clone()}));
        assert_eq!(broken(free(10), &[2]), None);
        assert!(broken(free(9), &[2]).is_some());
        assert_eq!(
            broken(budget(10), &[2, 0]).unwrap(),
            "The team can cost 10 points."
        );
    }
}
