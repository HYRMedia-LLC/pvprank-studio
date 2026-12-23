//! Quick add: groups of forms, and lists of names, that change the bans or the exceptions.

use super::{Draft, GameMaster, PokemonData, eligibility::base_form, form, snapshot};
use std::{
    collections::{BTreeSet, HashSet},
    str::FromStr,
    sync::LazyLock,
};

/// The list that a quick add changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeciesList {
    /// A ban also covers the Shadow and XS forms.
    Bans,
    /// An exception admits the exact form.
    Exceptions,
}

impl SpeciesList {
    pub fn of(self, draft: &Draft) -> &Vec<String> {
        match self {
            Self::Bans => &draft.bans,
            Self::Exceptions => &draft.exceptions,
        }
    }

    fn of_mut(self, draft: &mut Draft) -> &mut Vec<String> {
        match self {
            Self::Bans => &mut draft.bans,
            Self::Exceptions => &mut draft.exceptions,
        }
    }

    /// The entries that put `forms` on this list. A ban leaves out a Shadow form when its base
    /// form is there. An exception keeps to the Shadow and Mega switches of the draft.
    fn entries(self, draft: &Draft, forms: &[&PokemonData]) -> Vec<String> {
        let ids: HashSet<&str> = forms.iter().map(|p| p.species_id.as_str()).collect();
        forms
            .iter()
            .filter(|p| match self {
                Self::Bans => {
                    let base = base_form(&p.species_id);
                    base == p.species_id || !ids.contains(base.as_str())
                }
                Self::Exceptions => {
                    (draft.shadows || !p.has_tag("shadow")) && (draft.megas || !p.has_tag("mega"))
                }
            })
            .map(|p| p.species_id.clone())
            .collect()
    }

    fn covers(self, draft: &Draft, listed: &HashSet<&str>, id: &str) -> bool {
        listed.contains(id)
            || match self {
                Self::Bans => listed.contains(base_form(id).as_str()),
                Self::Exceptions => draft.is_exception(id),
            }
    }

    /// The `ids` that this list does not cover yet. Another of the `ids` can cover one.
    pub fn missing(self, draft: &Draft, ids: &[String]) -> Vec<String> {
        let listed: HashSet<&str> = self.of(draft).iter().map(String::as_str).collect();
        let new: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let mut seen = HashSet::new();
        ids.iter()
            .filter(|id| {
                let base = base_form(id);
                let doubled = self == Self::Bans && base != **id && new.contains(base.as_str());
                !doubled && !self.covers(draft, &listed, id) && seen.insert(id.as_str())
            })
            .cloned()
            .collect()
    }

    /// `draft` with `ids` on this list.
    pub fn add(self, draft: &Draft, ids: &[String]) -> Draft {
        let missing = self.missing(draft, ids);
        let mut next = draft.clone();
        self.of_mut(&mut next).extend(missing);
        next
    }
}

/// A quick filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Legendary,
    LegendaryMega,
    LegendaryShadow,
    Mythical,
    UltraBeast,
    Starter,
    Alolan,
    Galarian,
    Hisuian,
    Paldean,
    Generation(u8),
}

/// Each group with its CLI name and its label.
const GROUPS: [(Group, &str, &str); 19] = [
    (Group::Legendary, "legendary", "Legendaries"),
    (Group::LegendaryMega, "legendary-mega", "Legendary Megas"),
    (
        Group::LegendaryShadow,
        "legendary-shadow",
        "Legendary Shadows",
    ),
    (Group::Mythical, "mythical", "Mythicals"),
    (Group::UltraBeast, "ultra-beast", "Ultra Beasts"),
    (Group::Starter, "starter", "Starters"),
    (Group::Alolan, "alolan", "Alolan"),
    (Group::Galarian, "galarian", "Galarian"),
    (Group::Hisuian, "hisuian", "Hisuian"),
    (Group::Paldean, "paldean", "Paldean"),
    (Group::Generation(1), "gen1", "Gen 1"),
    (Group::Generation(2), "gen2", "Gen 2"),
    (Group::Generation(3), "gen3", "Gen 3"),
    (Group::Generation(4), "gen4", "Gen 4"),
    (Group::Generation(5), "gen5", "Gen 5"),
    (Group::Generation(6), "gen6", "Gen 6"),
    (Group::Generation(7), "gen7", "Gen 7"),
    (Group::Generation(8), "gen8", "Gen 8"),
    (Group::Generation(9), "gen9", "Gen 9"),
];

