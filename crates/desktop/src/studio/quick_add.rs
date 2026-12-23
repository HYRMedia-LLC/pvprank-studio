//! The bans and exceptions: one form, a pasted list, a quick filter or the top of a ranking.

use std::cell::RefCell;
use studio_formats::league;
use studio_formats::quick_add::{
    Applied, Group, NameMatch, NameResult, match_names, species_forms,
};

use super::*;

/// How many of the first ranks the designer can add at once.
pub const TOP_RANKS: [usize; 4] = [10, 25, 50, 100];

/// A name in the species search.
pub struct ListedName {
    pub text: String,
    pub result: NameResult,
    /// The forms to add. Empty until the designer settles an unclear name.
    pub chosen: Vec<String>,
    /// The designer included the other forms. The tab and the switches decide which ones.
    pub all_forms: bool,
}

/// The names of a list. A name without a match takes about 1 ms, so a view does not match the same
/// text again.
#[derive(Default)]
pub struct Names(RefCell<(String, Arc<Vec<NameMatch>>)>);

impl Names {
    pub fn of(&self, text: &str) -> Arc<Vec<NameMatch>> {
        let mut last = self.0.borrow_mut();
        if last.0 != text {
            *last = (text.to_owned(), Arc::new(match_names(text)));
        }
        last.1.clone()
    }
}

/// Whether the text of the species search is a list of names.
pub fn is_list(text: &str) -> bool {
    text.contains([',', ';'])
}

/// The lines of `text` as a list on one line. None if `text` has one line.
pub(super) fn one_line(text: &str) -> Option<String> {
    let breaks = ['\n', '\r', '\t'];
    let names = text
        .split(breaks)
        .map(|name| name.trim().trim_end_matches([',', ';']))
        .filter(|name| !name.is_empty());
    let names: Vec<&str> = names.collect();
    text.trim().contains(breaks).then(|| names.join(", "))
}

impl Studio {
    pub fn species_kind_picked(&mut self, kind: SpeciesList) {
        self.species_kind = kind;
        self.all_species = false;
        // A list on the wrong tab stays, so the designer can add it here.
        if !is_list(&self.species_search.text) {
            set_text(&mut self.species_search, "");
        }
        self.species_searched();
    }

    /// The designer changed the species search.
    pub fn species_searched(&mut self) {
        self.species_index = 0;
        let mut before = std::mem::take(&mut self.listed);
        self.listed = match_names(&self.species_search.text)
            .into_iter()
            .map(|name| {
                // A choice stays while the designer edits the other names.
                let same = before
                    .iter_mut()
                    .find(|b| b.text == name.text && b.result == name.result);
                let (chosen, all_forms) = match (same, &name.result) {
                    (Some(same), _) => (std::mem::take(&mut same.chosen), same.all_forms),
                    (None, NameResult::Form(id)) => (vec![id.clone()], false),
                    _ => (vec![], false),
                };
                ListedName {
                    text: name.text,
                    result: name.result,
                    chosen,
                    all_forms,
                }
            })
            .collect();
    }

    /// Pastes text with line breaks into the species search as a list. The field has one line,
    /// so Rune would join the names. Returns whether it pasted the text.
    pub fn paste_species(&mut self, text: &str) -> bool {
        let Some(names) = one_line(text) else {
            return false;
        };
        let edit = &self.species_search;
        let before = edit.text[..edit.anchor.min(edit.focus)].trim_end();
        let gap = if before.is_empty() || before.ends_with([',', ';']) {
            ""
        } else {
            ", "
        };
        self.species_search.paste(&format!("{gap}{names}"));
        self.species_searched();
        true
    }

    /// Settles the listed name `index` with `ids`. A second press takes the choice back.
    pub fn choose_listed(&mut self, index: usize, ids: Vec<String>) {
        if let Some(name) = self.listed.get_mut(index) {
            name.chosen = if name.chosen == ids { vec![] } else { ids };
        }
    }

    /// The forms that the settled names of the list mean.
    pub fn settled_forms(&self) -> Vec<String> {
        let draft = self.draft();
        let forms = |name: &ListedName| match &name.result {
            NameResult::Form(id) if name.all_forms => {
                species_forms(&draft, self.species_kind, id).unwrap_or_default()
            }
            _ => name.chosen.clone(),
        };
        self.listed.iter().flat_map(forms).collect()
    }

    /// The settled forms that the bans or exceptions do not cover yet.
    pub fn listed_forms(&self) -> Vec<String> {
        self.species_kind
            .missing(&self.draft(), &self.settled_forms())
    }

