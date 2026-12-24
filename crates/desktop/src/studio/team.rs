//! The team rules of the cup: the open rule, its search, and what the rules do to the field.

use rune::TextEdit;
use rune_kit::NumberFieldState;
use std::sync::Arc;
use studio_formats::conditions::{find, find_forms};
use studio_formats::quick_add::NameMatch;
use studio_formats::team::{Survey, Team, survey};
use studio_formats::{Draft, Filter, Limit, PointValue, TeamRules};

use super::quick_add::{Names, one_line};
use super::{Editor, Naming, RuleSection, Screen, Studio, is_list, set_text};

/// A rule with an editor of its own. The position after the last rule is a new rule, which enters
/// the draft with its first choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamItem {
    Limit(usize),
    Cost(usize),
    Faction(usize),
}

/// How a limit counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    AtMost,
    AtLeast,
    Exactly,
    Between,
}

impl Range {
    pub const ALL: [(&str, Self); 4] = [
        ("At most", Self::AtMost),
        ("At least", Self::AtLeast),
        ("Exactly", Self::Exactly),
        ("Between", Self::Between),
    ];

    pub fn of(limit: &Limit) -> Self {
        match (limit.min.filter(|n| *n > 0), limit.max) {
            (None, _) => Self::AtMost,
            (Some(_), None) => Self::AtLeast,
            (Some(min), Some(max)) if min == max => Self::Exactly,
            _ => Self::Between,
        }
    }

    /// Changes `limit` to this range and keeps its number.
    pub fn set(self, limit: &mut Limit, size: u8) {
        let n = match Self::of(limit) {
            Self::AtLeast => limit.min,
            _ => limit.max,
        };
        let n = n.unwrap_or(1);
        (limit.min, limit.max) = match self {
            Self::AtMost => (None, Some(n)),
            Self::AtLeast => (Some(n.max(1)), None),
            Self::Exactly => (Some(n.max(1)), Some(n.max(1))),
            Self::Between => {
                let low = n.clamp(1, size - 1);
                (Some(low), Some(low + 1))
            }
        };
    }
}

/// A budget or a cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Budget,
    Others,
    Cost,
}

#[derive(Default)]
pub struct TeamEditor {
    pub team: Team,
    pub open: Option<TeamItem>,
    pub search: TextEdit,
    names: Names,
    pub index: usize,
    pub name: TextEdit,
    pub budget: NumberFieldState,
    pub others: NumberFieldState,
    pub cost: NumberFieldState,
    /// For the rules of each team.
    pub surveys: Option<[Survey; 2]>,
    /// The draft of the last survey. The rules version stays the same after an edit of a team rule.
    surveyed: Option<Draft>,
}

impl TeamEditor {
    /// The next view of the team rules makes the surveys again.
    pub(super) fn forget_surveys(&mut self) {
        self.surveys = None;
        self.surveyed = None;
    }

    pub fn survey(&self) -> Option<&Survey> {
        let surveys = self.surveys.as_ref()?;
        Some(&surveys[usize::from(self.team == Team::Three)])
    }

    /// The names in the search as filters, and the names without a match.
    pub fn listed(&self) -> (Vec<Filter>, Vec<String>) {
        listed(self.names.of(&self.search.text))
    }
}

/// The names of a list as filters, and the names without a match.
fn listed(names: Arc<Vec<NameMatch>>) -> (Vec<Filter>, Vec<String>) {
    let (mut filters, mut unknown) = (vec![], vec![]);
    for name in names.iter() {
        match name.form() {
            Ok(id) => filters.push(by_id(id)),
            Err(_) => {
                let same = |f: &Filter| {
                    let tag = matches!(f, Filter::Tag(tag) if tag.eq_ignore_ascii_case(&name.text));
                    tag || f.describe().eq_ignore_ascii_case(&name.text)
                };
                let mut groups = find_forms(&name.text).into_iter().chain(find(&name.text));
                match groups.find(same) {
                    Some(group) => filters.push(group),
                    None => unknown.push(name.text.clone()),
                }
            }
        }
    }
    (filters, unknown)
}

/// A regular form with its Shadow, or the Shadow only.
pub fn by_id(id: String) -> Filter {
    if id.ends_with("_shadow") {
        Filter::Form(id)
    } else {
        Filter::BaseForm(id)
    }
}

impl Studio {
    pub fn team_rules(&self) -> TeamRules {
        self.team.team.rules(&self.editor.draft)
    }

    pub fn edit_team(&mut self, change: impl FnOnce(&mut TeamRules)) {
        let mut rules = self.team_rules();
        change(&mut rules);
        self.edit_rules(self.with_team(rules));
    }