impl FromStr for Group {
    type Err = String;
    fn from_str(name: &str) -> Result<Self, String> {
        GROUPS
            .iter()
            .find(|(_, id, _)| *id == name)
            .map(|(group, ..)| *group)
            .ok_or_else(|| {
                let names: Vec<_> = GROUPS.iter().map(|(_, id, _)| *id).collect();
                format!("Unknown group '{name}'. Use one of: {}.", names.join(", "))
            })
    }
}

impl Group {
    fn holds(self, p: &PokemonData) -> bool {
        let legendary = || p.has_tag("legendary");
        match self {
            Self::Legendary => legendary(),
            Self::LegendaryMega => legendary() && p.has_tag("mega"),
            Self::LegendaryShadow => legendary() && p.has_tag("shadow"),
            Self::Mythical => p.has_tag("mythical"),
            Self::UltraBeast => p.has_tag("ultrabeast"),
            Self::Starter => p.has_tag("starter"),
            Self::Alolan => region(p) == Some("alolan"),
            Self::Galarian => region(p) == Some("galarian"),
            Self::Hisuian => region(p) == Some("hisuian"),
            Self::Paldean => region(p) == Some("paldean"),
            Self::Generation(n) => super::eligibility::generation(p.dex) == n,
        }
    }

    fn forms(self, gm: &GameMaster) -> Vec<&PokemonData> {
        available(gm).filter(|p| self.holds(p)).collect()
    }
}

/// The region of a regional form. The ID of Hisuian Decidueye names it, but its tags do not.
fn region(p: &PokemonData) -> Option<&'static str> {
    ["alolan", "galarian", "hisuian", "paldean"]
        .into_iter()
        .find(|r| p.has_tag(r) || p.species_id.split('_').any(|word| word == *r))
}

/// Forms that can enter a custom cup.
fn available(gm: &GameMaster) -> impl Iterator<Item = &PokemonData> {
    let absent = |p: &&PokemonData| p.has_tag("duplicate1500");
    gm.pokemon.iter().filter(move |p| p.released && !absent(p))
}

/// Whether another form has the same name. The name then means the other form.
fn duplicate(p: &PokemonData) -> bool {
    p.has_tag("duplicateeuic") || p.has_tag("duplicate1500")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupState {
    Off,
    /// The list covers some of the group.
    Partial,
    /// The list covers the group and names one or more of its forms.
    On,
    /// Entries outside the group cover it, so there is nothing to add or remove.
    Covered,
    /// The Shadow and Mega switches leave no form to add.
    Empty,
}

#[derive(Clone, Debug)]
pub struct GroupStatus {
    pub group: Group,
    /// The name that the CLI takes.
    pub name: &'static str,
    pub label: &'static str,
    /// How many entries the group puts on the list.
    pub count: usize,
    pub state: GroupState,
}

/// Every group, in display order, with its state on `list`.
pub fn groups(draft: &Draft, list: SpeciesList) -> Result<Vec<GroupStatus>, String> {
    let gm = snapshot()?;
    let listed: HashSet<&str> = list.of(draft).iter().map(String::as_str).collect();
    Ok(GROUPS
        .iter()
        .map(|&(group, name, label)| {
            let entries = list.entries(draft, &group.forms(gm));
            let covered = entries
                .iter()
                .filter(|id| list.covers(draft, &listed, id))
                .count();
            let state = if entries.is_empty() {
                GroupState::Empty
            } else if covered == entries.len() {
                if entries.iter().any(|id| listed.contains(id.as_str())) {
                    GroupState::On
                } else {
                    GroupState::Covered
                }
            } else if covered > 0 {
                GroupState::Partial
            } else {
                GroupState::Off
            };
            GroupStatus {
                group,
                name,
                label,
                count: entries.len(),
                state,
            }
        })
        .collect())
}

/// `draft` with `group` on `list`.
pub fn add_group(draft: &Draft, list: SpeciesList, group: Group) -> Result<Draft, String> {
    Ok(list.add(draft, &list.entries(draft, &group.forms(snapshot()?))))
}

/// The groups that a designer added to one list, and the entries that came from them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    groups: Vec<Group>,
    added: HashSet<String>,
}

