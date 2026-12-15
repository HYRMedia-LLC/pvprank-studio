use super::{Draft, MoveOverride, snapshot};
use pvpoke_rust::{
    damage::Type,
    gamemaster::{Filter, FilterType},
    ranker::CUSTOM_CUP,
};
use serde::{Deserialize, Serialize};

const MAX_OVERRIDES: usize = 100;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
    name: String,
    title: String,
    league: i32,
    level_cap: Option<i32>,
    include: Vec<Rule>,
    exclude: Vec<Rule>,
    #[serde(default)]
    overrides: Vec<Moves>,
    use_default_movesets: Option<u8>,
    #[serde(default)]
    exclude_low_pokemon: u8,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Moves {
    species_id: String,
    fast_move: String,
    charged_moves: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Rule {
    filter_type: Kind,
    values: Vec<String>,
    name: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Type,
    Id,
    Tag,
}

impl From<Rule> for Filter {
    fn from(rule: Rule) -> Self {
        Self {
            filter_type: match rule.filter_type {
                Kind::Type => FilterType::Type,
                Kind::Id => FilterType::Id,
                Kind::Tag => FilterType::Tag,
            },
            values: rule.values,
            numbers: vec![],
            leagues: vec![],
            include_shadows: false,
        }
    }
}

fn add(rules: &mut Vec<Rule>, filter_type: Kind, values: Vec<String>) {
    if !values.is_empty() {
        let name = match filter_type {
            Kind::Type => "Type",
            Kind::Id => "Species",
            Kind::Tag => "Tag",
        };
        rules.push(Rule {
            filter_type,
            values,
            name: Some(name.into()),
        });
    }
}

pub(super) fn filters(draft: &Draft) -> (Vec<Rule>, Vec<Rule>) {
    let mut include = vec![];
    // A lone ID inclusion is an allowlist in PvPoke. Keep an open cup open.
    let types = if draft.types.is_empty() && !draft.exceptions.is_empty() {
        Type::ALL
            .into_iter()
            .filter(|t| *t != Type::None)
            .map(|t| t.as_str().into())
            .collect()
    } else {
        draft.types.clone()
    };
    add(&mut include, Kind::Type, types);
    add(&mut include, Kind::Id, draft.exceptions.clone());
    let mut exclude = vec![];
    let mut tags = vec![];
    if !draft.shadows {
        tags.push("shadow".into());
    }
    if !draft.megas {
        tags.push("mega".into());
    }
    add(&mut exclude, Kind::Tag, tags);
    add(&mut exclude, Kind::Type, draft.excluded_types.clone());
    add(&mut exclude, Kind::Id, draft.bans.clone());
    (include, exclude)
}

pub fn import_pvpoke(json: &str) -> Result<Draft, String> {
    let s: Settings =
        serde_json::from_str(json).map_err(|e| format!("Invalid PvPoke settings. {e}"))?;
    if s.level_cap.is_some_and(|cap| cap > 50) {
        return Err("Use a PvPoke level cap of 50 or less.".into());
    }
    if s.overrides.len() > MAX_OVERRIDES {
        return Err("PvPoke accepts at most 100 move overrides.".into());
    }
    if s.name != CUSTOM_CUP {
        return Err("Use settings from PvPoke Custom Rankings.".into());
    }
    if s.use_default_movesets.is_some_and(|mode| mode != 1) {
        return Err("Studio requires Force mode. Enable Use League Default Movesets.".into());
    }
    if s.exclude_low_pokemon != 0 {
        return Err("Disable Exclude Low-Performing Pokemon before import.".into());
    }
    let mut draft = Draft {
        name: s.title,
        cp: s.league,
        level_cap: s.level_cap.unwrap_or_else(super::default_cap),
        advanced: None,
        shields: 1,
        types: vec![],
        excluded_types: vec![],
        bans: vec![],
        exceptions: vec![],
        shadows: true,
        megas: true,
        moves: s
            .overrides
            .into_iter()
            .map(|m| MoveOverride {
                id: m.species_id,
                fast: m.fast_move,
                charged: m.charged_moves,
            })
            .collect(),
    };
    for rule in s.include {
        if rule.values.is_empty() {
            return Err("An empty include filter would change eligibility.".into());
        }
        match rule.filter_type {
            Kind::Type if draft.types.is_empty() => draft.types = rule.values,
            Kind::Id if draft.exceptions.is_empty() => draft.exceptions = rule.values,
            Kind::Tag => return Err("Studio cannot require a tag.".into()),
            _ => {
                return Err(
                    "Studio supports one type filter and one ID filter for inclusion.".into(),
                );
            }
        }
    }
    if draft.types.is_empty() && !draft.exceptions.is_empty() {
        return Err("An ID-only allowlist cannot be represented as exceptions.".into());
    }
    for rule in s.exclude {
        match rule.filter_type {
            Kind::Type => draft.excluded_types.extend(rule.values),
            Kind::Id => draft.bans.extend(rule.values),
            Kind::Tag => {
                for tag in rule.values {
                    match tag.as_str() {
                        "shadow" => draft.shadows = false,
                        "mega" => draft.megas = false,
                        _ => return Err(format!("Unsupported exclusion tag '{tag}'.")),
                    }
                }
            }
        }
    }
    draft.validate(snapshot()?)?;
    Ok(draft)
}

pub fn export_pvpoke(draft: &Draft) -> Result<String, String> {
    draft.validate(snapshot()?)?;
    if draft.level_cap > 50 {
        return Err("PvPoke settings require a level cap of 50 or less.".into());
    }
    if let Some(rules) = &draft.advanced {
        let mut groups = vec![];
        if rules.stat_product_floor {
            groups.push("stat product floor");
        }
        if draft.expand_exceptions() && !draft.exceptions.is_empty() {
            groups.push("Shadow and XS exceptions");
        }
        if rules.eligibility.is_some() {
            groups.push("nested eligibility");
        }
        if rules.roster.is_some() {
            groups.push("roster rules");
        }
        if rules.selected.is_some() {
            groups.push("selected team rules");
        }
        if !groups.is_empty() {
            return Err(format!(
                "PvPoke settings would omit {}. Export a Studio project instead.",
                groups.join(", ")
            ));
        }
    }
    if draft.moves.len() > MAX_OVERRIDES {
        return Err("PvPoke accepts at most 100 move overrides.".into());
    }
    if draft.shields != 1 {
        return Err("PvPoke settings omit shield counts. Use the one-shield scenario.".into());
    }
    let (include, exclude) = filters(draft);
    let settings = Settings {
        name: CUSTOM_CUP.into(),
        title: draft.name.clone(),
        league: draft.cp,
        level_cap: Some(draft.level_cap),
        include,
        exclude,
        overrides: draft
            .moves
            .iter()
            .map(|m| Moves {
                species_id: m.id.clone(),
                fast_move: m.fast.clone(),
                charged_moves: m.charged.clone(),
            })
            .collect(),
        use_default_movesets: Some(1),
        exclude_low_pokemon: 0,
    };
    serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())
}
