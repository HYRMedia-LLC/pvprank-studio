mod pvpoke;

use pvpoke_rust::{
    damage::Type,
    gamemaster::{Cup, GameMaster, OverrideEntry, Scenario},
    ranker::{self, Config},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};

pub use pvpoke::{export_pvpoke, import_pvpoke};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub name: String,
    pub cp: i32,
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

impl Default for Draft {
    fn default() -> Self {
        Self {
            name: "Willpower Cup".into(),
            cp: 1500,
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

impl Draft {
    fn validate(&self, gm: &GameMaster) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Enter a cup name.".into());
        }
        if !matches!(self.cp, 500 | 1500 | 2500 | 10000) {
            return Err("Select a CP limit of 500, 1500, 2500 or 10000.".into());
        }
        if !(0..=2).contains(&self.shields) {
            return Err("Select 0, 1 or 2 shields.".into());
        }
        unique("allowed type", &self.types)?;
        unique("excluded type", &self.excluded_types)?;
        for name in self.types.iter().chain(&self.excluded_types) {
            if !Type::ALL
                .iter()
                .any(|t| *t != Type::None && t.as_str() == name)
            {
                return Err(format!("Unknown type '{name}'."));
            }
        }
        unique("ban", &self.bans)?;
        unique("exception", &self.exceptions)?;
        let form = |id: &str| {
            gm.pokemon_by_id(id)
                .filter(|p| p.species_id == id)
                .ok_or_else(|| format!("Unknown form '{id}'."))
        };
        for id in self.bans.iter().chain(&self.exceptions) {
            form(id)?;
        }
        unique("move override", self.moves.iter().map(|m| &m.id))?;
        for m in &self.moves {
            let p = form(&m.id)?;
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

pub fn snapshot() -> Result<&'static GameMaster, String> {
    static SNAPSHOT: LazyLock<Result<GameMaster, String>> = LazyLock::new(|| {
        GameMaster::parse(include_bytes!("../../../data/gamemaster.json"))
            .map_err(|e| e.to_string())
    });
    SNAPSHOT.as_ref().map_err(Clone::clone)
}

pub fn setup(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    draft.validate(gm)?;
    let (include, exclude) = pvpoke::filters(draft);
    let cup = Cup {
        name: ranker::CUSTOM_CUP.into(),
        include: include.into_iter().map(Into::into).collect(),
        exclude: exclude.into_iter().map(Into::into).collect(),
        include_low_stat_product: true,
        ..Cup::default()
    };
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