impl Applied {
    /// `draft` with `group` on `list`.
    pub fn add(&mut self, draft: &Draft, list: SpeciesList, group: Group) -> Result<Draft, String> {
        let next = add_group(draft, list, group)?;
        let new = &list.of(&next)[list.of(draft).len()..];
        self.added.extend(new.iter().cloned());
        if !self.groups.contains(&group) {
            self.groups.push(group);
        }
        Ok(next)
    }

    /// `draft` without `group` on `list`. An entry stays when the designer added it by hand, or
    /// when another added group has it. A larger group does not keep a group that is a part of
    /// it. The press must have a result, so the group loses those entries too when it has no
    /// others. A saved cup has no record of its groups.
    pub fn remove(
        &mut self,
        draft: &Draft,
        list: SpeciesList,
        group: Group,
    ) -> Result<Draft, String> {
        let gm = snapshot()?;
        let ids = |g: Group| -> HashSet<&str> {
            let forms = g.forms(gm);
            forms.into_iter().map(|p| p.species_id.as_str()).collect()
        };
        let own = ids(group);
        let mut keep: HashSet<&str> = HashSet::new();
        let mut needed: Vec<String> = vec![];
        for other in self.groups.iter().filter(|g| **g != group) {
            let forms = ids(*other);
            if !own.is_subset(&forms) {
                keep.extend(forms);
                needed.extend(list.entries(draft, &other.forms(gm)));
            }
        }
        let listed: HashSet<&str> = list.of(draft).iter().map(String::as_str).collect();
        let entries: HashSet<&str> = listed.intersection(&own).copied().collect();
        let mut added = entries.clone();
        added.retain(|id| self.added.contains(*id));
        let free: HashSet<&str> = added.difference(&keep).copied().collect();
        let remove = [free, added, entries]
            .into_iter()
            .find(|ids| !ids.is_empty())
            .unwrap_or_default();
        let mut next = draft.clone();
        list.of_mut(&mut next)
            .retain(|id| !remove.contains(id.as_str()));
        self.groups.retain(|g| *g != group);
        self.added.retain(|id| !remove.contains(id.as_str()));
        // A ban that goes can cover a Shadow form of another group.
        needed.retain(|id| list.covers(draft, &listed, id) && !remove.contains(id.as_str()));
        let needed = list.missing(&next, &needed);
        self.added.extend(needed.iter().cloned());
        Ok(list.add(&next, &needed))
    }

    /// The designer removed the entry `id`.
    pub fn forget(&mut self, id: &str) {
        self.added.remove(id);
    }
}

/// The entries for every form with the Pokédex number of `id`.
pub fn species_forms(draft: &Draft, list: SpeciesList, id: &str) -> Result<Vec<String>, String> {
    let gm = snapshot()?;
    let dex = form(gm, id)?.dex;
    let forms: Vec<_> = available(gm).filter(|p| p.dex == dex).collect();
    Ok(list.entries(draft, &forms))
}

/// The entries for every form of the species of `id` and of its evolutions.
pub fn family_forms(draft: &Draft, list: SpeciesList, id: &str) -> Result<Vec<String>, String> {
    let gm = snapshot()?;
    let data = form(gm, id)?;
    let family = |p: &PokemonData| p.family.as_ref().map(|f| f.id.clone());
    let own = family(data);
    let forms: Vec<_> = available(gm)
        .filter(|p| p.dex == data.dex || own.is_some() && family(p) == own)
        .collect();
    Ok(list.entries(draft, &forms))
}

/// What a name in a list can mean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameResult {
    /// One form.
    Form(String),
    /// Two or more forms of the one species that the text names.
    Forms(Vec<String>),
    /// No form has this name. These are the nearest ones, best first.
    Similar(Vec<String>),
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameMatch {
    /// The text as the designer wrote it.
    pub text: String,
    pub result: NameResult,
}

