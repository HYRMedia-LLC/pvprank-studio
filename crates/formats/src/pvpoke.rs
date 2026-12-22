use super::{Draft, Filter as Rules, MoveOverride, conditions::by_kind, eligible, snapshot};
use pvpoke_rust::{
    damage::Type,
    gamemaster::{Cup, Filter, FilterType, GameMaster},
    ranker::{self, CUSTOM_CUP},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX_OVERRIDES: usize = 100;

/// The result of a conversion, with what the designer must know about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Converted<T> {
    pub value: T,
    pub notes: Vec<String>,
}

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
    #[serde(default, skip_serializing)]
    weight: Option<f64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Rule {
    filter_type: Kind,
    values: Vec<Value>,
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Flag::is_off")]
    include_shadows: Flag,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leagues: Vec<i32>,
}

/// The value of a type filter that matches a form with one type.
const NO_TYPE: &str = "none";

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Type,
    Id,
    Tag,
    Dex,
    Cost,
    Distance,
    Evolution,
    Move,
    MoveType,
}

/// PvPoke writes 1 or true.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(untagged)]
enum Flag {
    Bool(bool),
    Number(u8),
}

impl Default for Flag {
    fn default() -> Self {
        Self::Bool(false)
    }
}

impl Flag {
    fn is_off(&self) -> bool {
        matches!(self, Self::Bool(false) | Self::Number(0))
    }
}

/// PvPoke writes names as text, and numbers as numbers or as text.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Value {
    Number(i32),
    Text(String),
    /// PvPoke writes this for an empty box.
    Empty(()),
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Type => "Type",
            Self::Id => "Species",
            Self::Tag => "Tag",
            Self::Dex => "Dex",
            Self::Cost => "Cost",
            Self::Distance => "Distance",
            Self::Evolution => "Evolution",
            Self::Move => "Move",
            Self::MoveType => "Move Type",
        }
    }
}

impl Rule {
    fn new(filter_type: Kind, values: Vec<Value>) -> Self {
        Self {
            filter_type,
            values,
            name: Some(filter_type.label().into()),
            include_shadows: Flag::default(),
            leagues: vec![],
        }
    }

    /// Repairs the values that the PvPoke page accepts and the engine does not read: capital
    /// letters, spaces, numbers as text, empty boxes, repeated names and unknown names. `ignored`
    /// gets the unknown names.
    fn clean(mut self, gm: &GameMaster, ignored: &mut Vec<String>) -> Result<Self, String> {
        self.values.retain(|value| match value {
            Value::Text(text) => !text.trim().is_empty(),
            Value::Number(_) => true,
            Value::Empty(()) => false,
        });
        self.values = match self.filter_type {
            Kind::Dex | Kind::Cost | Kind::Distance | Kind::Evolution => {
                self.numbers()?.into_iter().map(Value::Number).collect()
            }
            kind => {
                let mut names: Vec<String> = vec![];
                for text in self.texts()? {
                    let name = match kind {
                        Kind::Move => text.trim().to_uppercase(),
                        _ => text.trim().to_lowercase(),
                    };
                    let known = match kind {
                        Kind::Id => super::form(gm, &name).is_ok(),
                        Kind::Move => gm.move_data(&name).is_some(),
                        Kind::Tag => gm.pokemon.iter().any(|p| p.has_tag(&name)),
                        _ => name == NO_TYPE || super::validate_type(&name).is_ok(),
                    };
                    if !known {
                        ignored.push(name);
                    } else if !names.contains(&name) {
                        names.push(name);
                    }
                }
                if !self.include_shadows.is_off() {
                    let forms = gm.pokemon.iter().map(|p| &p.species_id);
                    let covered = |id: &&String| {
                        !names.contains(*id) && names.contains(&super::eligibility::base_form(id))
                    };
                    let more: Vec<_> = forms.filter(covered).cloned().collect();
                    names.extend(more);
                    self.include_shadows = Flag::default();
                }
                names.into_iter().map(Value::Text).collect()
            }
        };
        Ok(self)
    }

