mod eligibility;
mod pvpoke;
mod pvprank;
pub use pvprank::{Proposal, import_pvprank, prepare_pvprank};
pub mod quick_add;
mod roster;

use pvpoke_rust::{
    damage::Type,
    gamemaster::{Cup, GameMaster, OverrideEntry, PokemonData, Scenario},
    ranker::{self, Config},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};

pub use eligibility::{Explanation, Filter, explain};
pub use pvpoke::{export_pvpoke, import_pvpoke};
pub use roster::{Limit, PointRule, PointValue, RosterCheck, TeamRules, check_roster};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub name: String,
    pub cp: i32,
    #[serde(default = "default_cap", skip_serializing_if = "is_default_cap")]
    pub level_cap: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advanced: Option<Advanced>,
    pub shields: i32,
    pub types: Vec<String>,
    pub excluded_types: Vec<String>,
    pub bans: Vec<String>,
    pub exceptions: Vec<String>,
    pub shadows: bool,
    pub megas: bool,
    pub moves: Vec<MoveOverride>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveOverride {
    pub id: String,
    pub fast: String,
    pub charged: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Advanced {
    #[serde(
        default,
        rename = "statProductFloor",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub stat_product_floor: bool,
    #[serde(
        default,
        rename = "expandExceptions",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub expand_exceptions: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eligibility: Option<Filter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roster: Option<TeamRules>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<TeamRules>,
}

fn default_cap() -> i32 {
    50
}

fn is_default_cap(cap: &i32) -> bool {
    *cap == default_cap()
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            name: "Willpower Cup".into(),
            cp: 1500,
            level_cap: default_cap(),
            advanced: None,
            shields: 1,
            types: ["dark", "psychic", "fighting"].map(String::from).into(),
            excluded_types: vec![],
            bans: ["gardevoir", "zorua", "zoroark"].map(String::from).into(),
            exceptions: vec![],
            shadows: true,
            megas: false,
            moves: vec![],
        }
    }
}

fn unique<'a>(label: &str, values: impl IntoIterator<Item = &'a String>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for value in values {
        if !seen.insert(value) {
            return Err(format!("Duplicate {label} '{value}'."));
        }
    }
    Ok(())
}

fn form<'a>(gm: &'a GameMaster, id: &str) -> Result<&'a PokemonData, String> {
    gm.pokemon_by_id(id)
        .filter(|p| p.species_id == id)
        .ok_or_else(|| format!("Unknown form '{id}'."))
}

fn validate_type(name: &str) -> Result<(), String> {
    if !Type::ALL
        .iter()
        .any(|t| *t != Type::None && t.as_str() == name)
    {
        return Err(format!("Unknown type '{name}'."));
    }
    Ok(())
}

impl Draft {
    /// Whether an exception also admits the Shadow and XS forms of its species.
    pub fn expand_exceptions(&self) -> bool {
        self.shadows && self.advanced.as_ref().is_some_and(|a| a.expand_exceptions)
    }
    pub fn is_exception(&self, id: &str) -> bool {
        self.exceptions.iter().any(|candidate| candidate == id)
            || (self.expand_exceptions() && self.exceptions.contains(&eligibility::base_form(id)))
    }

    fn validate(&self, gm: &GameMaster) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Enter a cup name.".into());
        }
        if !matches!(self.cp, 500 | 1500 | 2500 | 10000) {
            return Err("Select a CP limit of 500, 1500, 2500 or 10000.".into());
        }
        if !(1..=51).contains(&self.level_cap) {
            return Err("Select a levelCap between 1 and 51.".into());
        }
        if let Some(advanced) = &self.advanced {
            if let Some(rule) = &advanced.eligibility {
                rule.validate(gm, 0)
                    .map_err(|e| format!("advanced.eligibility. {e}"))?;
            }
            if let Some(rules) = &advanced.roster {
                rules
                    .validate(gm, 6)
                    .map_err(|e| format!("advanced.roster. {e}"))?;
            }
            if let Some(rules) = &advanced.selected {
                rules
                    .validate(gm, 3)
                    .map_err(|e| format!("advanced.selected. {e}"))?;
            }
        }
        if !(0..=2).contains(&self.shields) {
            return Err("Select 0, 1 or 2 shields.".into());
        }
        unique("allowed type", &self.types)?;
        unique("excluded type", &self.excluded_types)?;
        for name in self.types.iter().chain(&self.excluded_types) {
            validate_type(name)?;
        }
        unique("ban", &self.bans)?;
        unique("exception", &self.exceptions)?;
        for id in self.bans.iter().chain(&self.exceptions) {
            form(gm, id)?;
        }
        unique("move override", self.moves.iter().map(|m| &m.id))?;
        for m in &self.moves {
            let p = form(gm, &m.id)?;
            if !p.fast_moves.contains(&m.fast) {
                return Err(format!("{} cannot use '{}' as a fast move.", m.id, m.fast));
            }
            if !(1..=2).contains(&m.charged.len()) {
                return Err(format!("Select one or two charged moves for {}.", m.id));
            }
            unique("charged move", &m.charged)?;
            for id in &m.charged {
                if !p.charged_moves.contains(id) {
                    return Err(format!("{} cannot use '{id}' as a charged move.", m.id));
                }
            }
        }
        Ok(())
    }
}

// Static so the linker keeps one copy of each file.
pub static GAME_MASTER: &str = include_str!("../../../data/gamemaster.json");
pub static PVPOKE_LICENSE: &str = include_str!("../../../data/LICENSE-pvpoke.txt");
pub static PVPOKE_SOURCE: &str = include_str!("../../../data/SOURCE.json");

pub fn snapshot() -> Result<&'static GameMaster, String> {
    static SNAPSHOT: LazyLock<Result<GameMaster, String>> =
        LazyLock::new(|| GameMaster::parse(GAME_MASTER.as_bytes()).map_err(|e| e.to_string()));
    SNAPSHOT.as_ref().map_err(Clone::clone)
}

pub fn setup(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    draft.validate(gm)?;
    let (include, exclude) = pvpoke::filters(draft);
    let mut cup = Cup {
        name: ranker::CUSTOM_CUP.into(),
        include: include.into_iter().map(Into::into).collect(),
        exclude: exclude.into_iter().map(Into::into).collect(),
        include_low_stat_product: !draft
            .advanced
            .as_ref()
            .is_some_and(|a| a.stat_product_floor),
        level_cap: Some(f64::from(draft.level_cap)),
        ..Cup::default()
    };
    if draft.expand_exceptions() {
        for rule in &mut cup.include {
            if matches!(rule.filter_type, pvpoke_rust::gamemaster::FilterType::Id) {
                rule.include_shadows = true;
            }
        }
    }
    let overrides = draft
        .moves
        .iter()
        .map(|m| OverrideEntry {
            species_id: m.id.clone(),
            fast_move: Some(m.fast.clone()),
            fast_move_array: false,
            charged_moves: Some(m.charged.clone()),
            extra_charged_moves: vec![],
            weight: None,
            editor_score: None,
            editor_notes: None,
        })
        .collect();
    let mut config = ranker::custom_config(cup, draft.cp, Some(vec![]), overrides);
    config.exclude_low = Some(false);
    config.species = eligibility::species(gm, draft)?;
    config.scenarios = Some(vec![Scenario {
        shields: [draft.shields; 2],
        ..ranker::page_scenario()
    }]);
    Ok(config)
}

pub fn eligible(draft: &Draft) -> Result<Vec<String>, String> {
    let gm = snapshot()?;
    ranker::pokemon_list(gm, &setup(gm, draft)?).map_err(|e| e.to_string())
}
