//! The team rules as a designer edits them, and what they do to the field of the cup.

use super::conditions::{any, joined};
use super::part::Apart;
use super::roster;
use super::{
    Advanced, Draft, Filter, PointRule, PointValue, TeamRules, eligibility, eligible, points,
    snapshot,
};
use pvpoke_rust::teamrules::{decimal_points, over_budget};
use std::collections::HashMap;

/// The team that a set of rules applies to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Team {
    /// The six registered Pokémon.
    #[default]
    Six,
    /// The three Pokémon that a player selects for a battle.
    Three,
}

impl Team {
    pub fn size(self) -> u8 {
        match self {
            Self::Six => 6,
            Self::Three => 3,
        }
    }

    pub fn rules(self, draft: &Draft) -> TeamRules {
        let advanced = draft.advanced.as_ref();
        let rules = advanced.and_then(|a| match self {
            Self::Six => a.roster.as_ref(),
            Self::Three => a.selected.as_ref(),
        });
        rules.cloned().unwrap_or_default()
    }

    /// `draft` with these team rules.
    pub fn with(self, draft: &Draft, rules: TeamRules) -> Draft {
        let mut next = draft.clone();
        let advanced = next.advanced.get_or_insert_default();
        let place = match self {
            Self::Six => &mut advanced.roster,
            Self::Three => &mut advanced.selected,
        };
        *place = Some(rules).filter(|rules| *rules != TeamRules::default());
        next.advanced.take_if(|a| *a == Advanced::default());
        next
    }
}

impl Filter {
    /// The alternatives of a simple filter. A tree of filters has none.
    pub fn alternatives(&self) -> Option<&[Self]> {
        let list = any(self);
        list.iter().all(|f| f.kind().is_some()).then_some(list)
    }

    /// The filter that matches one of `choices`.
    pub fn one_of(choices: Vec<Self>) -> Option<Self> {
        joined(choices, Self::Or)
    }

    /// This filter with `choice`, or without it if the filter has it already.
    pub fn toggled(&self, choice: &Self) -> Option<Self> {
        let mut list = self.alternatives()?.to_vec();
        match list.iter().position(|f| f == choice) {
            Some(i) => drop(list.remove(i)),
            None => list.push(choice.clone()),
        }
        Self::one_of(list)
    }

    fn is_name(&self) -> bool {
        matches!(
            self,
            Self::Form(_) | Self::BaseForm(_) | Self::Species(_) | Self::Family(_)
        )
    }
}

impl TeamRules {
    /// Gives `choice` this cost, and removes its old cost. The first cost that matches a Pokémon
    /// applies, so the cost of a Pokémon goes before the costs of groups. Returns its position.
    pub fn price(&mut self, cost: PointValue, choice: &Filter) -> usize {
        for rule in &mut self.points {
            let list = rule.filter.alternatives().unwrap_or_default();
            if list.len() > 1 && list.contains(choice) {
                rule.filter = rule.filter.toggled(choice).expect("another choice stays");
            }
        }
        self.points.retain(|rule| rule.filter != *choice);
        let names = |rule: &PointRule| any(&rule.filter).iter().all(Filter::is_name);
        let same = |rule: &PointRule| {
            let list = rule.filter.alternatives().is_some();
            list && rule.cost == cost && names(rule) == choice.is_name()
        };
        if let Some(i) = self.points.iter().position(same) {
            let mut list = any(&self.points[i].filter).to_vec();
            list.push(choice.clone());
            self.points[i].filter = Filter::Or(list);
            return i;
        }
        let end = self.points.len();
        let at = if choice.is_name() {
            let group = self.points.iter().position(|rule| !names(rule));
            group.unwrap_or(end)
        } else {
            end
        };
        let filter = choice.clone();
        self.points.insert(at, PointRule { filter, cost });
        at
    }
}

