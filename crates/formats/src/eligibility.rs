use super::{Draft, GameMaster, PokemonData, Type, form, snapshot, validate_type};
use pvpoke_rust::gamemaster::base_id;
use pvpoke_rust::pokemon::{Arena, Pokemon, knows_move, knows_move_type};
use pvpoke_rust::roster::{self, Exclusion, ListOptions};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Filter {
    And(Vec<Filter>),
    Or(Vec<Filter>),
    Not(Box<Filter>),
    Type(String),
    TypeCount(u8),
    Form(String),
    BaseForm(String),
    Species(String),
    Family(String),
    Tag(String),
    Move(String),
    MoveType(String),
    Dex([i32; 2]),
    Generation(u8),
    Stage(i32),
    Xl(bool),
    Cost(i32),
    Distance(i32),
}

/// Whether a ban on `listed` also covers the form `id`: the form, and its Shadow and XS forms.
pub fn covers(listed: &str, id: &str) -> bool {
    listed == id || listed == base_id(id)
}

/// The last Pokédex number of each generation but the ninth.
const GENERATIONS: [i32; 8] = [151, 251, 386, 493, 649, 721, 807, 905];

/// The Pokédex numbers of generation `n`, from 1 to 9.
pub(super) fn dex_range(n: u8) -> [i32; 2] {
    let last = |n: u8| {
        usize::from(n)
            .checked_sub(1)
            .and_then(|i| GENERATIONS.get(i))
    };
    [
        last(n.saturating_sub(1)).map_or(1, |last| last + 1),
        last(n).copied().unwrap_or(9999),
    ]
}

/// The generation, from 1 to 9, that introduced a Pokédex number.
pub(super) fn generation(dex: i32) -> u8 {
    1 + GENERATIONS.iter().filter(|last| **last < dex).count() as u8
}