    fn applies(&self, cp: i32) -> bool {
        self.leagues.is_empty() || self.leagues.contains(&cp)
    }

    fn only_types(&self) -> bool {
        let none = |value: &Value| matches!(value, Value::Text(text) if text == NO_TYPE);
        self.filter_type == Kind::Type && !self.values.iter().any(none)
    }

    fn texts(&self) -> Result<Vec<String>, String> {
        let text = |value: &Value| match value {
            Value::Text(text) => Ok(text.clone()),
            _ => Err(format!("Use names in a {} filter.", self.label())),
        };
        self.values.iter().map(text).collect()
    }

    fn numbers(&self) -> Result<Vec<i32>, String> {
        let number = |value: &Value| match value {
            Value::Number(n) => Ok(*n),
            Value::Text(text) => text.trim().parse().map_err(|_| {
                format!(
                    "Use numbers in a {} filter. '{text}' is not one.",
                    self.label()
                )
            }),
            Value::Empty(()) => Err(format!("Use numbers in a {} filter.", self.label())),
        };
        self.values.iter().map(number).collect()
    }

    fn label(&self) -> &'static str {
        self.filter_type.label()
    }

    /// The condition that the filter matches.
    fn condition(&self) -> Result<Rules, String> {
        let texts = |to: fn(String) -> Rules| Ok(self.texts()?.into_iter().map(to).collect());
        let numbers = |to: fn(i32) -> Rules| Ok(self.numbers()?.into_iter().map(to).collect());
        let any: Result<Vec<_>, String> = match self.filter_type {
            Kind::Type => texts(|name| {
                if name == NO_TYPE {
                    Rules::TypeCount(1)
                } else {
                    Rules::Type(name)
                }
            }),
            Kind::Id => texts(Rules::Form),
            Kind::Tag => texts(Rules::Tag),
            Kind::Move => texts(Rules::Move),
            Kind::MoveType => texts(Rules::MoveType),
            Kind::Cost => numbers(Rules::Cost),
            Kind::Distance => numbers(Rules::Distance),
            Kind::Evolution => numbers(Rules::Stage),
            Kind::Dex => {
                let numbers = self.numbers()?;
                let (ranges, _) = numbers.as_chunks::<2>();
                Ok(ranges
                    .iter()
                    .map(|&[a, b]| Rules::Dex([a.max(1), b]))
                    .collect())
            }
        };
        let mut any = any?;
        match any.len() {
            0 => Err(format!("The {} filter has no values.", self.label())),
            1 => Ok(any.remove(0)),
            _ => Ok(Rules::Or(any)),
        }
    }

    /// The PvPoke filter for `condition`, or `None` if PvPoke has none.
    fn from_condition(condition: &Rules) -> Option<Self> {
        let one = std::slice::from_ref(condition);
        let any = if let Rules::Or(any) = condition {
            any
        } else {
            one
        };
        let mut kind = None;
        let mut values = vec![];
        for filter in any {
            let (next, value) = match filter {
                Rules::Type(id) => (Kind::Type, id.clone().into()),
                Rules::TypeCount(1) => (Kind::Type, NO_TYPE.to_owned().into()),
                Rules::Form(id) => (Kind::Id, id.clone().into()),
                Rules::Tag(id) => (Kind::Tag, id.clone().into()),
                Rules::Move(id) => (Kind::Move, id.clone().into()),
                Rules::MoveType(id) => (Kind::MoveType, id.clone().into()),
                Rules::Cost(n) => (Kind::Cost, Value::Number(*n)),
                Rules::Distance(n) => (Kind::Distance, Value::Number(*n)),
                Rules::Stage(n) => (Kind::Evolution, Value::Number(*n)),
                Rules::Dex([first, last]) => {
                    values.push(Value::Number(*first));
                    (Kind::Dex, Value::Number(*last))
                }
                Rules::Generation(n) => {
                    let [first, last] = super::eligibility::dex_range(*n);
                    values.push(Value::Number(first));
                    (Kind::Dex, Value::Number(last))
                }
                _ => return None,
            };
            if kind.replace(next).is_some_and(|kind| kind != next) {
                return None;
            }
            values.push(value);
        }
        Some(Self::new(kind?, values))
    }
}

