use super::roster::PointValue;
use super::{Advanced, Draft, Filter, Limit, PointRule, TeamRules, snapshot};
use serde::Deserialize;

// Public format and ranking-set records also contain display and result metadata.
// Only the rules document controls the local draft.
#[derive(Deserialize)]
struct Format {
    #[serde(alias = "formatName")]
    name: String,
    rules: Rules,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Rules {
    league: i32,
    level_cap: i32,
    allowed_types: Vec<String>,
    banned_types: Vec<String>,
    shadow_allowed: bool,
    mega_allowed: bool,
    allowed_species: Vec<String>,
    banned_species: Vec<String>,
    #[serde(default)]
    include_low_stat_product: bool,
    #[serde(default)]
    team_rules: Team,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Team {
    max_megas: Option<u8>,
    #[serde(default)]
    unique_types: bool,
    #[serde(default)]
    factions: Vec<Faction>,
    #[serde(default)]
    limits: Vec<Restriction>,
    points: Option<Points>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Faction {
    name: String,
    types: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Restriction {
    name: String,
    pool: Pool,
    min: Option<u8>,
    max: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Points {
    budget: PointValue,
    floor: PointValue,
    costs: Vec<Price>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    points: PointValue,
    pool: Pool,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    content = "values",
    rename_all = "lowercase",
    deny_unknown_fields
)]
enum Pool {
    Species(Vec<String>),
    Tags(Vec<String>),
    Types(Vec<String>),
}

impl Pool {
    fn filter(self) -> Result<Filter, String> {
        let filters = match self {
            Self::Species(ids) if ids.len() <= 500 => {
                ids.into_iter().map(Filter::BaseForm).collect()
            }
            Self::Types(types) if types.len() <= 18 => {
                types.into_iter().map(Filter::Type).collect()
            }
            Self::Tags(tags)
                if tags.iter().all(|tag| {
                    matches!(
                        tag.as_str(),
                        "legendary" | "mythical" | "ultrabeast" | "mega"
                    )
                }) =>
            {
                tags.into_iter().map(Filter::Tag).collect()
            }
            _ => return Err("Unsupported PvPRank pool tag or too many pool entries.".into()),
        };
        Ok(Filter::Or(filters))
    }
}

fn label(name: String) -> Result<String, String> {
    if name.trim().is_empty() || name.chars().count() > 40 {
        return Err("Use 1 to 40 characters for a team rule name.".into());
    }
    Ok(name)
}

fn points(value: PointValue) -> Result<PointValue, String> {
    if value.0 > 1000.0 {
        return Err("PvPRank point values must be between 0 and 1000.".into());
    }
    Ok(value)
}

impl Team {
    fn roster(self) -> Result<TeamRules, String> {
        if self.factions.len() > 8 || self.limits.len() > 16 {
            return Err("PvPRank supports up to 8 factions and 16 limits.".into());
        }
        let mut roster = TeamRules {
            unique_dex: true,
            limits: vec![Limit {
                name: Some("Mega or Primal".into()),
                filter: Filter::Tag("mega".into()),
                min: None,
                max: Some(self.max_megas.unwrap_or(1)),
            }],
            no_shared_types: self.unique_types,
            ..TeamRules::default()
        };
        for faction in self.factions {
            roster.faction_names.push(label(faction.name)?);
            roster.factions.push(faction.types);
        }
        for rule in self.limits {
            roster.limits.push(Limit {
                name: Some(label(rule.name)?),
                filter: rule.pool.filter()?,
                min: rule.min,
                max: Some(rule.max),
            });
        }
        if let Some(prices) = self.points {
            if prices.costs.len() > 32 || prices.budget.0 == 0.0 {
                return Err("Use a positive team budget and up to 32 prices.".into());
            }
            roster.budget = Some(points(prices.budget)?);
            roster.floor = Some(points(prices.floor)?);
            for price in prices.costs {
                roster.points.push(PointRule {
                    filter: price.pool.filter()?,
                    cost: points(price.points)?,
                });
            }
        }
        Ok(roster)
    }
}

pub fn import_pvprank(json: &str) -> Result<Draft, String> {
    if json.len() > 4 * 1024 * 1024 {
        return Err("Select a PvPRank file of 4 MiB or less.".into());
    }
    let invalid = |e| format!("Invalid PvPRank format. {e}");
    let input: serde_json::Value = serde_json::from_str(json).map_err(invalid)?;
    if !input.is_object() {
        return Err("Use a PvPRank format or its rules. A rankings list has no cup rules.".into());
    }
    let Format { name, rules } = if input.get("rules").is_some() {
        serde_json::from_str(json).map_err(invalid)?
    } else {
        Format {
            name: "Imported PvPRank format".into(),
            rules: serde_json::from_str(json).map_err(invalid)?,
        }
    };
    if !matches!(rules.level_cap, 40 | 41 | 50 | 51) {
        return Err("Use a PvPRank level cap of 40, 41, 50 or 51.".into());
    }
    for (kind, allowed, banned, max) in [
        ("type", &rules.allowed_types, &rules.banned_types, 18),
        (
            "species",
            &rules.allowed_species,
            &rules.banned_species,
            1500,
        ),
    ] {
        if allowed.len() > max || banned.len() > max {
            return Err(format!("Use at most {max} entries in a {kind} list."));
        }
        if let Some(value) = allowed.iter().find(|v| banned.contains(v)) {
            return Err(format!("The {kind} {value} is both allowed and banned."));
        }
    }
    let draft = Draft {
        name,
        cp: rules.league,
        level_cap: rules.level_cap,
        types: rules.allowed_types,
        excluded_types: rules.banned_types,
        shadows: rules.shadow_allowed,
        megas: rules.mega_allowed,
        bans: rules.banned_species,
        exceptions: rules.allowed_species,
        shields: 1,
        moves: vec![],
        advanced: Some(Advanced {
            expand_exceptions: true,
            stat_product_floor: !rules.include_low_stat_product,
            roster: Some(rules.team_rules.roster()?),
            ..Advanced::default()
        }),
    };
    draft.validate(snapshot()?)?;
    Ok(draft)
}