    fn with_team(&self, rules: TeamRules) -> Editor {
        let mut editor = self.editor.clone();
        editor.draft = self.team.team.with(&editor.draft, rules);
        editor
    }

    pub fn pick_team(&mut self, team: Team) {
        self.team.team = team;
        self.open_team_item(None);
    }

    pub fn open_team_item(&mut self, item: Option<TeamItem>) {
        self.team.open = item;
        self.team.index = 0;
        set_text(&mut self.team.search, "");
        self.show_team_name();
    }

    /// Puts the name of the open rule in its field.
    pub(super) fn show_team_name(&mut self) {
        let rules = self.team_rules();
        let name = match self.team.open {
            Some(TeamItem::Limit(i)) => rules.limits.get(i).and_then(|l| l.name.clone()),
            Some(TeamItem::Faction(i)) => rules.faction_names.get(i).cloned(),
            _ => None,
        };
        set_text(&mut self.team.name, &name.unwrap_or_default());
    }

    /// The filter of the open limit or cost.
    pub fn team_filter(&self) -> Option<Filter> {
        let rules = self.team_rules();
        match self.team.open? {
            TeamItem::Limit(i) => Some(rules.limits.get(i)?.filter.clone()),
            TeamItem::Cost(i) => Some(rules.points.get(i)?.filter.clone()),
            TeamItem::Faction(_) => None,
        }
    }

    /// Adds `choices` to the open limit or cost.
    pub fn add_team_choices(&mut self, choices: &[Filter]) {
        let Some(open) = self.team.open.filter(|_| !choices.is_empty()) else {
            return;
        };
        let mut item = open;
        self.edit_team(|rules| match open {
            TeamItem::Limit(i) => match rules.limits.get_mut(i) {
                Some(limit) => {
                    for choice in choices {
                        let there = limit.filter.alternatives();
                        if there.is_some_and(|there| !there.contains(choice)) {
                            limit.filter = limit.filter.toggled(choice).expect("one choice more");
                        }
                    }
                }
                None => rules.limits.push(Limit {
                    name: None,
                    filter: Filter::one_of(choices.to_vec()).expect("one choice or more"),
                    min: None,
                    max: Some(1),
                }),
            },
            TeamItem::Cost(i) => {
                let next = rules
                    .points
                    .iter()
                    .map(|p| p.cost.value())
                    .fold(1.0, f64::max)
                    + 1.0;
                let cost = rules.points.get(i).map(|p| p.cost);
                let cost = cost.or_else(|| PointValue::try_from(next).ok());
                for choice in choices {
                    item = TeamItem::Cost(rules.price(cost.unwrap_or_default(), choice));
                }
            }
            TeamItem::Faction(_) => {}
        });
        self.team.open = Some(item);
        self.team.index = 0;
        // The names without a match stay, and the last comma keeps them a list.
        let unknown = match self.team_search_is_list() {
            true => self.team.listed().1,
            false => vec![],
        };
        let rest: String = unknown.iter().map(|name| format!("{name}, ")).collect();
        set_text(&mut self.team.search, &rest);
    }

    /// Removes a choice of the open limit or cost, and the rule with its last choice.
    pub fn remove_team_choice(&mut self, choice: &Filter) {
        let Some(open) = self.team.open else { return };
        let Some(filter) = self.team_filter().and_then(|f| f.toggled(choice)) else {
            self.remove_team_item(open);
            return;
        };
        self.edit_team(|rules| match open {
            TeamItem::Limit(i) => rules.limits[i].filter = filter,
            TeamItem::Cost(i) => rules.points[i].filter = filter,
            TeamItem::Faction(_) => {}
        });
    }

    pub fn remove_team_item(&mut self, item: TeamItem) {
        self.open_team_item(None);
        self.edit_team(|rules| match item {
            TeamItem::Limit(i) => drop(rules.limits.remove(i)),
            TeamItem::Cost(i) => drop(rules.points.remove(i)),
            TeamItem::Faction(i) => {
                rules.factions.remove(i);
                if i < rules.faction_names.len() {
                    rules.faction_names.remove(i);
                }
            }
        });
    }

    pub fn toggle_faction_type(&mut self, i: usize, name: &str) {
        let types = self.team_rules().factions;
        if types
            .get(i)
            .is_some_and(|types| types == &[name.to_owned()])
        {
            self.remove_team_item(TeamItem::Faction(i));
            return;
        }
        self.edit_team(|rules| {
            if i == rules.factions.len() {
                rules.factions.push(vec![]);
                if !rules.faction_names.is_empty() {
                    rules.faction_names.push((i + 1).to_string());
                }
            }
            let types = &mut rules.factions[i];
            match types.iter().position(|t| t == name) {
                Some(at) => drop(types.remove(at)),
                None => types.push(name.to_owned()),
            }
        });
    }