    /// The listed names that mean the regular form of a species with other forms.
    pub fn plain_names(&self) -> Vec<usize> {
        let draft = self.draft();
        let regular = |name: &ListedName| match &name.result {
            NameResult::Form(id) if !name.all_forms => {
                let named = self.pokemon.iter().find(|p| p.id == *id);
                named.is_some_and(|p| !p.name.contains(" ("))
                    && species_forms(&draft, self.species_kind, id)
                        .is_ok_and(|all| all.iter().any(|f| f != id))
            }
            _ => false,
        };
        let listed = self.listed.iter().enumerate();
        listed
            .filter(|(_, name)| regular(name))
            .map(|(i, _)| i)
            .collect()
    }

    /// Takes every form of the species that `plain_names` gives.
    pub fn include_other_forms(&mut self) {
        for i in self.plain_names() {
            self.listed[i].all_forms = true;
        }
    }

    /// Adds the settled names of the list. The other names stay in the search.
    pub fn add_listed(&mut self) {
        let ids = self.listed_forms();
        if ids.is_empty() || self.updates.open {
            return;
        }
        let open: Vec<&str> = self
            .listed
            .iter()
            .filter(|n| n.chosen.is_empty())
            .map(|n| n.text.as_str())
            .collect();
        // The last comma keeps the names a list, and separates them from the next paste.
        let rest: String = open.iter().map(|name| format!("{name}, ")).collect();
        self.add_species(&ids);
        set_text(&mut self.species_search, &rest);
        self.species_searched();
    }

    /// The quick filters on the open list.
    fn applied(&self) -> Applied {
        match self.species_kind {
            SpeciesList::Bans => self.editor.ban_groups.clone(),
            SpeciesList::Exceptions => self.editor.exception_groups.clone(),
        }
    }

    /// Takes the species lists of `draft`, with the quick filters on the open one.
    fn set_species(&mut self, draft: &Draft, applied: Applied) {
        let mut next = Editor {
            ban_groups: self.editor.ban_groups.clone(),
            exception_groups: self.editor.exception_groups.clone(),
            ..edit(draft)
        };
        match self.species_kind {
            SpeciesList::Bans => next.ban_groups = applied,
            SpeciesList::Exceptions => next.exception_groups = applied,
        }
        self.edit_rules(next);
    }

    /// Adds `ids` to the bans, or to the exceptions on their tab.
    pub fn add_species(&mut self, ids: &[String]) {
        let draft = self.species_kind.add(&self.draft(), ids);
        self.set_species(&draft, self.applied());
        set_text(&mut self.species_search, "");
        self.species_searched();
    }

    pub fn remove_species(&mut self, id: &str) {
        let mut draft = self.draft();
        match self.species_kind {
            SpeciesList::Bans => draft.bans.retain(|item| item != id),
            SpeciesList::Exceptions => draft.exceptions.retain(|item| item != id),
        }
        let mut applied = self.applied();
        applied.forget(id);
        self.set_species(&draft, applied);
    }

    /// Adds a quick filter, or removes it when `on`.
    pub fn toggle_group(&mut self, group: Group, on: bool) {
        let (draft, mut applied) = (self.draft(), self.applied());
        let next = if on {
            applied.remove(&draft, self.species_kind, group)
        } else {
            applied.add(&draft, self.species_kind, group)
        };
        match next {
            Ok(next) => self.set_species(&next, applied),
            Err(e) => self.error = e,
        }
    }