impl NameMatch {
    /// The one form that the text means, or an error that names the choices.
    pub fn form(&self) -> Result<String, String> {
        let text = &self.text;
        let choices = |ids: &[String]| {
            let name = |id: &String| {
                snapshot()
                    .and_then(|gm| form(gm, id))
                    .map_or_else(|_| id.clone(), |p| p.species_name.clone())
            };
            ids.iter().map(name).collect::<Vec<_>>().join(", ")
        };
        match &self.result {
            NameResult::Form(id) => Ok(id.clone()),
            NameResult::Forms(ids) => Err(format!(
                "'{text}' has more than one form. Use one of these names: {}.",
                choices(ids)
            )),
            NameResult::Similar(ids) => Err(format!(
                "'{text}' has no exact match. The nearest names are {}.",
                choices(ids)
            )),
            NameResult::Unknown => Err(format!("'{text}' has no match.")),
        }
    }
}

const MAX_SIMILAR: usize = 5;

/// Words that describe a form of a species. They can come before or after its name.
const QUALIFIERS: [&str; 7] = [
    "shadow", "mega", "primal", "alolan", "galarian", "hisuian", "paldean",
];

/// The words of a name or an ID, without punctuation, case or the word "forme".
fn words(text: &str) -> Vec<String> {
    let mut clean = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            'é' => clean.push('e'),
            '♀' => clean.push_str(" female "),
            '♂' => clean.push_str(" male "),
            '\'' | '’' | '.' => {}
            c if c.is_alphanumeric() => clean.push(c),
            _ => clean.push(' '),
        }
    }
    clean
        .split_whitespace()
        .filter(|w| !matches!(*w, "form" | "forme" | "forms"))
        .map(|w| {
            match w {
                "alola" => "alolan",
                "galar" => "galarian",
                "hisui" => "hisuian",
                "paldea" => "paldean",
                "armoured" => "armored",
                "f" => "female",
                "m" => "male",
                w => w,
            }
            .to_owned()
        })
        .collect()
}

struct Name {
    id: String,
    dex: i32,
    released: bool,
    name_words: Vec<String>,
    id_words: Vec<String>,
    /// The words before the form in parentheses.
    species: Vec<String>,
    region: Option<&'static str>,
    /// The name and the species as `letters` gives them.
    name_letters: Vec<char>,
    species_letters: Vec<char>,
}

impl Name {
    fn new(p: &PokemonData) -> Self {
        let name_words = words(&p.species_name);
        let species = words(p.species_name.split(" (").next().unwrap_or_default());
        Self {
            id: p.species_id.clone(),
            dex: p.dex,
            released: p.released,
            id_words: words(&p.species_id),
            region: region(p),
            name_letters: letters(&name_words),
            species_letters: letters(&species),
            name_words,
            species,
        }
    }

    fn knows(&self, word: &String) -> bool {
        self.name_words.contains(word)
            || self.id_words.contains(word)
            || self.region == Some(word.as_str())
    }
}

/// The letters of a name without its qualifiers.
fn letters(words: &[String]) -> Vec<char> {
    let plain = words.iter().filter(|w| !QUALIFIERS.contains(&w.as_str()));
    plain.flat_map(|w| w.chars()).collect()
}

static NAMES: LazyLock<Vec<Name>> = LazyLock::new(|| {
    let forms = snapshot().map(|gm| gm.pokemon.as_slice());
    forms
        .unwrap_or_default()
        .iter()
        .filter(|p| !duplicate(p))
        .map(Name::new)
        .collect()
});

/// Edits that change `a` into `b`: a letter added, removed or replaced, or two exchanged.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j - 1] + same)
                .min(d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

/// Leaves out a Shadow form when its base form is there and the text does not ask for it.
fn without_shadows<'a>(query: &[String], found: Vec<&'a Name>) -> Vec<&'a Name> {
    if query.iter().any(|w| w == "shadow") {
        return found;
    }
    let ids: BTreeSet<&str> = found.iter().map(|n| n.id.as_str()).collect();
    let base = |n: &&Name| {
        let base = base_form(&n.id);
        base == n.id || !ids.contains(base.as_str())
    };
    found.iter().copied().filter(base).collect()
}

