use super::roster::PointValue;
use super::{
    Advanced, Conditions, Draft, Filter, Limit, PointRule, TeamRules, quick_add::SpeciesList,
    snapshot,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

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

#[derive(Debug, Serialize)]
pub struct Proposal {
    pub draft: Draft,
    pub format: Value,
    /// What PvPRank holds in a different way.
    pub notes: Vec<String>,
}

fn public_pool(filter: &Filter) -> Result<Value, String> {
    let unsupported = || {
        format!(
            "PvPRank cannot hold the team rule group \"{}\". It takes a list of species, types or tags.",
            filter.describe()
        )
    };
    let Filter::Or(filters) = filter else {
        return Err(unsupported());
    };
    let mut kind = None;
    let mut values = vec![];
    for filter in filters {
        let (key, value) = match filter {
            Filter::BaseForm(id) => ("species", id),
            Filter::Type(name) => ("types", name),
            Filter::Tag(tag) => ("tags", tag),
            _ => return Err(unsupported()),
        };
        if kind.replace(key).is_some_and(|old| old != key) {
            return Err(unsupported());
        }
        values.push(value);
    }
    Ok(json!({"kind":kind.ok_or_else(unsupported)?, "values":values}))
}

fn public_team(team: &TeamRules) -> Result<Value, String> {
    let mut data = json!({"uniqueTypes":team.no_shared_types});
    let mut limits = vec![];
    for rule in &team.limits {
        let max = rule.max.ok_or_else(|| {
            format!(
                "PvPRank needs a maximum for the team rule \"{}\".",
                rule.name.clone().unwrap_or_else(|| rule.filter.describe())
            )
        })?;
        if rule.filter == Filter::Tag("mega".into()) && rule.min.is_none() {
            data["maxMegas"] = json!(max);
            continue;
        }
        let mut limit = json!({"name":rule.name,"pool":public_pool(&rule.filter)?,"max":max});
        if let Some(min) = rule.min {
            limit["min"] = json!(min);
        }
        limits.push(limit);
    }
    data["limits"] = json!(limits);
    data["factions"] = Value::Array(
        team.faction_names
            .iter()
            .zip(&team.factions)
            .map(|(name, types)| json!({"name":name,"types":types}))
            .collect(),
    );
    if let Some(budget) = team.budget {
        let mut costs = vec![];
        for price in &team.points {
            costs.push(json!({"points":price.cost,"pool":public_pool(&price.filter)?}));
        }
        data["points"] = json!({"budget":budget,"floor":team.floor,"costs":costs});
    }
    Ok(data)
}

/// Return a local proposal. The designer must adopt any default roster rules before staging.
pub fn prepare_pvprank(draft: &Draft) -> Result<Proposal, String> {
    use super::{Type, eligible, form_name};
    draft.validate(snapshot()?)?;
    let advanced = draft.advanced.clone().unwrap_or_default();
    if let Some(rules) = &advanced.selected {
        return Err(format!(
            "PvPRank cannot hold rules for the selected three. {}",
            rules.describe().join(" ")
        ));
    }
    let mut notes = vec![];
    let mut bans = draft.bans.clone();
    if advanced.eligibility.is_some() {
        let open = Conditions::default().apply(draft);
        let field: HashSet<_> = eligible(draft)?.into_iter().collect();
        let mut out = eligible(&open)?;
        out.retain(|id| !field.contains(id));
        bans = SpeciesList::Bans.add(&open, &out).bans;
        notes.push(format!(
            "PvPRank has no filters, so Studio sends them as {} bans. A new Pokémon does not get a ban by itself. Prepare the cup again after an update of the game data.",
            bans.len() - draft.bans.len()
        ));
    }
    let types = if draft.types.is_empty() {
        Type::ALL
            .into_iter()
            .filter(|t| *t != Type::None)
            .map(|t| t.as_str().to_owned())
            .filter(|name| !draft.excluded_types.contains(name))
            .collect()
    } else {
        draft.types.clone()
    };
    if types.is_empty() {
        return Err("PvPRank needs at least one allowed type.".into());
    }
    let mut format = json!({"name":draft.name,"rules":{
        "league":draft.cp,"levelCap":draft.level_cap,"allowedTypes":types,
        "bannedTypes":draft.excluded_types,"shadowAllowed":draft.shadows,"megaAllowed":draft.megas,
        "allowedSpecies":draft.exceptions,"bannedSpecies":bans,
        "includeLowStatProduct":!advanced.stat_product_floor
    }});
    if let Some(team) = &advanced.roster {
        format["rules"]["teamRules"] = public_team(team)?;
    }
    let imported = import_pvprank(&format.to_string())?;
    let roster = imported.advanced.as_ref().and_then(|a| a.roster.clone());
    if advanced.roster.is_some() && advanced.roster != roster {
        let lines = |team: &Option<TeamRules>| team.iter().flat_map(TeamRules::describe).collect();
        let (ours, theirs): (Vec<String>, Vec<String>) = (lines(&advanced.roster), lines(&roster));
        let only = |a: &[String], b: &[String]| {
            let lines: Vec<_> = a.iter().filter(|line| !b.contains(line)).cloned().collect();
            if lines.is_empty() {
                "none".into()
            } else {
                lines.join(" ")
            }
        };
        return Err(format!(
            "PvPRank would change the team rules. Your rules that change: {} The rules of PvPRank: {}",
            only(&ours, &theirs),
            only(&theirs, &ours)
        ));
    }
    let mut local = eligible(draft)?;
    let mut remote = eligible(&imported)?;
    local.sort();
    remote.sort();
    if local != remote {
        let changed: Vec<_> = local
            .iter()
            .filter(|id| !remote.contains(id))
            .chain(remote.iter().filter(|id| !local.contains(id)))
            .map(|id| form_name(id))
            .collect();
        let more = changed.len().saturating_sub(5);
        return Err(format!(
            "PvPRank would change which Pokémon can enter: {}{}. A ban there also covers the Shadow form. Check the exceptions, the bans and the conditions.",
            changed[..changed.len() - more].join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        ));
    }
    if local.len() < 6 {
        return Err("Select at least six eligible forms for PvPRank.".into());
    }
    let mut proposal = draft.clone();
    proposal.advanced.get_or_insert_default().roster = roster;
    Ok(Proposal {
        draft: proposal,
        format,
        notes,
    })
}
