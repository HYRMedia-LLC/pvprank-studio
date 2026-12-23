//! Whether some Pokémon can be a part of a legal team.

use super::roster::{fits, over};
use super::{Draft, eligibility, snapshot, team::Team};
use pvpoke_rust::damage::Type;
use std::collections::HashSet;

/// One rule, as the forms of a cup that go against it and the number that a team can have.
enum Test {
    /// At most `most` members have a true mark.
    Marked {
        marks: Vec<bool>,
        most: usize,
    },
    /// The members fit one of the lists.
    OneOf(Vec<Vec<bool>>),
    /// The members and the cheapest other Pokémon cost `budget` or less. `order` has the forms
    /// from the lowest cost.
    Cost {
        costs: Vec<f64>,
        order: Vec<usize>,
        budget: f64,
        size: usize,
        /// A team can have one form of each species.
        species: bool,
    },
    Species,
    Types,
}

/// The team rules of a draft for the forms of its cup.
#[derive(Default)]
pub struct Part {
    dex: Vec<u32>,
    types: Vec<[Type; 2]>,
    /// Each rule in words, and its test.
    rules: Vec<(String, Test)>,
}

impl Part {
    /// `ids` are all the forms of the cup.
    pub fn new(draft: &Draft, ids: &[String]) -> Result<Self, String> {
        let teams = [Team::Six, Team::Three].map(|team| (team, team.rules(draft)));
        if teams.iter().all(|(_, rules)| *rules == Default::default()) {
            return Ok(Self::default());
        }
        let gm = snapshot()?;
        let forms = ids
            .iter()
            .map(|id| eligibility::build(gm, draft, id))
            .collect::<Result<Vec<_>, _>>()?;
        let mut part = Self {
            dex: forms.iter().map(|p| p.data.dex as u32).collect(),
            types: forms.iter().map(|p| p.data.types).collect(),
            rules: vec![],
        };
        let species = teams[0].1.unique_dex;
        for (team, rules) in teams {
            let size = usize::from(team.size());
            let mut add = |words: String, test| {
                let words = match team {
                    Team::Six => words,
                    Team::Three => format!("In battle: {words}"),
                };
                part.rules.push((words, test));
            };
            if rules.unique_dex {
                add("Use each species one time.".into(), Test::Species);
            }
            if rules.no_shared_types {
                add("No two Pokémon can share a type.".into(), Test::Types);
            }
            for limit in &rules.limits {
                let marks: Vec<_> = forms.iter().map(|p| limit.filter.matches(gm, p)).collect();
                if let Some(min) = limit.min {
                    let marks = marks.iter().map(|mark| !mark).collect();
                    let most = size.saturating_sub(min.into());
                    add(limit.describe(), Test::Marked { marks, most });
                }
                if let Some(max) = limit.max {
                    let most = max.into();
                    add(limit.describe(), Test::Marked { marks, most });
                }
            }
            if !rules.factions.is_empty() {
                let fits = |types: &Vec<String>| forms.iter().map(|p| fits(types, p)).collect();
                // A faction that cannot fill a team is not an option.
                let one = species || rules.unique_dex;
                let key = |i: usize| if one { part.dex[i] as usize } else { i };
                let fills = |marks: &Vec<bool>| {
                    let marked = (0..marks.len()).filter(|i| marks[*i]);
                    marked.map(key).collect::<HashSet<_>>().len() >= size
                };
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
                let test = Test::Cost {
                    costs,
                    order,
                    budget: budget.value(),
                    size,
                    // The three are a part of the six.
                    species: species || rules.unique_dex,
                };
                add(words, test);
            }
        }
        Ok(part)
    }

    fn one_species(&self, a: usize, b: usize) -> bool {
        self.dex[a] > 0 && self.dex[a] == self.dex[b]
    }

    /// A rule that no team with all of `members` can obey, in words. A member is a position in the
    /// forms of the cup. Each rule is tested alone.
    pub fn broken(&self, members: &[usize]) -> Option<&str> {
        let pair = |clash: &dyn Fn(usize, usize) -> bool| {
            let mut later = members.iter().enumerate();
            later.any(|(i, a)| members[..i].iter().any(|b| clash(*a, *b)))
        };
        let breaks = |test: &Test| match test {
            Test::Marked { marks, most } => members.iter().filter(|i| marks[**i]).count() > *most,
            Test::OneOf(lists) => !lists.iter().any(|fits| members.iter().all(|i| fits[*i])),
            Test::Cost {
                costs,
                order,
                budget,
                size,
                species,
            } => {
                let mut team = members.to_vec();
                for form in order {
                    if team.len() >= *size {
                        break;
                    }
                    let same = |i: &usize| i == form || *species && self.one_species(*i, *form);
                    if !team.iter().any(same) {
                        team.push(*form);
                    }
                }
                over(team.iter().map(|i| costs[*i]).sum(), *budget)
            }
            Test::Species => pair(&|a, b| self.one_species(a, b)),
            Test::Types => pair(&|a, b| {
                let mut own = self.types[a].iter();
                own.any(|t| *t != Type::None && self.types[b].contains(t))
            }),
        };
        let mut rules = self.rules.iter();
        rules
            .find(|(_, test)| breaks(test))
            .map(|(words, _)| words.as_str())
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
        assert_eq!(broken(types, &[0, 4]), None);
        let limit = |limit| six(json!({"limits": [limit]}));
        let most = limit(json!({"max": 1, "filter": {"type": "fighting"}}));
        assert_eq!(
            broken(most.clone(), &[0, 2]).unwrap(),
            "Fighting: at most 1."
        );
        assert_eq!(broken(most, &[0, 4]), None);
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
