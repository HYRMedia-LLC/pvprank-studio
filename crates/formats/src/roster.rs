use super::{
    Draft, Filter, GameMaster, Type, eligibility::build, eligible, quick_add::match_names, range,
    snapshot, team::Team, unique, validate_type,
};
use pvpoke_rust::pokemon::Pokemon;
use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::collections::{HashMap, HashSet};

// Keep whole costs as JSON integers so existing project digests stay valid.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(try_from = "f64", into = "Number")]
pub struct PointValue(pub(super) f64);

impl PointValue {
    pub fn value(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for PointValue {
    type Error = &'static str;
    fn try_from(value: f64) -> Result<Self, Self::Error> {
        if (0.0..=f64::from(u32::MAX)).contains(&value) {
            Ok(Self(value))
        } else {
            Err("Use nonnegative point values within the supported range.")
        }
    }
}

impl From<PointValue> for Number {
    fn from(value: PointValue) -> Self {
        if value.0.fract() == 0.0 {
            Self::from(value.0 as u32)
        } else {
            Self::from_f64(value.0).expect("validated point value")
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct TeamRules {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget: Option<PointValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floor: Option<PointValue>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unique_dex: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub faction_names: Vec<String>,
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
    pub cost: PointValue,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub filter: Filter,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u8>,
}

#[derive(Debug, Default, Serialize)]
pub struct RosterCheck {
    pub legal: bool,
    pub points: f64,
    pub members: Vec<Member>,
    pub violations: Vec<String>,
}

/// Whether a Pokémon has one of the `types` of a faction.
pub(super) fn fits(types: &[String], p: &Pokemon<'_>) -> bool {
    let has = |t: &Type| types.iter().any(|name| name == t.as_str());
    p.data.types.iter().any(has)
}

/// Whether a sum of costs is over the budget. A sum of decimal costs has a small rounding error.
pub(super) fn over(points: f64, budget: f64) -> bool {
    points - budget > 8.0 * f64::EPSILON * points
}

/// A sum of costs without its rounding error.
pub(super) fn tidy(points: f64) -> f64 {
    (points * 1e6).round() / 1e6
}

/// A member of a checked roster.
#[derive(Debug, Serialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub points: f64,
}

impl TeamRules {
    pub(super) fn validate(&self, gm: &GameMaster, size: u8) -> Result<(), String> {
        if !self.faction_names.is_empty() && self.faction_names.len() != self.factions.len() {
            return Err("Enter a name for each faction.".into());
        }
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

    pub(super) fn cost(&self, gm: &GameMaster, p: &Pokemon<'_>) -> f64 {
        let rule = self.points.iter().find(|rule| rule.filter.matches(gm, p));
        rule.map_or(self.floor.unwrap_or_default(), |rule| rule.cost)
            .0
    }

    fn check(
        &self,
        gm: &GameMaster,
        label: &str,
        members: &[Pokemon<'_>],
        violations: &mut Vec<String>,
    ) {
        let names = |members: &[&Pokemon<'_>]| {
            let names: Vec<_> = members
                .iter()
                .map(|p| p.data.species_name.as_str())
                .collect();
            names.join(", ")
        };
        let all: Vec<_> = members.iter().collect();
        if self.unique_dex {
            let mut seen = HashSet::new();
            for p in members {
                if p.data.dex > 0 && seen.insert(p.data.dex) {
                    let same: Vec<_> = members
                        .iter()
                        .filter(|other| other.data.dex == p.data.dex)
                        .collect();
                    if same.len() > 1 {
                        violations.push(format!(
                            "The {label} has {} forms of one species: {}.",
                            same.len(),
                            names(&same)
                        ));
                    }
                }
            }
        }
        let points: f64 = members.iter().map(|p| self.cost(gm, p)).sum();
        if let Some(PointValue(budget)) = self.budget
            && over(points, budget)
        {
            violations.push(format!(
                "The {label} costs {} points. The budget is {budget}.",
                tidy(points)
            ));
        }
        for limit in &self.limits {
            let matching: Vec<_> = members
                .iter()
                .filter(|p| limit.filter.matches(gm, p))
                .collect();
            let max = limit.max.map_or(members.len(), usize::from);
            if (usize::from(limit.min.unwrap_or(0))..=max).contains(&matching.len()) {
                continue;
            }
            let pool = match (&limit.name, &limit.filter) {
                (Some(name), _) => name.clone(),
                (None, Filter::Type(_)) => format!("{}-type Pokémon", limit.filter.describe()),
                (None, filter) => format!("Pokémon in the group \"{}\"", filter.describe()),
            };
            let found = if matching.is_empty() {
                format!("No matches among {}.", names(&all))
            } else {
                format!("Found {} ({}).", matching.len(), names(&matching))
            };
            let count = match range(limit.min, limit.max) {
                count if count == "none" => "no".into(),
                count => count,
            };
            violations.push(format!("The {label} must include {count} {pool}. {found}"));
        }
        if self.no_shared_types {
            for (i, p) in members.iter().enumerate() {
                for other in &members[..i] {
                    for t in p.data.types {
                        if t != Type::None && other.data.types.contains(&t) {
                            violations.push(format!(
                                "{} and {} share the {} type.",
                                other.data.species_name,
                                p.data.species_name,
                                t.as_str()
                            ));
                        }
                    }
                }
            }
        }
        if !self.factions.is_empty()
            && !self
                .factions
                .iter()
                .any(|faction| members.iter().all(|p| fits(faction, p)))
        {
            violations.push(format!(
                "The {label} ({}) must fit one faction. The options are {}.",
                names(&all),
                self.factions
                    .iter()
                    .enumerate()
                    .map(|(i, f)| match self.faction_names.get(i) {
                        Some(name) => format!("{name} ({})", f.join("/")),
                        None => f.join("/"),
                    })
                    .collect::<Vec<_>>()
                    .join(" or ")
            ));
        }
    }
}

fn repeated(ids: &[String]) -> Option<&String> {
    let mut seen = std::collections::HashSet::new();
    ids.iter().find(|id| !seen.insert(*id))
}

/// The form of each ID or name, and the number of entries. A name without a form becomes a
/// violation. An empty name is not an entry.
fn named(gm: &GameMaster, names: &[String], violations: &mut Vec<String>) -> (Vec<String>, usize) {
    let before = violations.len();
    let mut ids = vec![];
    for name in names {
        if gm
            .pokemon_by_id(name)
            .is_some_and(|p| p.species_id == *name)
        {
            ids.push(name.clone());
            continue;
        }
        for found in match_names(name) {
            match found.form() {
                Ok(id) => ids.push(id),
                Err(e) => violations.push(e),
            }
        }
    }
    let entries = ids.len() + violations.len() - before;
    (ids, entries)
}

/// Checks the forms in `roster`, and the three that a player selects from it. Each entry is a form
/// ID or a name.
pub fn check_roster(
    draft: &Draft,
    roster: &[String],
    selected: &[String],
) -> Result<RosterCheck, String> {
    let gm = snapshot()?;
    let name = |id: &String| {
        gm.pokemon_by_id(id)
            .map_or_else(|| id.clone(), |p| p.species_name.clone())
    };
    let pool = eligible(draft)?;
    let mut result = RosterCheck::default();
    let violations = &mut result.violations;
    let (roster, entries) = &named(gm, roster, violations);
    if *entries != 6 {
        violations.push("Enter exactly six forms for the roster.".into());
    }
    if let Some(id) = repeated(roster) {
        violations.push(format!("The roster has {} more than one time.", name(id)));
    }
    for id in roster {
        if !pool.contains(id) {
            violations.push(format!("{} is not eligible for the cup.", name(id)));
        }
    }
    let valid_roster = violations.is_empty();
    let advanced = draft.advanced.as_ref();
    if valid_roster {
        let team = roster
            .iter()
            .map(|id| build(gm, draft, id))
            .collect::<Result<Vec<_>, _>>()?;
        let none = TeamRules::default();
        let rules = advanced.and_then(|a| a.roster.as_ref()).unwrap_or(&none);
        rules.check(gm, "roster", &team, violations);
        result.members = team
            .iter()
            .map(|p| Member {
                id: p.species_id.clone(),
                name: p.data.species_name.clone(),
                points: rules.cost(gm, p),
            })
            .collect();
        result.points = tidy(result.members.iter().map(|m| m.points).sum());
    }

    let before = violations.len();
    let (selected, entries) = &named(gm, selected, violations);
    if *entries > 0 {
        if *entries != 3 {
            violations.push("Select exactly three forms or leave the selection empty.".into());
        }
        if let Some(id) = repeated(selected) {
            violations.push(format!(
                "The selected team has {} more than one time.",
                name(id)
            ));
        }
        for id in selected {
            if !roster.contains(id) {
                violations.push(format!("{} is not in the roster.", name(id)));
            }
        }
        if valid_roster
            && violations.len() == before
            && let Some(rules) = advanced.and_then(|a| a.selected.as_ref())
        {
            let team = selected
                .iter()
                .map(|id| build(gm, draft, id))
                .collect::<Result<Vec<_>, _>>()?;
            rules.check(gm, "selected team", &team, violations);
        }
    }
    result.legal = violations.is_empty();
    Ok(result)
}

/// Forms that each legal roster needs some of.
#[derive(Debug)]
pub struct Need {
    /// The forms, each with a group. A roster can use one form of each group.
    pub forms: HashMap<String, usize>,
    pub count: usize,
}

impl Need {
    /// Whether the forms are enough.
    pub fn met(&self) -> bool {
        self.forms.values().collect::<HashSet<_>>().len() >= self.count
    }
}

impl Draft {
    /// Whether a search of both drafts has the same results. The search uses `roster_needs`, and
    /// not the name, the costs and the factions.
    pub fn same_search(&self, other: &Self) -> bool {
        let needs = |draft: &Self| {
            [Team::Six, Team::Three].map(|team| {
                let rules = team.rules(draft);
                let limits = rules.limits.into_iter().map(|limit| {
                    let max = limit.max.filter(|max| *max < team.size());
                    (limit.filter, limit.min.filter(|min| *min > 0), max)
                });
                let limits = limits.filter(|(_, min, max)| min.or(*max).is_some());
                (rules.unique_dex, limits.collect::<Vec<_>>())
            })
        };
        self.same_results(other) && needs(self) == needs(other)
    }
}

/// What the forms `ids` of a cup must supply for a legal roster: enough Pokémon for each team, the
/// minimum of each limit, and the other Pokémon that a maximum needs. Point budgets, factions and
/// shared types are not here.
pub fn roster_needs(draft: &Draft, ids: &[String]) -> Result<Vec<Need>, String> {
    let gm = snapshot()?;
    let field = ids
        .iter()
        .map(|id| build(gm, draft, id))
        .collect::<Result<Vec<_>, _>>()?;
    let mut needs = vec![];
    let species = Team::Six.rules(draft).unique_dex;
    for team in [Team::Six, Team::Three] {
        let rules = team.rules(draft);
        let size = usize::from(team.size());
        // The three are a part of the six, so the species rule of the six applies to them too.
        let one = species || rules.unique_dex;
        let mut need = |count: usize, wanted: &dyn Fn(&Pokemon<'_>) -> bool| {
            let forms = ids.iter().zip(&field).enumerate();
            let forms = forms
                .filter(|(_, (_, p))| wanted(p))
                .map(|(i, (id, p))| (id.clone(), if one { p.data.dex as usize } else { i }))
                .collect();
            needs.push(Need { forms, count });
        };
        // A cup with enough Pokémon for the six has enough for the three.
        if team == Team::Six || one != species {
            need(size, &|_| true);
        }
        for limit in &rules.limits {
            if let Some(min) = limit.min {
                need(min.into(), &|p| limit.filter.matches(gm, p));
            }
            if let Some(max) = limit.max.map(usize::from).filter(|max| *max < size) {
                need(size - max, &|p| !limit.filter.matches(gm, p));
            }
        }
    }
    Ok(needs)
}
