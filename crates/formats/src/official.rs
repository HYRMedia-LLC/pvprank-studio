//! The method and the data of the official rankings on PvPRank and PvPoke.

use super::{
    Draft,
    data::{League, data, leagues},
    eligibility, pvpoke,
};
use pvpoke_rust::{
    damage::Type,
    gamemaster::{Cup, GameMaster, OverrideEntry, RankingEntry, Scenario},
    ranker::{self, Config},
};

/// The league that a cup belongs to. Its CP limit and its Mega switch decide, and no other rule.
pub fn league(draft: &Draft) -> Result<&'static League, String> {
    let at_cp = || leagues().iter().filter(|league| league.cp == draft.cp);
    at_cp()
        .find(|league| league.megas == draft.megas)
        .or_else(|| at_cp().next())
        .ok_or_else(|| super::UNKNOWN_CP.into())
}

/// The rules that decide a ranking, without the name, the team rules and the local settings.
pub(super) fn ranking_rules(draft: &Draft) -> Draft {
    let mut rules = Draft {
        name: String::new(),
        shields: 1,
        ..draft.clone()
    };
    if let Some(advanced) = &mut rules.advanced {
        advanced.roster = None;
        advanced.selected = None;
        if *advanced == super::Advanced::default() {
            rules.advanced = None;
        }
    }
    let every_type = Type::ALL.iter().filter(|t| **t != Type::None).count();
    if rules.types.len() == every_type {
        rules.types.clear();
    }
    for list in [
        &mut rules.types,
        &mut rules.excluded_types,
        &mut rules.bans,
        &mut rules.exceptions,
    ] {
        list.sort();
    }
    rules.moves.sort_by(|a, b| a.id.cmp(&b.id));
    rules
}

/// The league or cup whose official ranking has exactly the rules of `draft`. An import from
/// PvPRank has none: it always sets `expand_exceptions`, and PvPRank ranks it as a custom format.
pub fn official_cup(draft: &Draft) -> Option<&'static str> {
    let mut rules = ranking_rules(draft);
    if let Some((cup, _)) = data().cups.iter().find(|(_, cup)| *cup == rules) {
        return Some(cup);
    }
    // An open cup is the league with or without its stat minimum.
    if let Some(advanced) = &mut rules.advanced {
        advanced.stat_product_floor = false;
        if *advanced == super::Advanced::default() {
            rules.advanced = None;
        }
    }
    let open = Draft {
        name: String::new(),
        cp: draft.cp,
        types: vec![],
        bans: vec![],
        megas: draft.megas,
        ..Draft::default()
    };
    // PvPRank has no open list at 500 CP. Its league there is Little Cup.
    (rules == open && draft.cp != 500).then_some(if draft.megas { "mega" } else { "all" })
}

/// The official list of an open league, which gives a custom cup its moves and its low scores.
fn open_league(cp: i32) -> Result<Vec<RankingEntry>, String> {
    let list = data().open.get(&cp).cloned();
    list.ok_or_else(|| format!("No official ranking at {cp} CP."))
}

/// The eligible forms of a cup, without the data that selects moves.
pub(super) fn pool(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    let mut config = ranker::custom_config(cup(draft), draft.cp, Some(vec![]), None, vec![]);
    config.exclude_low = Some(false);
    config.species = eligibility::species(gm, draft)?;
    Ok(config)
}

pub(super) fn cup(draft: &Draft) -> Cup {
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
    cup
}

fn custom(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    let own = draft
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
    let mut config = ranker::custom_config(
        cup(draft),
        draft.cp,
        Some(open_league(draft.cp)?),
        data().mega.get(&draft.cp).cloned(),
        own,
    );
    config.species = eligibility::species(gm, draft)?;
    Ok(config)
}

/// The five official roles of a cup, as PvPRank ranks it. A league or an official cup without
/// changes uses its own data. Each other cup uses the method for custom formats.
pub fn ranking_setup(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    draft.validate(gm)?;
    if let Some(cup) = official_cup(draft) {
        return ranker::sources_config(gm, cup, draft.cp, &mut data().reader())
            .map_err(|e| e.to_string());
    }
    custom_ranking_setup(gm, draft)
}

/// `ranking_setup` with the method for custom formats, also when the draft has the rules of an
/// official cup.
pub fn custom_ranking_setup(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    draft.validate(gm)?;
    let mut config = custom(gm, draft)?;
    config.exclude_low = Some(true);
    Ok(config)
}

/// One battle between each two eligible forms with the official moves. No form is left out.
pub fn setup(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    let Some(cup) = official_cup(draft) else {
        return custom_setup(gm, draft);
    };
    draft.validate(gm)?;
    let mut config = ranker::sources_config(gm, cup, draft.cp, &mut data().reader())
        .map_err(|e| e.to_string())?;
    let floor = |a: &super::Advanced| a.stat_product_floor;
    config.cup.include_low_stat_product = !draft.advanced.as_ref().is_some_and(floor);
    Ok(battles(config, draft))
}

/// `setup` with the moves of a custom cup, also when the draft has the rules of an official cup.
pub fn custom_setup(gm: &GameMaster, draft: &Draft) -> Result<Config, String> {
    draft.validate(gm)?;
    Ok(battles(custom(gm, draft)?, draft))
}

fn battles(mut config: Config, draft: &Draft) -> Config {
    config.exclude_low = Some(false);
    config.scenarios = Some(vec![Scenario {
        shields: [draft.shields; 2],
        ..ranker::page_scenario()
    }]);
    config
}