impl TeamRules {
    /// The most Pokémon with this cost that a team of `size` can have within the budget.
    pub fn most(&self, cost: PointValue, size: u8) -> Option<u8> {
        let (budget, floor) = (self.budget?.value(), self.floor.unwrap_or_default().value());
        let sum = |n: u8| f64::from(n) * cost.value() + f64::from(size - n) * floor;
        let fits = |n: &u8| !over_budget(sum(*n), budget);
        (0..=size).rev().find(fits)
    }

    /// Whether each team of `size` fits the budget, so that the points change nothing.
    pub fn budget_is_idle(&self, size: u8) -> bool {
        let costs = self.points.iter().map(|rule| rule.cost.value());
        let floor = self.floor.unwrap_or_default().value();
        let most = f64::from(size) * costs.fold(floor, f64::max);
        self.budget
            .is_some_and(|budget| !over_budget(most, budget.value()))
    }
}

/// What the team rules do to the field of a cup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Survey {
    /// The forms that each limit counts.
    pub limits: Vec<usize>,
    /// The forms that each cost applies to.
    pub points: Vec<usize>,
    /// The forms without a cost of their own.
    pub others: usize,
    /// The rules that no team of this field can obey.
    pub problems: Vec<String>,
}

/// Why a cup with `all` Pokémon, or species, cannot fill `team`.
pub(crate) fn too_few(team: Team, all: usize, species: bool) -> Option<String> {
    let size = usize::from(team.size());
    let unit = if species { "species" } else { "Pokémon" };
    (all < size).then(|| format!("The team needs {size} {unit}, but the cup has {all}."))
}

/// The problems of both teams for the forms `ids` of a cup. With one problem, no team is legal.
/// Each rule is tested alone.
pub fn problems(draft: &Draft, ids: &[String]) -> Result<Vec<String>, String> {
    let mut problems = survey_of(draft, Team::Six, ids)?.problems;
    let three = survey_of(draft, Team::Three, ids)?.problems;
    if problems.is_empty() {
        problems = three.iter().map(|p| format!("In battle: {p}")).collect();
    }
    Ok(problems)
}

pub fn survey(draft: &Draft, team: Team) -> Result<Survey, String> {
    survey_of(draft, team, &eligible(draft)?)
}