impl From<Rule> for Filter {
    fn from(rule: Rule) -> Self {
        let mut filter = Self {
            filter_type: match rule.filter_type {
                Kind::Type => FilterType::Type,
                Kind::Id => FilterType::Id,
                Kind::Tag => FilterType::Tag,
                Kind::Dex => FilterType::Dex,
                Kind::Cost => FilterType::Cost,
                Kind::Distance => FilterType::Distance,
                Kind::Evolution => FilterType::Evolution,
                Kind::Move => FilterType::Move,
                Kind::MoveType => FilterType::MoveType,
            },
            values: vec![],
            numbers: vec![],
            leagues: rule.leagues,
            include_shadows: !rule.include_shadows.is_off(),
        };
        for value in rule.values {
            match value {
                Value::Text(text) => filter.values.push(text),
                Value::Number(n) => filter.numbers.push(f64::from(n)),
                Value::Empty(()) => {}
            }
        }
        filter
    }
}

fn add(rules: &mut Vec<Rule>, kind: Kind, values: Vec<String>) {
    if !values.is_empty() {
        rules.push(Rule::new(
            kind,
            values.into_iter().map(Into::into).collect(),
        ));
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

/// The rules of a cup in the game data.
pub(super) fn official_draft(gm: &GameMaster, cup: &str) -> Result<Draft, String> {
    let format = gm
        .formats
        .iter()
        .find(|f| f.cup == cup)
        .ok_or_else(|| format!("Missing format {cup}."))?;
    let source = gm
        .cup_by_name(cup)
        .ok_or_else(|| format!("Missing cup {cup}."))?;
    let rules = |filters: &[Filter]| {
        let rule = |filter: &Filter| {
            let kind = match filter.filter_type {
                FilterType::Type => Kind::Type,
                FilterType::Id => Kind::Id,
                FilterType::Tag => Kind::Tag,
                FilterType::Evolution => Kind::Evolution,
                _ => return Err(format!("Studio cannot represent a filter of {cup}.")),
            };
            let numbers = filter.numbers.iter().map(|n| Value::Number(*n as i32));
            let values = filter.values.iter().cloned().map(Value::Text);
            Ok(Rule::new(kind, values.chain(numbers).collect()))
        };
        filters.iter().map(rule).collect::<Result<Vec<_>, _>>()
    };
    let mut draft = Draft {
        name: format.title.clone(),
        cp: format.cp,
        ..open()
    };
    apply(
        &mut draft,
        &rules(&source.include)?,
        &rules(&source.exclude)?,
    )?;
    if !source.include_low_stat_product {
        draft.advanced.get_or_insert_default().stat_product_floor = true;
    }
    draft.validate(gm)?;
    Ok(draft)
}

/// A cup without rules.
fn open() -> Draft {
    Draft {
        name: String::new(),
        types: vec![],
        bans: vec![],
        megas: true,
        ..Draft::default()
    }
}

/// Puts the PvPoke filters in `draft`. Types, forms, Shadow and Mega have their own rules in
/// Studio. The other filters become conditions.
fn apply(draft: &mut Draft, include: &[Rule], exclude: &[Rule]) -> Result<(), String> {
    let mut conditions = vec![];
    let include: Vec<_> = include.iter().filter(|r| r.applies(draft.cp)).collect();
    let exclude = exclude.iter().filter(|r| r.applies(draft.cp));
    // PvPoke reads a list of forms as the whole cup if no other inclusion can match. No exclusion
    // applies to these forms.
    let named = |rule: &&&Rule| rule.filter_type == Kind::Id;
    let nothing = include
        .iter()
        .any(|r| r.filter_type != Kind::Id && r.values.is_empty());
    if nothing || (include.len() == 1 && include[0].filter_type == Kind::Id) {
        let forms: Vec<_> = include
            .iter()
            .filter(named)
            .flat_map(|r| r.values.clone())
            .collect();
        if forms.is_empty() {
            return Err("The include filters match no Pokémon.".into());
        }
        let list = Rule::new(Kind::Id, forms).condition()?;
        draft.advanced.get_or_insert_default().eligibility = Some(list);
        return Ok(());
    }
    for rule in include {
        match rule.filter_type {
            Kind::Type if draft.types.is_empty() && rule.only_types() => {
                draft.types = rule.texts()?
            }
            Kind::Id => draft.exceptions.extend(rule.texts()?),
            _ => conditions.push(rule.condition()?),
        }
    }
    for rule in exclude.filter(|rule| !rule.values.is_empty()) {
        match rule.filter_type {
            Kind::Type if rule.only_types() => draft.excluded_types.extend(rule.texts()?),
            Kind::Id => draft.bans.extend(rule.texts()?),
            Kind::Tag => {
                let mut tags = vec![];
                for tag in rule.texts()? {
                    match tag.as_str() {
                        "shadow" => draft.shadows = false,
                        "mega" => draft.megas = false,
                        _ => tags.push(Rules::Tag(tag)),
                    }
                }
                match tags.len() {
                    0 => {}
                    1 => conditions.push(Rules::Not(tags.remove(0).into())),
                    _ => conditions.push(Rules::Not(Rules::Or(tags).into())),
                }
            }
            _ => conditions.push(Rules::Not(rule.condition()?.into())),
        }
    }
    for list in [
        &mut draft.exceptions,
        &mut draft.excluded_types,
        &mut draft.bans,
    ] {
        let mut seen = BTreeSet::new();
        list.retain(|name| seen.insert(name.clone()));
    }
    if !conditions.is_empty() {
        draft.advanced.get_or_insert_default().eligibility = Some(if conditions.len() == 1 {
            conditions.remove(0)
        } else {
            Rules::And(conditions)
        });
    }
    Ok(())
}

/// The forms that PvPoke permits with these filters.
fn permitted(
    gm: &GameMaster,
    draft: &Draft,
    include: &[Rule],
    exclude: &[Rule],
    floor: bool,
) -> Result<BTreeSet<String>, String> {
    let filters = |rules: &[Rule]| rules.iter().cloned().map(Into::into).collect();
    let cup = Cup {
        name: CUSTOM_CUP.into(),
        include: filters(include),
        exclude: filters(exclude),
        include_low_stat_product: !floor,
        level_cap: Some(f64::from(draft.level_cap)),
        ..Cup::default()
    };
    let mut config = ranker::custom_config(cup, draft.cp, Some(vec![]), vec![]);
    config.exclude_low = Some(false);
    let list = ranker::pokemon_list(gm, &config).map_err(|e| e.to_string())?;
    Ok(list.into_iter().collect())
}

fn floor(draft: &Draft) -> bool {
    draft
        .advanced
        .as_ref()
        .is_some_and(|a| a.stat_product_floor)
}

/// PvPoke counts filter matches in ways that a list of conditions cannot always repeat. Compare
/// the two fields, so that a conversion never changes a cup without a message.
fn check_field(
    gm: &GameMaster,
    draft: &Draft,
    include: &[Rule],
    exclude: &[Rule],
) -> Result<(), String> {
    let studio: BTreeSet<_> = eligible(draft)?.into_iter().collect();
    let pvpoke = permitted(gm, draft, include, exclude, floor(draft))?;
    let differences: Vec<_> = studio
        .symmetric_difference(&pvpoke)
        .take(3)
        .cloned()
        .collect();
    if differences.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Studio and PvPoke read this combination of filters differently. For example, check {}.",
        differences.join(", ")
    ))
}

