//! The rules of a cup in plain words, for people who do not read JSON.

use super::{Conditions, Draft, Filter, GameMaster, Limit, PointValue, TeamRules, snapshot};

/// The words of an ID, for example "Night Shade".
pub fn capital(name: &str) -> String {
    let word = |word: &str| {
        let mut chars = word.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    };
    name.to_lowercase()
        .split('_')
        .map(word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A number with commas, for example "1,500".
pub fn thousands(n: i32) -> String {
    let digits = n.to_string();
    let parts: Vec<_> = digits.as_bytes().rchunks(3).rev().collect();
    let text = |part: &&[u8]| String::from_utf8_lossy(part).into_owned();
    parts.iter().map(text).collect::<Vec<_>>().join(",")
}

fn name(gm: &GameMaster, id: &str) -> String {
    gm.pokemon_by_id(id)
        .map_or_else(|| capital(id), |p| p.species_name.clone())
}

/// The name of the form `id`, for example "Machamp (Shadow)". A name that two forms share also
/// gives the ID.
pub fn form_name(id: &str) -> String {
    let Ok(gm) = snapshot() else {
        return capital(id);
    };
    let name = name(gm, id);
    let shared = gm.pokemon.iter().filter(|p| p.species_name == name);
    if shared.count() > 1 {
        format!("{name} ({id})")
    } else {
        name
    }
}

fn list(ids: &[String], word: fn(&str) -> String) -> String {
    ids.iter().map(|id| word(id)).collect::<Vec<_>>().join(", ")
}

impl Draft {
    /// The rules that decide which Pokémon can enter, one line each.
    pub fn describe(&self) -> Vec<String> {
        let mut lines = vec![];
        if !self.types.is_empty() {
            let types = list(&self.types, capital);
            lines.push(format!(
                "Allowed types: {types}. One allowed type is sufficient."
            ));
        }
        if !self.excluded_types.is_empty() {
            let types = list(&self.excluded_types, capital);
            lines.push(format!(
                "Excluded types: {types}. A Pokémon with one of these types cannot enter."
            ));
        }
        let allowed = |on: bool| if on { "allowed" } else { "not allowed" };
        lines.push(format!("Shadow Pokémon are {}.", allowed(self.shadows)));
        lines.push(format!(
            "Mega and Primal Pokémon are {}.",
            allowed(self.megas)
        ));
        if let Some(advanced) = &self.advanced {
            if advanced.stat_product_floor {
                lines.push("Pokémon with a low stat product for the league cannot enter.".into());
            }
            lines.extend(self.conditions());
        }
        if !self.bans.is_empty() {
            let regular = self.bans.iter().any(|id| !id.ends_with("_shadow"));
            lines.push(format!(
                "Banned: {}.{}",
                list(&self.bans, form_name),
                if self.shadows && regular {
                    " A ban of a regular form also bans its Shadow form."
                } else {
                    ""
                }
            ));
        }
        if !self.exceptions.is_empty() {
            lines.push(format!(
                "Exceptions: {}. They can enter although a type, a ban or a condition excludes them.{}",
                list(&self.exceptions, form_name),
                if self.expand_exceptions() {
                    " Their Shadow forms can also enter."
                } else {
                    ""
                }
            ));
        }
        lines
    }
}

impl Draft {
    /// Each condition as a sentence, as the rules pane shows it.
    pub(super) fn conditions(&self) -> Vec<String> {
        let lines = Conditions::of(self).lines();
        lines.iter().map(|line| format!("{}.", line.text)).collect()
    }
}

/// The name of a tag of the game data.
pub fn tag_name(tag: &str) -> String {
    match tag {
        "ultrabeast" => "Ultra Beast".into(),
        "supermega" => "Super Mega".into(),
        "wildlegendary" => "Wild Legendary".into(),
        "shadoweligible" => "Has a Shadow form".into(),
        "mega" => "Mega or Primal".into(),
        "regional" => "Region-exclusive".into(),
        _ => capital(tag),
    }
}

impl Filter {
    /// What the filter matches, for example "Steel or Pokémon with Charm".
    pub fn describe(&self) -> String {
        snapshot().map_or_else(|_| "Custom filter".into(), |gm| self.words(gm, false))
    }

    fn words(&self, gm: &GameMaster, inside: bool) -> String {
        let name = |id: &String| name(gm, id);
        let form = |id: &String| form_name(id);
        let group = |children: &[Self], word: &str| {
            let text: Vec<_> = children.iter().map(|f| f.words(gm, true)).collect();
            let text = text.join(word);
            if inside && children.len() > 1 {
                format!("({text})")
            } else {
                text
            }
        };
        match self {
            Self::And(children) => group(children, " and "),
            Self::Or(children) => group(children, " or "),
            Self::Not(child) => format!("not {}", child.words(gm, true)),
            Self::Type(t) => capital(t),
            Self::TypeCount(1) => "One type".into(),
            Self::TypeCount(_) => "Two types".into(),
            Self::Form(id) => form(id),
            Self::BaseForm(id) => {
                let shadow = gm.pokemon_by_id(&format!("{id}_shadow")).is_some();
                format!(
                    "{}{}",
                    form(id),
                    if shadow { " and its Shadow" } else { "" }
                )
            }
            Self::Species(id) => format!("{}, all forms", name(id)),
            Self::Family(id) => format!("{}, evolution family", name(id)),
            Self::Tag(tag) => tag_name(tag),
            Self::Move(id) => format!("Pokémon with {}", capital(id)),
            Self::MoveType(t) => format!("Pokémon with a {} attack", capital(t)),
            Self::Dex([from, to]) if from == to => format!("Pokédex number {from}"),
            Self::Dex([from, to]) => format!("Pokédex numbers {from} to {to}"),
            Self::Generation(n) => format!("Generation {n}"),
            Self::Stage(0) => "Has no evolutions".into(),
            Self::Stage(1) => "First evolution stage".into(),
            Self::Stage(2) => "Middle evolution stage".into(),
            Self::Stage(_) => "Final evolution stage".into(),
            Self::Xl(true) => "Needs XL Candy".into(),
            Self::Xl(false) => "Needs no XL Candy".into(),
            Self::Cost(n) => format!("Second Charged Attack for {} Stardust", thousands(*n)),
            Self::Distance(n) => format!("Buddy distance of {n} km"),
        }
    }
}

/// The range of a limit, for example "at most 2".
pub fn range(min: Option<u8>, max: Option<u8>) -> String {
    match (min.filter(|m| *m > 0), max) {
        (None, Some(0)) => "none".into(),
        (None, Some(max)) => format!("at most {max}"),
        (Some(min), None) => format!("at least {min}"),
        (Some(min), Some(max)) if min == max => format!("exactly {min}"),
        (Some(min), Some(max)) => format!("{min} to {max}"),
        (None, None) => "any number".into(),
    }
}

/// A number of points with its unit.
pub fn points(value: PointValue) -> String {
    let n = value.value();
    format!("{n} point{}", if n == 1.0 { "" } else { "s" })
}

impl Limit {
    /// The limit in words, for example "Steel: at most 1."
    pub fn describe(&self) -> String {
        let pool = self.filter.describe();
        let count = range(self.min, self.max);
        match &self.name {
            Some(name) if *name != pool => format!("{name}: {count}. {pool}."),
            _ => format!("{pool}: {count}."),
        }
    }
}

impl TeamRules {
    /// One sentence for each rule.
    pub fn describe(&self) -> Vec<String> {
        let mut lines = vec![];
        if self.unique_dex {
            lines.push("Use each species one time.".into());
        }
        if self.no_shared_types {
            lines.push("No two Pokémon can share a type.".into());
        }
        lines.extend(self.limits.iter().map(Limit::describe));
        for (i, types) in self.factions.iter().enumerate() {
            let types: Vec<_> = types.iter().map(|t| capital(t)).collect();
            let name = self.faction_names.get(i).cloned();
            let name = name.unwrap_or_else(|| (i + 1).to_string());
            lines.push(format!("Faction {name}: {}.", types.join(", ")));
        }
        if self.factions.len() > 1 {
            lines.push("The whole team must fit one faction.".into());
        }
        if let Some(budget) = self.budget {
            lines.push(format!("The team can cost {}.", points(budget)));
        }
        for tier in &self.points {
            lines.push(format!(
                "{}: {}.",
                points(tier.cost),
                tier.filter.describe()
            ));
        }
        if self.budget.is_some() || !self.points.is_empty() {
            let floor = points(self.floor.unwrap_or_default());
            let other = if self.points.is_empty() { "" } else { "other " };
            lines.push(format!("Each {other}Pokémon costs {floor}."));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_filter_reads_as_words() {
        for (filter, words) in [
            (json!({"not": {"tag": "ultrabeast"}}), "not Ultra Beast"),
            (
                json!({"and": [{"or": [{"generation": 1}, {"dex": [152, 160]}]}, {"not": {"or": [{"type": "steel"}, {"move": "CHARM"}]}}]}),
                "(Generation 1 or Pokédex numbers 152 to 160) and not (Steel or Pokémon with Charm)",
            ),
            (
                json!({"or": [{"baseForm": "machamp"}]}),
                "Machamp and its Shadow",
            ),
            (
                json!({"cost": 50000}),
                "Second Charged Attack for 50,000 Stardust",
            ),
        ] {
            let filter: Filter = serde_json::from_value(filter).unwrap();
            assert_eq!(filter.describe(), words);
        }
    }

    #[test]
    fn the_entry_rules_read_as_sentences() {
        let mut draft: Draft = serde_json::from_value(json!({
            "name": "Cup", "cp": 1500, "shields": 1, "megas": false, "moves": [],
            "types": ["dark", "ghost"], "excludedTypes": ["fairy"], "shadows": true,
            "bans": ["ninetales_alolan", "machamp_shadow"], "exceptions": ["gardevoir_shadow"],
            "advanced": {"eligibility": {"not": {"tag": "legendary"}}, "statProductFloor": true}
        }))
        .unwrap();
        assert_eq!(
            draft.describe(),
            [
                "Allowed types: Dark, Ghost. One allowed type is sufficient.",
                "Excluded types: Fairy. A Pokémon with one of these types cannot enter.",
                "Shadow Pokémon are allowed.",
                "Mega and Primal Pokémon are not allowed.",
                "Pokémon with a low stat product for the league cannot enter.",
                "No Legendary.",
                "Banned: Ninetales (Alolan), Machamp (Shadow). A ban of a regular form also bans its Shadow form.",
                "Exceptions: Gardevoir (Shadow). They can enter although a type, a ban or a condition excludes them.",
            ]
        );
        draft.bans.remove(0);
        assert!(draft.describe()[6].ends_with("Machamp (Shadow)."));
    }

    #[test]
    fn team_rules_read_as_sentences() {
        let rules: TeamRules = serde_json::from_value(json!({
            "uniqueDex": true, "noSharedTypes": true,
            "limits": [
                {"name": "Dragons", "min": 1, "max": 2, "filter": {"or": [{"type": "dragon"}]}},
                {"max": 0, "filter": {"tag": "shadow"}}
            ],
            "factionNames": ["Light"], "factions": [["fairy", "psychic"]],
            "budget": 10, "floor": 1, "points": [{"cost": 2.5, "filter": {"type": "dark"}}]
        }))
        .unwrap();
        assert_eq!(
            rules.describe(),
            [
                "Use each species one time.",
                "No two Pokémon can share a type.",
                "Dragons: 1 to 2. Dragon.",
                "Shadow: none.",
                "Faction Light: Fairy, Psychic.",
                "The team can cost 10 points.",
                "2.5 points: Dark.",
                "Each other Pokémon costs 1 point.",
            ]
        );
    }
}