fn survey_of(draft: &Draft, team: Team, ids: &[String]) -> Result<Survey, String> {
    let gm = snapshot()?;
    let rules = team.rules(draft);
    let size = usize::from(team.size());
    let field = ids
        .iter()
        .map(|id| eligibility::build(gm, draft, id))
        .collect::<Result<Vec<_>, _>>()?;
    let mut survey = Survey {
        points: vec![0; rules.points.len()],
        ..Survey::default()
    };
    // A team can have one form of a species if the rules say so. The three are a part of the six.
    let unique_dex = rules.unique_dex || Team::Six.rules(draft).unique_dex;
    let distinct = |forms: &mut dyn Iterator<Item = (usize, f64)>| {
        let mut cheapest: HashMap<usize, f64> = HashMap::new();
        for (i, cost) in forms {
            let key = if unique_dex {
                field[i].data.dex as usize
            } else {
                i
            };
            let least = cheapest.entry(key).or_insert(cost);
            *least = least.min(cost);
        }
        cheapest.into_values().collect::<Vec<_>>()
    };
    let count = |forms: &[usize]| distinct(&mut forms.iter().map(|i| (*i, 0.0))).len();
    let all = count(&(0..field.len()).collect::<Vec<_>>());
    let few = too_few(team, all, unique_dex);
    let full = few.is_none();
    survey.problems.extend(few);
    for limit in &rules.limits {
        let (inside, outside): (Vec<_>, Vec<_>) =
            (0..field.len()).partition(|i| limit.filter.matches(gm, &field[*i]));
        survey.limits.push(inside.len());
        let found = count(&inside);
        if let Some(max) = limit.max.map(usize::from).filter(|max| full && *max < size) {
            let (needs, others) = (size - max, count(&outside));
            if others < needs {
                let pool = limit.name.clone();
                survey.problems.push(format!(
                    "{}: at most {max}, so the team needs {needs} other Pokémon. The cup has {others}.",
                    pool.unwrap_or_else(|| limit.filter.describe())
                ));
            }
        }
        let least = usize::from(limit.min.unwrap_or(0));
        if found < least {
            let pool = limit.name.clone();
            survey.problems.push(format!(
                "{}: the team needs {least}, but the cup has {found}.",
                pool.unwrap_or_else(|| limit.filter.describe())
            ));
        }
    }
    for (i, limit) in rules.limits.iter().enumerate() {
        let least = limit.min.unwrap_or(0);
        let same = |other: &super::Limit| any(&other.filter) == any(&limit.filter);
        let mut others = rules.limits.iter().enumerate().filter(|(j, _)| *j != i);
        let clash =
            others.find_map(|(_, other)| other.max.filter(|max| same(other) && *max < least));
        if let Some(max) = clash {
            survey.problems.push(format!(
                "{}: the team needs {least}, but another limit permits {max}.",
                limit.filter.describe()
            ));
        }
    }
    for p in &field {
        match rules.points.iter().position(|r| r.filter.matches(gm, p)) {
            Some(i) => survey.points[i] += 1,
            None => survey.others += 1,
        }
    }
    if let Some(budget) = rules.budget.filter(|_| full) {
        let costs = field.iter().map(|p| rules.cost(gm, p)).enumerate();
        let mut costs = distinct(&mut costs.into_iter());
        costs.sort_by(f64::total_cmp);
        let least: f64 = costs.iter().take(size).sum();
        if over_budget(least, budget.value()) {
            survey.problems.push(format!(
                "The cheapest team of {size} costs {}. The budget is {}.",
                decimal_points(least),
                points(budget)
            ));
        }
    }
    if full
        && rules.no_shared_types
        && !Apart::new(field.iter().map(|p| p.data.types)).fits(&[], size)
    {
        survey.problems.push(format!(
            "The cup does not have {size} Pokémon without a shared type."
        ));
    }
    let fits = |types: &Vec<String>| {
        let forms = (0..field.len()).filter(|i| roster::fits(types, &field[*i]));
        count(&forms.collect::<Vec<_>>()) >= size
    };
    if full && !rules.factions.is_empty() && !rules.factions.iter().any(fits) {
        let problem = format!("No faction has {size} Pokémon in this cup.");
        survey.problems.push(problem);
    }
    Ok(survey)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvpoke_rust::damage::Type;
    use serde_json::{Value, json};

    fn cost(n: f64) -> PointValue {
        n.try_into().unwrap()
    }

    fn draft(rules: serde_json::Value) -> Draft {
        Draft {
            types: vec!["fire".into(), "fighting".into()],
            shadows: true,
            advanced: serde_json::from_value(json!({"roster": rules})).unwrap(),
            ..Draft::default()
        }
    }

    #[test]
    fn empty_team_rules_leave_no_advanced_rules() {
        let source = draft(json!({"uniqueDex": true}));
        let rules = Team::Six.rules(&source);
        assert!(rules.unique_dex);
        let clean = Team::Six.with(&source, TeamRules::default());
        assert_eq!(clean.advanced, None);
        let three = Team::Three.with(&clean, rules.clone());
        assert_eq!(Team::Three.rules(&three), rules);
        assert_eq!(Team::Six.rules(&three), TeamRules::default());
    }

    #[test]
    fn a_new_cost_replaces_the_old_cost_of_a_pokemon() {
        let base = |id: &str| Filter::BaseForm(id.into());
        let mut rules = TeamRules::default();
        assert_eq!(rules.price(cost(3.0), &Filter::Type("fire".into())), 0);
        assert_eq!(rules.price(cost(5.0), &base("medicham")), 0);
        assert_eq!(rules.price(cost(3.0), &base("machamp")), 1);
        assert_eq!(rules.price(cost(5.0), &base("machamp")), 0);
        rules.price(cost(5.0), &base("machamp"));
        let words: Vec<_> = rules.points.iter().map(|p| p.filter.describe()).collect();
        assert_eq!(words, ["Medicham or Machamp and its Shadow", "Fire"]);
        rules.price(cost(1.0), &base("medicham"));
        rules.price(cost(1.0), &base("machamp"));
        rules.budget = Some(cost(10.0));
        rules.floor = Some(cost(1.0));
        assert_eq!(rules.most(cost(3.0), 6), Some(2));
        assert_eq!(rules.most(cost(1.0), 6), Some(6));
        assert_eq!(rules.most(cost(9.0), 3), Some(0));
        let costs: Vec<_> = rules.points.iter().map(|p| p.cost.value()).collect();
        assert_eq!(costs, [1.0, 3.0]);
    }

    #[test]
    fn a_survey_counts_the_forms_and_finds_impossible_rules() {
        let source = draft(json!({
            "budget": 10, "floor": 2, "uniqueDex": true,
            "points": [{"cost": 4, "filter": {"baseForm": "medicham"}}, {"cost": 3, "filter": {"type": "fire"}}],
            "limits": [
                {"min": 1, "filter": {"baseForm": "medicham"}},
                {"min": 2, "filter": {"baseForm": "machamp"}},
                {"name": "Water", "min": 1, "filter": {"tag": "alolan"}}
            ],
            "factions": [["dragon"]]
        }));
        let found = survey(&source, Team::Six).unwrap();
        assert_eq!(found.points[0], 1);
        assert_eq!(found.limits[..2], [1, 2]);
        let total = found.points.iter().sum::<usize>() + found.others;
        assert_eq!(total, eligible(&source).unwrap().len());
        // The second species limit needs two species, but both forms are one species.
        assert!(found.problems[0].starts_with("Machamp and its Shadow: the team needs 2"));
        let rest = &found.problems[1..];
        assert!(rest.contains(&"The cheapest team of 6 costs 12. The budget is 10 points.".into()));
        assert!(rest.contains(&"No faction has 6 Pokémon in this cup.".into()));
        assert_eq!(survey(&source, Team::Three).unwrap().problems, [""; 0]);
    }

    #[test]
    fn a_sum_of_decimal_costs_is_not_over_an_equal_budget() {
        let source = draft(json!({"budget": 0.6, "floor": 0.1}));
        assert_eq!(survey(&source, Team::Six).unwrap().problems, [""; 0]);
        let rules = Team::Six.rules(&source);
        assert_eq!(rules.most(PointValue(0.1), 6), Some(6));
        let source = draft(json!({"budget": 0.5, "floor": 0.1}));
        let found = survey(&source, Team::Six).unwrap();
        assert_eq!(
            found.problems,
            ["The cheapest team of 6 costs 0.6. The budget is 0.5 points."]
        );
    }

    #[test]
    fn a_budget_that_each_team_fits_is_idle() {
        let idle = |rules| Team::Six.rules(&draft(rules)).budget_is_idle(6);
        assert!(idle(json!({"budget": 10, "floor": 1})));
        let cost = json!([{"cost": 2, "filter": {"baseForm": "machamp"}}]);
        assert!(!idle(json!({"budget": 10, "floor": 1, "points": cost})));
        assert!(!idle(json!({"floor": 1})));
    }

    #[test]
    fn a_survey_finds_a_cup_without_enough_separate_types() {
        let apart = "The cup does not have 6 Pokémon without a shared type.";
        let mut source = draft(json!({"noSharedTypes": true}));
        // Each form has the Fire or the Fighting type, so a team can have two of them.
        assert_eq!(survey(&source, Team::Six).unwrap().problems, [apart]);
        source.types.clear();
        assert_eq!(survey(&source, Team::Six).unwrap().problems, [""; 0]);
        let forms = |list: &[[Type; 2]], size| Apart::new(list.iter().copied()).fits(&[], size);
        let (a, b, c, d) = (Type::Fire, Type::Water, Type::Grass, Type::Ice);
        // The first pair that fits is not always correct.
        assert!(forms(&[[a, b], [a, c], [b, d]], 2));
        assert!(!forms(&[[a, b], [a, c], [a, d]], 2));
        assert!(forms(&[[a, b], [a, Type::None], [b, Type::None]], 2));
        let list = [[a, b], [c, d], [c, Type::None], [d, Type::None]];
        let apart = Apart::new(list.into_iter());
        assert!(apart.fits(&[0, 2], 3) && !apart.fits(&[0, 1], 3) && !apart.fits(&[1, 2], 2));
    }

    #[test]
    fn the_species_rule_of_the_six_applies_to_the_three() {
        let mut source = draft(json!({"uniqueDex": true}));
        source.advanced = serde_json::from_value(json!({
            "roster": {"uniqueDex": true},
            "selected": {"limits": [{"min": 2, "filter": {"baseForm": "machamp"}}]}
        }))
        .unwrap();
        assert_eq!(
            survey(&source, Team::Three).unwrap().problems,
            ["Machamp and its Shadow: the team needs 2, but the cup has 1."]
        );
    }

    #[test]
    fn a_cup_must_fill_each_team() {
        let cup = |ids: &[&str], rules: Value| {
            let forms: Vec<_> = ids.iter().map(|id| json!({"form": id})).collect();
            let mut source = draft(json!({}));
            source.types.clear();
            source.advanced =
                serde_json::from_value(json!({"eligibility": {"or": forms}, "roster": rules}))
                    .unwrap();
            problems(&source, &eligible(&source).unwrap()).unwrap()
        };
        // Six forms of five species are a legal team, unless a rule asks for six species.
        let five = [
            "machamp",
            "machamp_shadow",
            "medicham",
            "swampert",
            "venusaur",
            "charizard",
        ];
        assert_eq!(cup(&five, json!({})), [""; 0]);
        let species = "The team needs 6 species, but the cup has 5.";
        assert_eq!(cup(&five, json!({"uniqueDex": true})), [species]);
        let few = "The team needs 6 Pokémon, but the cup has 5.";
        assert_eq!(cup(&five[1..], json!({"noSharedTypes": true})), [few]);
        let most = |max| json!({"limits": [{"max": max, "filter": {"type": "fighting"}}]});
        assert_eq!(cup(&five, most(3)), [""; 0]);
        let fighting = "Fighting: at most 2, so the team needs 4 other Pokémon. The cup has 3.";
        assert_eq!(cup(&five, most(2)), [fighting]);
    }

    #[test]
    fn two_limits_of_one_group_must_agree() {
        let source = draft(json!({"limits": [
            {"min": 2, "max": 3, "filter": {"type": "water"}},
            {"max": 1, "filter": {"or": [{"type": "water"}]}}
        ]}));
        assert_eq!(
            survey(&source, Team::Six).unwrap().problems,
            ["Water: the team needs 2, but another limit permits 1."]
        );
    }

    #[test]
    fn a_search_result_depends_on_the_minimum_limits() {
        let selected = |six: Value, three: Value| -> Draft {
            Draft {
                advanced: serde_json::from_value(json!({"roster": six, "selected": three}))
                    .unwrap(),
                ..Draft::default()
            }
        };
        let pair = json!({"limits": [{"min": 2, "filter": {"baseForm": "machamp"}}]});
        let unique = selected(json!({"uniqueDex": true}), pair.clone());
        assert!(!selected(json!({}), pair).same_search(&unique));

        let limits = |min: Option<u8>, budget: u8| {
            draft(
                json!({"budget": budget, "limits": [{"min": min, "max": 6, "filter": {"type": "water"}}]}),
            )
        };
        assert!(limits(Some(2), 9).same_search(&limits(Some(2), 10)));
        assert!(limits(None, 9).same_search(&draft(json!({}))));
        assert!(!limits(Some(2), 9).same_search(&limits(Some(3), 9)));
    }
}