pub fn import_pvpoke(json: &str) -> Result<Converted<Draft>, String> {
    let gm = snapshot()?;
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
        return Err(
            "Select Use League Default Movesets on the PvPoke page, and copy the settings again."
                .into(),
        );
    }
    if s.exclude_low_pokemon > 1 {
        return Err("Use 0 or 1 for excludeLowPokemon.".into());
    }
    let mut notes = vec![];
    if s.overrides
        .iter()
        .any(|m| m.weight.is_some_and(|w| w != 1.0))
    {
        notes.push("Studio does not use the ranking weights of the move overrides.".into());
    }
    let (complete, empty): (Vec<_>, Vec<_>) = s
        .overrides
        .into_iter()
        .partition(|m| !m.charged_moves.is_empty());
    if !empty.is_empty() {
        let ids: Vec<_> = empty.iter().map(|m| m.species_id.as_str()).collect();
        notes.push(format!(
            "Studio ignored the move overrides without a Charged Attack: {}.",
            ids.join(", ")
        ));
    }
    let mut ignored = vec![];
    let mut clean = |rules: Vec<Rule>| -> Result<Vec<Rule>, String> {
        rules
            .into_iter()
            .map(|rule| rule.clean(gm, &mut ignored))
            .collect()
    };
    let (include, exclude) = (clean(s.include)?, clean(s.exclude)?);
    if !ignored.is_empty() {
        notes.push(format!(
            "The game data does not have these values, so PvPoke and Studio ignore them: {}.",
            ignored.join(", ")
        ));
    }
    let mut draft = Draft {
        name: s.title,
        cp: s.league,
        level_cap: s.level_cap.unwrap_or_else(super::default_cap),
        moves: complete
            .into_iter()
            .map(|m| MoveOverride {
                id: m.species_id,
                fast: m.fast_move,
                charged: m.charged_moves,
            })
            .collect(),
        ..open()
    };
    // The Custom Rankings page always applies the floor.
    draft.advanced.get_or_insert_default().stat_product_floor = true;
    apply(&mut draft, &include, &exclude)?;
    draft.validate(gm)?;
    check_field(gm, &draft, &include, &exclude)?;
    Ok(Converted {
        value: draft,
        notes,
    })
}

