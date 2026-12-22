//! The bans and exceptions: one form, a pasted list, a quick filter or the top of a ranking.

use studio_formats::quick_add::{Group, NameResult, add_group, match_names, remove_group};

use super::*;

/// How many of the first ranks the designer can add at once.
pub const TOP_RANKS: [usize; 4] = [10, 25, 50, 100];

/// A name in the species search.
pub struct ListedName {
    pub text: String,
    pub result: NameResult,
    /// The forms to add. Empty until the designer settles an unclear name.
    pub chosen: Vec<String>,
}

/// Whether the text of the species search is a list of names.
pub fn is_list(text: &str) -> bool {
    text.contains([',', ';'])
}

impl Studio {
    pub fn species_kind_picked(&mut self, kind: SpeciesList) {
        self.species_kind = kind;
        self.all_species = false;
        set_text(&mut self.species_search, "");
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
                let chosen = match (&name.result, same) {
                    (NameResult::Form(id), _) => vec![id.clone()],
                    (_, Some(same)) => std::mem::take(&mut same.chosen),
                    _ => vec![],
                };
                ListedName {
                    text: name.text,
                    result: name.result,
                    chosen,
                }
            })
            .collect();
    }

    /// Pastes text with line breaks into the species search as a list. The field has one line,
    /// so Rune would join the names. Returns whether it pasted the text.
    pub fn paste_species(&mut self, text: &str) -> bool {
        if !text.trim().contains(['\n', '\r', '\t']) {
            return false;
        }
        let names: Vec<&str> = text
            .split(['\n', '\r', '\t'])
            .map(|name| name.trim().trim_end_matches([',', ';']))
            .filter(|name| !name.is_empty())
            .collect();
        self.species_search.paste(&names.join(", "));
        self.species_searched();
        true
    }

    /// Settles the listed name `index` with `ids`. A second press takes the choice back.
    pub fn choose_listed(&mut self, index: usize, ids: Vec<String>) {
        if let Some(name) = self.listed.get_mut(index) {
            name.chosen = if name.chosen == ids { vec![] } else { ids };
        }
    }

    /// The forms of the pasted list that the bans or exceptions do not cover yet.
    pub fn listed_forms(&self) -> Vec<String> {
        let ids: Vec<String> = self.listed.iter().flat_map(|n| n.chosen.clone()).collect();
        self.species_kind.missing(&self.draft(), &ids)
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
        let rest = open.join(", ");
        self.add_species(&ids);
        set_text(&mut self.species_search, &rest);
        self.species_searched();
    }

    /// Adds `ids` to the bans, or to the exceptions on their tab.
    pub fn add_species(&mut self, ids: &[String]) {
        self.edit_rules(edit(&self.species_kind.add(&self.draft(), ids)));
        set_text(&mut self.species_search, "");
        self.species_searched();
    }

    pub fn remove_species(&mut self, id: &str) {
        let mut draft = self.draft();
        match self.species_kind {
            SpeciesList::Bans => draft.bans.retain(|item| item != id),
            SpeciesList::Exceptions => draft.exceptions.retain(|item| item != id),
        }
        self.edit_rules(edit(&draft));
    }

    /// Adds a quick filter, or removes it when `on`.
    pub fn toggle_group(&mut self, group: Group, on: bool) {
        let change = if on { remove_group } else { add_group };
        match change(&self.draft(), self.species_kind, group) {
            Ok(draft) => self.edit_rules(edit(&draft)),
            Err(e) => self.error = e,
        }
    }

    /// The ranking of the current rules. A new name does not make it old.
    pub fn current_run(&self) -> Option<&Run> {
        let mut draft = self.draft();
        self.run.as_ref().filter(|run| {
            draft.name.clone_from(&run.draft.name);
            self.job.is_none() && run.draft == draft
        })
    }

    /// Adds the first `count` forms of the current ranking.
    pub fn add_top(&mut self, count: usize) {
        let Some(run) = self.current_run() else {
            return;
        };
        let rows = run.report.rows.iter().take(count);
        let ids: Vec<String> = rows.map(|row| row.id.clone()).collect();
        self.add_species(&ids);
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
        assert_eq!(s.species_search.text, "Giratina, Zzyzx");
        s.choose_listed(0, vec!["giratina_origin".into()]);
        s.add_listed();
        assert_eq!(s.draft().bans.last().unwrap(), "giratina_origin");
        assert_eq!(s.species_search.text, "Zzyzx");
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