    /// The designer typed in the name field of the open rule.
    pub fn team_item_renamed(&mut self) {
        let name = self.team.name.text.trim().to_owned();
        let Some(open) = self.team.open else { return };
        let mut rules = self.team_rules();
        match open {
            TeamItem::Limit(i) if i < rules.limits.len() => {
                rules.limits[i].name = Some(name).filter(|name| !name.is_empty());
            }
            TeamItem::Faction(i) if i < rules.factions.len() => {
                for n in rules.faction_names.len()..rules.factions.len() {
                    rules.faction_names.push((n + 1).to_string());
                }
                rules.faction_names[i] = if name.is_empty() {
                    (i + 1).to_string()
                } else {
                    name
                };
            }
            _ => return,
        }
        self.type_name(Naming::Rule(open), self.with_team(rules));
    }

    pub fn set_amount(&mut self, amount: Amount, value: Option<f64>) {
        let value = value.and_then(|v| PointValue::try_from(v).ok());
        let open = self.team.open;
        let mut rules = self.team_rules();
        match (amount, open) {
            (Amount::Budget, _) => rules.budget = value,
            (Amount::Others, _) => rules.floor = value,
            (Amount::Cost, Some(TeamItem::Cost(i))) => {
                if let (Some(rule), Some(value)) = (rules.points.get_mut(i), value) {
                    rule.cost = value;
                }
            }
            _ => {}
        }
        if rules != self.team_rules() {
            self.edit_team(|r| *r = rules);
        }
    }

    pub fn start_points(&mut self) {
        self.edit_team(|rules| {
            rules.budget = PointValue::try_from(10.0).ok();
            rules.floor = rules.floor.or(PointValue::try_from(1.0).ok());
        });
    }

    pub fn remove_points(&mut self) {
        self.open_team_item(None);
        self.edit_team(|rules| {
            rules.budget = None;
            rules.floor = None;
            rules.points.clear();
        });
    }

    /// Pastes text with line breaks as a list. Returns whether it pasted the text.
    pub fn paste_team_choices(&mut self, text: &str) -> bool {
        let Some(names) = one_line(text) else {
            return false;
        };
        self.team.search.paste(&names);
        self.team.index = 0;
        true
    }

    pub fn team_search_is_list(&self) -> bool {
        is_list(&self.team.search.text)
    }

