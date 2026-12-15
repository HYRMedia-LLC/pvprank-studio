use super::{
    Draft, Filter, GameMaster, Type, eligibility::build, eligible, snapshot, unique, validate_type,
};
use pvpoke_rust::pokemon::Pokemon;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct TeamRules {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<PointRule>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<Limit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub factions: Vec<Vec<String>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_shared_types: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PointRule {
    pub filter: Filter,
    pub cost: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub filter: Filter,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u8>,
}

#[derive(Debug, Default, Serialize)]
pub struct RosterCheck {
    pub legal: bool,
    pub points: u64,
    pub violations: Vec<String>,
}

impl TeamRules {
    pub(super) fn validate(&self, gm: &GameMaster, size: u8) -> Result<(), String> {
        for (i, point) in self.points.iter().enumerate() {
            point
                .filter
                .validate(gm, 0)
                .map_err(|e| format!("points[{i}]. {e}"))?;
        }
        for (i, limit) in self.limits.iter().enumerate() {
            limit
                .filter
                .validate(gm, 0)
                .map_err(|e| format!("limits[{i}]. {e}"))?;
            if limit.min.is_none() && limit.max.is_none()
                || limit.min.unwrap_or(0) > limit.max.unwrap_or(size)
                || limit.max.is_some_and(|max| max > size)
            {
                return Err(format!(
                    "limits[{i}] requires a minimum or maximum between 0 and {size}, in order."
                ));
            }
        }
        for (i, faction) in self.factions.iter().enumerate() {
            if faction.is_empty() {
                return Err(format!("factions[{i}] needs at least one type."));
            }
            unique("faction type", faction)?;
            for name in faction {
                validate_type(name).map_err(|e| format!("factions[{i}]. {e}"))?;
            }
        }
        Ok(())
    }

    fn check(
        &self,
        gm: &GameMaster,
        label: &str,
        members: &[Pokemon<'_>],
        violations: &mut Vec<String>,
    ) -> u64 {
        let ids = members
            .iter()
            .map(|p| p.species_id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let points = members
            .iter()
            .map(|p| {
                self.points
                    .iter()
                    .find(|rule| rule.filter.matches(gm, p))
                    .map_or(0, |rule| u64::from(rule.cost))
            })
            .sum();
        if let Some(budget) = self.budget
            && points > u64::from(budget)
        {
            violations.push(format!(
                "{label} ({ids}) costs {points} points. The budget is {budget}."
            ));
        }
        for limit in &self.limits {
            let matching: Vec<_> = members
                .iter()
                .filter(|p| limit.filter.matches(gm, p))
                .map(|p| p.species_id.as_str())
                .collect();
            let count = matching.len();
            let min = usize::from(limit.min.unwrap_or(0));
            let max = limit.max.map_or(members.len(), usize::from);
            if count < min || count > max {
                let filter =
                    serde_json::to_string(&limit.filter).expect("filters contain only JSON values");
                let affected = if matching.is_empty() {
                    ids.clone()
                } else {
                    matching.join(", ")
                };
                violations.push(format!("{label} ({affected}) has {count} matches for {filter}. The limit is {min} to {max}."));
            }
        }
        if self.no_shared_types {
            for (i, p) in members.iter().enumerate() {
                for other in &members[..i] {
                    for t in p.data.types {
                        if t != Type::None && other.data.types.contains(&t) {
                            violations.push(format!(
                                "{label} forbids shared types. {} and {} share {}.",
                                other.species_id,
                                p.species_id,
                                t.as_str()
                            ));
                        }
                    }
                }
            }
        }
        if !self.factions.is_empty()
            && !self.factions.iter().any(|faction| {
                members.iter().all(|p| {
                    p.data
                        .types
                        .iter()
                        .any(|t| faction.iter().any(|name| name == t.as_str()))
                })
            })
        {
            violations.push(format!(
                "{label} ({ids}) must fit one faction. The options are {}.",
                self.factions
                    .iter()
                    .map(|f| f.join("/"))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ));
        }
        points
    }
}

pub fn check_roster(
    draft: &Draft,
    roster: &[String],
    selected: &[String],
) -> Result<RosterCheck, String> {
    let gm = snapshot()?;
    let pool = eligible(draft)?;
    let mut result = RosterCheck::default();
    let violations = &mut result.violations;
    if roster.len() != 6 {
        violations.push("Enter exactly six forms for the roster.".into());
    }
    if !selected.is_empty() && selected.len() != 3 {
        violations.push("Select exactly three forms or leave the selection empty.".into());
    }
    if !violations.is_empty() {
        return Ok(result);
    }
    for (label, ids) in [("roster", roster), ("selection", selected)] {
        if let Err(e) = unique(label, ids) {
            violations.push(e);
        }
    }
    for id in selected {
        if !roster.contains(id) {
            violations.push(format!(
                "The selected form {id} is missing from the roster."
            ));
        }
    }
    for id in roster {
        if !pool.contains(id) {
            violations.push(format!("{id} is not eligible for the cup."));
        }
    }
    if violations.is_empty()
        && let Some(advanced) = &draft.advanced
    {
        if let Some(rules) = &advanced.roster {
            let team = roster
                .iter()
                .map(|id| build(gm, draft, id))
                .collect::<Result<Vec<_>, _>>()?;
            result.points = rules.check(gm, "Roster", &team, violations);
        }
        if !selected.is_empty()
            && let Some(rules) = &advanced.selected
        {
            let team = selected
                .iter()
                .map(|id| build(gm, draft, id))
                .collect::<Result<Vec<_>, _>>()?;
            rules.check(gm, "Selected team", &team, violations);
        }
    }
    result.legal = violations.is_empty();
    Ok(result)
}