fn ids(names: &[&Name]) -> Vec<String> {
    names.iter().map(|n| n.id.clone()).collect()
}

fn match_name(text: &str) -> NameResult {
    let exact = text.trim().to_lowercase();
    if let Ok(gm) = snapshot()
        && let Ok(p) = form(gm, &exact)
    {
        return NameResult::Form(p.species_id.clone());
    }
    let query = words(text);
    if query.is_empty() {
        return NameResult::Unknown;
    }
    let sorted = |list: &[String]| {
        let mut list = list.to_vec();
        list.sort();
        list
    };
    let (bag, joined) = (sorted(&query), query.concat());
    if let Some(n) = NAMES.iter().find(|n| {
        [&n.name_words, &n.id_words]
            .iter()
            .any(|w| sorted(w) == bag || w.concat() == joined)
    }) {
        return NameResult::Form(n.id.clone());
    }
    let part: Vec<&Name> = NAMES
        .iter()
        .filter(|n| n.released && query.iter().all(|w| n.knows(w)))
        .collect();
    let named: Vec<&Name> = part
        .iter()
        .copied()
        .filter(|n| n.species.iter().all(|w| query.contains(w)))
        .collect();
    let named = without_shadows(&query, named);
    let part = without_shadows(&query, part);
    match named.as_slice() {
        [] => {}
        [one] if part.iter().all(|n| n.dex == one.dex) => {
            return NameResult::Form(one.id.clone());
        }
        // Another species has this word too, as "Mime" in Mime Jr. and Mr. Mime.
        [_] => {}
        [first, rest @ ..] if rest.iter().all(|n| n.dex == first.dex) => {
            return NameResult::Forms(ids(&named));
        }
        _ => return NameResult::Similar(ids(&named[..named.len().min(MAX_SIMILAR)])),
    }
    if !part.is_empty() {
        return NameResult::Similar(ids(&part[..part.len().min(MAX_SIMILAR)]));
    }
    similar(&query)
}

/// The names that a typing error could have changed into `query`.
fn similar(query: &[String]) -> NameResult {
    let plain = letters(query);
    let extra = |w: &&String| QUALIFIERS.contains(&w.as_str());
    let limit = match plain.len() {
        0..=4 => 1,
        5..=7 => 2,
        _ => 3,
    };
    let edits = |name: &[char]| {
        let near = plain.len().abs_diff(name.len()) <= limit;
        near.then(|| distance(&plain, name)).filter(|d| *d <= limit)
    };
    let mut near: Vec<(usize, &Name)> = NAMES
        .iter()
        .filter(|n| n.released && query.iter().filter(extra).all(|w| n.knows(w)))
        .filter_map(|n| {
            let both = [edits(&n.name_letters), edits(&n.species_letters)];
            Some((both.into_iter().flatten().min()?, n))
        })
        .collect();
    near.sort_by_key(|(d, n)| (*d, n.id.len()));
    // A name that needs two more edits than the nearest one is not a useful guess.
    let best = near.first().map_or(0, |(d, _)| *d);
    near.retain(|(d, _)| *d <= best + 1);
    let near = without_shadows(query, near.into_iter().map(|(_, n)| n).collect());
    if near.is_empty() {
        NameResult::Unknown
    } else {
        NameResult::Similar(ids(&near[..near.len().min(MAX_SIMILAR)]))
    }
}

/// Removes the bullet or the number from the start of a list line.
fn without_marker(line: &str) -> &str {
    let line = line.trim().trim_start_matches(['-', '*', '•']).trim_start();
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    match rest.strip_prefix(['.', ')']) {
        Some(name) if rest.len() < line.len() && name.starts_with(' ') => name.trim(),
        _ => line,
    }
}

/// Finds the form for each name or ID in `text`. Commas, semicolons, tabs and line breaks
/// separate them. A name that occurs again is left out.
pub fn match_names(text: &str) -> Vec<NameMatch> {
    let mut seen = HashSet::new();
    text.split([',', ';', '\t', '\n', '\r'])
        .map(without_marker)
        .filter(|name| !name.is_empty() && seen.insert(name.to_lowercase()))
        .map(|name| NameMatch {
            text: name.to_owned(),
            result: match_name(name),
        })
        .collect()
}