    /// Follows the draft after an edit, Undo or a new project.
    pub(super) fn follow_team(&mut self) {
        let rules = self.team_rules();
        let gone = match self.team.open {
            Some(TeamItem::Limit(i)) => i > rules.limits.len(),
            Some(TeamItem::Cost(i)) => i > rules.points.len(),
            Some(TeamItem::Faction(i)) => i > rules.factions.len(),
            None => false,
        };
        if gone || self.team.open.is_some() && self.rule_section != Some(RuleSection::Team) {
            self.open_team_item(None);
        }
        let cost = match self.team.open {
            Some(TeamItem::Cost(i)) => rules.points.get(i).map(|p| p.cost),
            _ => None,
        };
        let others = rules.floor.unwrap_or_default();
        let team = &mut self.team;
        for (field, value) in [
            (&mut team.budget, rules.budget),
            (&mut team.others, Some(others)),
            (&mut team.cost, cost),
        ] {
            let value = value.map(PointValue::value);
            if !field.is_focused() && field.value() != value {
                field.set_value(value);
            }
        }
        let shown = self.screen == Screen::Workspace && self.inspector.open && !self.details;
        let teams = [Team::Six, Team::Three];
        // The name changes no result, and a cup without a name is not valid.
        let draft = Draft {
            name: "Cup".into(),
            ..self.draft()
        };
        if !shown || self.team.surveyed.as_ref() == Some(&draft) {
            return;
        }
        self.team.surveyed = Some(draft.clone());
        let of = draft.clone();
        self.spawn(
            move || {
                let [six, three] = teams.map(|team| survey(&draft, team));
                Ok::<_, String>([six?, three?])
            },
            move |s, surveys, _| {
                if s.team.surveyed.as_ref() == Some(&of) {
                    s.team.surveys = surveys.ok();
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::studio;
    use super::*;

    fn words(s: &Studio) -> Vec<String> {
        s.team_rules().describe()
    }

    #[test]
    fn a_limit_enters_the_draft_with_its_first_choice() {
        let mut s = studio();
        s.open_team_item(Some(TeamItem::Limit(0)));
        assert_eq!(s.editor.draft.advanced, None);
        s.add_team_choices(&[Filter::Type("fire".into())]);
        assert_eq!(words(&s), ["Fire: at most 1."]);
        s.edit_team(|rules| Range::AtLeast.set(&mut rules.limits[0], 6));
        s.add_team_choices(&[Filter::Type("water".into()), Filter::Type("fire".into())]);
        assert_eq!(words(&s), ["Fire or Water: at least 1."]);
        s.remove_team_choice(&Filter::Type("fire".into()));
        s.remove_team_choice(&Filter::Type("water".into()));
        assert_eq!((s.editor.draft.advanced.clone(), s.team.open), (None, None));
        s.undo();
        assert_eq!(words(&s), ["Water: at least 1."]);
    }

    #[test]
    fn a_pasted_name_without_a_match_stays_in_the_search() {
        let mut s = studio();
        s.open_team_item(Some(TeamItem::Cost(0)));
        set_text(&mut s.team.search, "medicham; zzyzx, machamp");
        let (choices, unknown) = s.team.listed();
        assert_eq!(
            (choices.len(), &unknown[..]),
            (2, &["zzyzx".to_owned()][..])
        );
        s.add_team_choices(&choices);
        assert_eq!(s.team.search.text, "zzyzx, ");
        set_text(&mut s.team.search, "Shadow, mega");
        let tags = ["shadow", "mega"].map(|tag| Filter::Tag(tag.into()));
        assert_eq!(s.team.listed(), (tags.to_vec(), vec![]));
        set_text(&mut s.team.search, "zzyzx, ");
        assert_eq!(s.team.listed(), (vec![], unknown));
    }

    #[test]
    fn the_letters_of_a_rule_name_are_one_undo_step() {
        let mut s = studio();
        s.open_team_item(Some(TeamItem::Limit(0)));
        s.add_team_choices(&[Filter::Type("fire".into())]);
        for text in ["H", "Ho", "Hot"] {
            set_text(&mut s.team.name, text);
            s.team_item_renamed();
        }
        assert_eq!(words(&s), ["Hot: at most 1. Fire."]);
        s.undo();
        assert_eq!(words(&s), ["Fire: at most 1."]);
        assert_eq!(s.team.name.text, "");
        s.redo();
        assert_eq!(s.team.name.text, "Hot");
    }

    #[test]
    fn a_range_keeps_its_number_and_stays_in_order() {
        for (_, first) in Range::ALL {
            for (_, second) in Range::ALL {
                for size in [3, 6] {
                    let mut limit = Limit {
                        name: None,
                        filter: Filter::TypeCount(1),
                        min: None,
                        max: Some(size),
                    };
                    first.set(&mut limit, size);
                    second.set(&mut limit, size);
                    assert_eq!(Range::of(&limit), second);
                    let (min, max) = (limit.min.unwrap_or(0), limit.max.unwrap_or(size));
                    assert!(min <= max && max <= size, "{min} {max}");
                }
            }
        }
    }

    #[test]
    fn a_point_cup_starts_with_a_list_of_names() {
        let mut s = studio();
        s.start_points();
        s.open_team_item(Some(TeamItem::Cost(0)));
        assert!(s.paste_team_choices("1. Medicham\n2. Azumarill\nFire\nZzyzx"));
        let (choices, unknown) = s.team.listed();
        assert_eq!(unknown, ["Zzyzx"]);
        s.add_team_choices(&choices);
        s.set_amount(Amount::Cost, Some(4.0));
        let text = words(&s).join(" ");
        assert!(text.contains("The team can cost 10 points."), "{text}");
        assert!(text.contains("Medicham or Azumarill"), "{text}");
        assert!(
            text.ends_with("Each other Pokémon costs 1 point."),
            "{text}"
        );
        s.remove_points();
        assert_eq!(s.editor.draft.advanced, None);
    }

    #[test]
    fn a_faction_leaves_with_its_last_type() {
        let mut s = studio();
        s.open_team_item(Some(TeamItem::Faction(0)));
        s.toggle_faction_type(0, "fire");
        s.toggle_faction_type(1, "water");
        set_text(&mut s.team.name, "Light");
        s.team_item_renamed();
        assert_eq!(
            words(&s)[..2],
            ["Faction Light: Fire.", "Faction 2: Water."]
        );
        s.toggle_faction_type(0, "fire");
        assert_eq!(words(&s), ["Faction 2: Water."]);
        s.toggle_faction_type(0, "water");
        assert_eq!(s.editor.draft.advanced, None);
    }
}