    /// Adds the first `count` forms of the official Overall list of the league.
    pub fn add_top(&mut self, count: usize) {
        match league(&self.draft()) {
            Ok(league) => self.add_species(league.first(count)),
            Err(e) => self.error = e,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::studio;
    use super::*;

    fn paste(s: &mut Studio, text: &str) {
        if !s.paste_species(text) {
            s.species_search.paste(text);
            s.species_searched();
        }
    }

    #[test]
    fn a_pasted_list_adds_the_clear_names_and_keeps_the_others() {
        let mut s = studio();
        paste(&mut s, "Lugia\r\nGiratina\nShadow Mewtwo,\nZzyzx\n");
        assert_eq!(
            s.species_search.text,
            "Lugia, Giratina, Shadow Mewtwo, Zzyzx"
        );
        assert_eq!(s.listed_forms(), ["lugia", "mewtwo_shadow"]);
        s.add_listed();
        assert_eq!(s.draft().bans, ["lugia", "mewtwo_shadow"]);
        assert_eq!(s.species_search.text, "Giratina, Zzyzx, ");
        // The next list does not join the last name.
        paste(&mut s, "Ho-Oh\nMew");
        assert_eq!(s.listed_forms(), ["ho_oh", "mew"]);
        s.choose_listed(0, vec!["giratina_origin".into()]);
        s.add_listed();
        let bans = ["lugia", "mewtwo_shadow", "giratina_origin", "ho_oh", "mew"];
        assert_eq!(s.draft().bans, bans);
        assert_eq!(s.species_search.text, "Zzyzx, ");
        // One name without a match is still a list, so Enter cannot accept a guess.
        assert!(is_list(&s.species_search.text));
        s.add_listed();
        assert_eq!(s.draft().bans, bans);
        // Each list is one step.
        s.undo();
        s.undo();
        assert!(s.draft().bans.is_empty());
    }

    #[test]
    fn a_choice_stays_while_the_designer_edits_the_list() {
        let mut s = studio();
        paste(&mut s, "Giratina, Lugia");
        s.choose_listed(0, vec!["giratina_origin".into()]);
        paste(&mut s, ", Mew");
        assert_eq!(s.listed_forms(), ["giratina_origin", "lugia", "mew"]);
        s.choose_listed(0, vec!["giratina_origin".into()]);
        assert_eq!(s.listed_forms(), ["lugia", "mew"]);
    }

    #[test]
    fn a_list_moves_to_the_other_tab() {
        let mut s = studio();
        paste(&mut s, "Lugia, Mew");
        s.species_kind_picked(SpeciesList::Exceptions);
        s.add_listed();
        assert_eq!(s.draft().exceptions, ["lugia", "mew"]);
        assert!(s.draft().bans.is_empty());
    }

    #[test]
    fn a_plain_name_can_take_the_other_forms() {
        let mut s = studio();
        s.pokemon = ["Deoxys", "Lugia", "Rotom (Wash)"]
            .map(|name| Pokemon {
                id: name.to_lowercase().replace(" (", "_").replace(')', ""),
                name: name.into(),
                types: vec![],
            })
            .into();
        paste(&mut s, "Deoxys, Lugia, Rotom Wash");
        assert_eq!(s.plain_names(), [0]);
        s.include_other_forms();
        assert_eq!(s.listed_forms().len(), 6);
        assert!(s.plain_names().is_empty());
        // A ban on Lugia covers its Shadow form. An exception does not.
        s.editor.draft.shadows = true;
        s.species_kind_picked(SpeciesList::Exceptions);
        assert_eq!(s.plain_names(), [1]);
    }

    #[test]
    fn the_other_forms_follow_the_tab() {
        let mut s = studio();
        s.editor.draft.shadows = true;
        s.editor.draft.megas = false;
        s.pokemon = vec![Pokemon {
            id: "charizard".into(),
            name: "Charizard".into(),
            types: vec![],
        }];
        paste(&mut s, "Charizard, Giratina");
        s.choose_listed(1, vec!["giratina_origin".into()]);
        s.include_other_forms();
        let bans = ["charizard", "charizard_mega_x", "charizard_mega_y"];
        assert_eq!(s.listed_forms(), [&bans[..], &["giratina_origin"]].concat());
        s.species_kind_picked(SpeciesList::Exceptions);
        let exceptions = ["charizard", "charizard_shadow", "giratina_origin"];
        assert_eq!(s.listed_forms(), exceptions);
        // The switches can change while the list is open.
        s.editor.draft.megas = true;
        assert_eq!(s.listed_forms().len(), 5);
        s.editor.draft.megas = false;
        assert_eq!(s.listed_forms(), exceptions);
        // With both switches off, only one form is left on this tab.
        s.editor.draft.shadows = false;
        assert_eq!(s.listed_forms(), ["charizard", "giratina_origin"]);
        s.species_kind_picked(SpeciesList::Bans);
        assert_eq!(s.listed_forms(), [&bans[..], &["giratina_origin"]].concat());
    }

    #[test]
    fn undo_restores_what_a_quick_filter_added() {
        let mut s = studio();
        s.add_species(&["mew".into()]);
        s.toggle_group(Group::Mythical, false);
        s.toggle_group(Group::Mythical, true);
        assert_eq!(s.draft().bans, ["mew"]);
        s.undo();
        s.toggle_group(Group::Mythical, true);
        assert_eq!(s.draft().bans, ["mew"]);
    }

    #[test]
    fn a_quick_filter_is_one_step_and_a_second_press_removes_it() {
        let mut s = studio();
        s.add_species(&["garchomp".into()]);
        s.toggle_group(Group::Mythical, false);
        assert_eq!(s.draft().bans.len(), 30);
        s.toggle_group(Group::Mythical, true);
        assert_eq!(s.draft().bans, ["garchomp"]);
        s.undo();
        assert_eq!(s.draft().bans.len(), 30);
        s.undo();
        assert_eq!(s.draft().bans, ["garchomp"]);
    }
}