impl Filter {
    pub(super) fn validate(&self, gm: &GameMaster, depth: usize) -> Result<(), String> {
        if depth > 16 {
            return Err("Limit filter nesting to 16 levels.".into());
        }
        match self {
            Self::And(children) | Self::Or(children) => {
                if children.is_empty() {
                    return Err("Enter at least one condition per group.".into());
                }
                for (i, child) in children.iter().enumerate() {
                    child
                        .validate(gm, depth + 1)
                        .map_err(|e| format!("Condition {i}. {e}"))?;
                }
            }
            Self::Not(child) => child.validate(gm, depth + 1)?,
            Self::Type(name) | Self::MoveType(name) => validate_type(name)?,
            Self::TypeCount(n) if !(1..=2).contains(n) => {
                return Err("Use typeCount 1 or 2.".into());
            }
            Self::Form(id) | Self::BaseForm(id) | Self::Species(id) | Self::Family(id) => {
                form(gm, id)?;
            }
            Self::Tag(tag) if !gm.pokemon.iter().any(|p| p.has_tag(tag)) => {
                return Err(format!("Unknown tag '{tag}'."));
            }
            Self::Move(id) if gm.move_data(id).is_none() => {
                return Err(format!("Unknown move '{id}'."));
            }
            Self::Dex([min, max]) if *min < 1 || max < min => {
                return Err("Enter a positive, ordered dex range.".into());
            }
            Self::Generation(n) if !(1..=9).contains(n) => {
                return Err("Use generation 1 to 9.".into());
            }
            Self::Stage(n) if !(0..=3).contains(n) => return Err("Use stage 0 to 3.".into()),
            Self::Cost(n) | Self::Distance(n) if *n < 0 => {
                return Err("Use a nonnegative cost or distance.".into());
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn matches(&self, gm: &GameMaster, p: &Pokemon<'_>) -> bool {
        let data = p.data;
        match self {
            Self::And(children) => children.iter().all(|f| f.matches(gm, p)),
            Self::Or(children) => children.iter().any(|f| f.matches(gm, p)),
            Self::Not(child) => !child.matches(gm, p),
            Self::Type(name) => data.types.iter().any(|t| t.as_str() == name),
            Self::TypeCount(count) => *count == if data.types[1] == Type::None { 1 } else { 2 },
            Self::Form(id) => *id == data.species_id,
            Self::BaseForm(id) => covers(id, &data.species_id),
            Self::Species(id) => gm
                .pokemon_by_id(id)
                .is_some_and(|other| other.dex == data.dex),
            Self::Family(id) => gm.pokemon_by_id(id).is_some_and(|other| {
                other.dex == data.dex
                    || other
                        .family
                        .as_ref()
                        .zip(data.family.as_ref())
                        .is_some_and(|(a, b)| a.id == b.id)
            }),
            Self::Tag(tag) => data.has_tag(tag),
            Self::Move(id) => knows_move(p, id),
            Self::MoveType(name) => knows_move_type(p, name),
            Self::Dex([min, max]) => (*min..=*max).contains(&data.dex),
            Self::Generation(n) => *n == generation(data.dex),
            Self::Stage(stage) => data.evolution_stage() == *stage,
            Self::Xl(xl) => (p.level > 40.0) == *xl,
            Self::Cost(cost) => data.third_move_cost == Some(*cost),
            Self::Distance(distance) => data.buddy_distance == *distance,
        }
    }
}

pub(super) fn build<'a>(
    gm: &'a GameMaster,
    draft: &Draft,
    id: &str,
) -> Result<Pokemon<'a>, String> {
    let arena = Arena::new(draft.cp, f64::from(draft.level_cap));
    let mut p = Pokemon::new(gm, id, 0, &arena).map_err(|e| e.to_string())?;
    p.initialize_at_cp(&arena).map_err(|e| e.to_string())?;
    Ok(p)
}

fn minimum_level(data: &PokemonData) -> f64 {
    data.level_floor
        .unwrap_or(1.0)
        .max(if data.has_tag("shadow") { 8.0 } else { 1.0 })
}

fn condition(draft: &Draft) -> Option<&Filter> {
    draft.advanced.as_ref()?.eligibility.as_ref()
}

fn passes_condition(gm: &GameMaster, draft: &Draft, id: &str) -> Result<bool, String> {
    let Some(rule) = condition(draft).filter(|_| !draft.is_exception(id)) else {
        return Ok(true);
    };
    Ok(rule.matches(gm, &build(gm, draft, id)?))
}

pub(super) fn species(gm: &GameMaster, draft: &Draft) -> Result<Option<Vec<String>>, String> {
    if condition(draft).is_none() && draft.level_cap == super::default_cap() {
        return Ok(None);
    }
    let mut ids = vec![];
    for data in &gm.pokemon {
        if !data.released || minimum_level(data) > f64::from(draft.level_cap) {
            continue;
        }
        let id = &data.species_id;
        if passes_condition(gm, draft, id)? {
            ids.push(id.clone());
        }
    }
    Ok(Some(ids))
}

/// The rules of the engine that keep a form out of the cup.
fn exclusions(gm: &GameMaster, draft: &Draft, id: &str) -> Result<Vec<Exclusion>, String> {
    let arena = Arena::new(draft.cp, f64::from(draft.level_cap));
    let cup = super::official::cup(draft);
    let options = ListOptions {
        include: &cup.include,
        exclude: &cup.exclude,
        ..ListOptions::default()
    };
    roster::exclusions(gm, &arena, Some(&cup), &options, id).map_err(|e| e.to_string())
}

#[derive(Debug, Serialize)]
pub struct Explanation {
    pub id: String,
    pub name: String,
    pub eligible: bool,
    pub reasons: Vec<String>,
}

pub fn explain(draft: &Draft, id: &str) -> Result<Explanation, String> {
    let gm = snapshot()?;
    let found = match super::quick_add::match_names(id).as_slice() {
        [found] if form(gm, id).is_err() => found.form()?,
        _ => id.to_owned(),
    };
    let id = found.as_str();
    let data = form(gm, id)?;
    let eligible = super::eligible(draft)?.contains(&data.species_id);
    let excluded = exclusions(gm, draft, id)?;
    let rule = |rule| excluded.contains(&rule);
    let mut reasons = vec![];
    if !data.released {
        reasons.push("This form is unavailable in the game data.".into());
    } else if minimum_level(data) > f64::from(draft.level_cap) {
        reasons.push(format!(
            "The minimum level {} exceeds the level cap {}.",
            minimum_level(data),
            draft.level_cap
        ));
    } else if rule(Exclusion::LeagueBan) {
        reasons.push(format!("This form is unavailable at {} CP.", draft.cp));
    } else if rule(Exclusion::Duplicate) {
        reasons.push("The engine excludes this duplicate form in custom cups.".into());
    } else if rule(Exclusion::ShadowLevel) {
        reasons.push("This Shadow form would need a level below 8 at 500 CP.".into());
    } else if excluded == [Exclusion::StatProduct] && passes_condition(gm, draft, id)? {
        reasons.push("This form is below the league stat product floor.".into());
    } else if draft.is_exception(id) && eligible {
        reasons.push("This form is an exception, so the cup filters do not apply to it.".into());
    } else {
        if let Some(ban) = draft.bans.iter().find(|ban| covers(ban, id)) {
            let ban = form(gm, ban).map_or(ban.as_str(), |p| &p.species_name);
            reasons.push(format!("The ban on {ban} covers this form."));
        }
        if !draft.shadows && data.has_tag("shadow") {
            reasons.push("The cup excludes Shadow forms.".into());
        }
        if !draft.megas && data.has_tag("mega") {
            reasons.push("The cup excludes Mega forms.".into());
        }
        let has_type = |name: &&String| data.types.iter().any(|t| t.as_str() == *name);
        for name in draft.excluded_types.iter().filter(has_type) {
            reasons.push(format!("The cup excludes the {name} type."));
        }
        if !draft.types.is_empty() && draft.types.iter().find(has_type).is_none() {
            reasons.push(format!(
                "This form has none of the allowed types ({}).",
                draft.types.join(", ")
            ));
        }
        if let Some(rule) = condition(draft) {
            let p = build(gm, draft, id)?;
            let one = std::slice::from_ref(rule);
            let all = if let Filter::And(all) = rule {
                all
            } else {
                one
            };
            for rule in all.iter().filter(|rule| !rule.matches(gm, &p)) {
                reasons.push(match rule {
                    Filter::Not(rule) => {
                        format!("The cup excludes this group: {}.", rule.describe())
                    }
                    _ => format!("The cup permits only this group: {}.", rule.describe()),
                });
            }
        }
        if eligible {
            let types = data
                .types
                .iter()
                .filter(|t| **t != Type::None)
                .map(|t| t.as_str())
                .collect::<Vec<_>>()
                .join("/");
            reasons.push(format!(
                "The cup permits this {types} form at {} CP and level cap {}.",
                draft.cp, draft.level_cap
            ));
        }
    }
    if eligible {
        let level = build(gm, draft, id)?.level;
        if level < minimum_level(data) {
            reasons.push(format!(
                "PvPRank ranks this form at level {level}. In the game its lowest level is {}, so check that a player can have it at {} CP.",
                minimum_level(data),
                draft.cp
            ));
        }
    }
    if reasons.is_empty() {
        reasons.push(format!(
            "The engine excludes this form at {} CP and level cap {}.",
            draft.cp, draft.level_cap
        ));
    }
    Ok(Explanation {
        id: id.to_owned(),
        name: data.species_name.clone(),
        eligible,
        reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{built_in, eligible, quick_add::SpeciesList, support::check};
    use pvpoke_rust::gamemaster::LEAGUES;
    use std::collections::HashSet;

    #[test]
    fn a_form_has_a_reason_of_the_engine_or_of_studio_or_is_in_the_list() {
        let gm = &built_in().gm;
        let condition: Filter = serde_json::from_str(
            r#"{"or":[{"stage":1},{"type":"water"},{"not":{"moveType":"ice"}}]}"#,
        )
        .unwrap();
        let cups = ["gymbreakers", "mountain", "little", "euic2027"];
        let cups = cups.map(|cup| crate::official_draft(gm, cup).unwrap());
        check(12, |random| {
            let mut draft = cups[random.below(cups.len())].clone();
            draft.cp = LEAGUES[random.below(LEAGUES.len())];
            draft.level_cap = [50, 40, 20, 7][random.below(4)];
            draft.shadows = random.below(3) > 0;
            draft.megas = random.below(2) > 0;
            let advanced = draft.advanced.get_or_insert_default();
            advanced.stat_product_floor = random.below(3) > 0;
            advanced.expand_exceptions = random.below(2) > 0;
            advanced.eligibility = (random.below(2) > 0).then(|| condition.clone());
            let mut open = draft.clone();
            open.advanced.as_mut().unwrap().stat_product_floor = false;
            let (list, open) = (eligible(&draft).unwrap(), eligible(&open).unwrap());
            let (list, open) = [list, open].map(HashSet::<String>::from_iter).into();
            for data in &gm.pokemon {
                let id = &data.species_id;
                let excluded = exclusions(gm, &draft, id).unwrap();
                let studio = minimum_level(data) <= f64::from(draft.level_cap)
                    && passes_condition(gm, &draft, id).unwrap();
                let (listed, floor) = (list.contains(id), excluded == [Exclusion::StatProduct]);
                assert_eq!(listed, excluded.is_empty() && studio, "{id} {draft:?}");
                assert_eq!(
                    open.contains(id) && !listed,
                    floor && studio,
                    "{id} {draft:?}"
                );
            }
            let id = &gm.pokemon[random.below(gm.pokemon.len())].species_id;
            let reasons = explain(&draft, id).unwrap().reasons;
            let floor = open.contains(id) && !list.contains(id);
            assert_eq!(
                reasons[0].contains("stat product floor"),
                floor,
                "{id} {draft:?}"
            );
        });
    }

    #[test]
    fn the_engine_leaves_a_duplicate_form_out_of_each_custom_cup() {
        // The built-in data has no such form now.
        let mut gm = built_in().gm.clone();
        let draft = crate::official_draft(&gm, "little").unwrap();
        let open = Draft {
            types: vec![],
            bans: vec![],
            ..draft
        };
        gm.pokemon[0].tags.push("duplicate1500".into());
        for cp in LEAGUES {
            let draft = Draft { cp, ..open.clone() };
            let excluded = |form: usize| exclusions(&gm, &draft, &gm.pokemon[form].species_id);
            assert!(excluded(0).unwrap().contains(&Exclusion::Duplicate), "{cp}");
            assert!(
                !excluded(1).unwrap().contains(&Exclusion::Duplicate),
                "{cp}"
            );
        }
    }

    #[test]
    fn a_ban_covers_the_form_without_its_shadow_part_and_its_xs_part() {
        let parts = ["_shadow", "_xs", "_", "shadow", "xs", "é", "muk", "_alolan"];
        let agree = |listed: &str, id: &str| {
            let base = id.replacen("_shadow", "", 1).replacen("_xs", "", 1);
            assert_eq!(base_id(id), base, "{id}");
            assert_eq!(covers(listed, id), listed == id || listed == base, "{id}");
            assert!(covers(id, id) && covers(&base, id), "{id}");
        };
        check(2000, |random| {
            let mut name = || -> String {
                (0..random.below(6))
                    .map(|_| parts[random.below(parts.len())])
                    .collect()
            };
            agree(&name(), &name());
        });
        let ids = || built_in().gm.pokemon.iter().map(|p| p.species_id.as_str());
        for listed in ids() {
            ids().for_each(|id| agree(listed, id));
        }
    }

    /// Prints the best time of some runs. Run it with `--release` and `--ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark"]
    fn benchmark() {
        let time = |name: &str, runs: usize, work: &dyn Fn()| {
            let time = |_| {
                let start = std::time::Instant::now();
                work();
                start.elapsed().as_secs_f64() * 1e3
            };
            let time = (0..runs).map(time).fold(f64::INFINITY, f64::min);
            println!("bench {name} {time:.6}");
        };
        let ids: Vec<_> = built_in()
            .gm
            .pokemon
            .iter()
            .map(|p| &p.species_id)
            .collect();
        let cup = crate::official_draft(&built_in().gm, "gymbreakers").unwrap();
        assert!(cup.advanced.as_ref().unwrap().stat_product_floor);
        time("eligibility_reasons", 20, &|| {
            for id in ids.iter().step_by(40) {
                assert!(!explain(&cup, id).unwrap().reasons.is_empty());
            }
        });
        let ids: Vec<_> = ids.into_iter().cloned().collect();
        time("base_id_lookup", 60, &|| {
            assert!(SpeciesList::Bans.missing(&cup, &ids).len() < ids.len());
        });
    }
}