pub fn export_pvpoke(draft: &Draft) -> Result<Converted<String>, String> {
    let gm = snapshot()?;
    draft.validate(gm)?;
    if draft.level_cap > 50 {
        return Err("PvPoke settings require a level cap of 50 or less.".into());
    }
    if let Some(rules) = &draft.advanced {
        let mut groups = vec![];
        if draft.expand_exceptions() && !draft.exceptions.is_empty() {
            groups.push("Shadow and XS exceptions");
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
    let (mut include, mut exclude) = filters(draft);
    if let Some(filter) = draft.advanced.as_ref().and_then(|a| a.eligibility.as_ref()) {
        let one = std::slice::from_ref(filter);
        let all = if let Rules::And(all) = filter {
            all
        } else {
            one
        };
        for condition in all {
            let rule = |condition: &Rules| {
                Rule::from_condition(condition).ok_or_else(|| {
                    format!(
                        "PvPoke has no filter for this rule: {}. Export a Studio project instead.",
                        condition.describe()
                    )
                })
            };
            match condition {
                Rules::Not(condition) => {
                    let groups = match condition.as_ref() {
                        Rules::Or(any) => by_kind(any),
                        one => vec![one.clone()],
                    };
                    for group in &groups {
                        exclude.push(rule(group)?);
                    }
                }
                _ => include.push(rule(condition)?),
            }
        }
    }
    check_field(gm, draft, &include, &exclude)?;
    let mut notes = vec![];
    if !floor(draft) {
        let kept = permitted(gm, draft, &include, &exclude, true)?;
        let field = eligible(draft)?;
        let lost = field.iter().filter(|id| !kept.contains(*id)).count();
        if lost > 0 {
            notes.push(format!(
                "PvPoke leaves out {lost} of the {} forms, because their stat product is below its floor.",
                field.len()
            ));
        }
    }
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
                weight: None,
            })
            .collect(),
        use_default_movesets: Some(1),
        exclude_low_pokemon: 1,
    };
    let value = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    Ok(Converted { value, notes })
}
