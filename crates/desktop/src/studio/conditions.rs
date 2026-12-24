//! The conditions of the cup: the open group, the search, and how many forms each choice leaves.

use super::{RuleSection, Screen, Studio};
use studio_formats::Filter;
use studio_formats::conditions::{Conditions, List, choices, count, find};

/// What the counts depend on: the version of the rules and, in the open section, the group and the
/// search.
pub(super) type Key = (u64, Option<(Option<usize>, String)>);

/// How many forms can enter the cup.
#[derive(Clone, Debug, PartialEq)]
pub struct Counts {
    pub(super) key: Key,
    /// With the conditions of the cup.
    pub now: usize,
    /// Without conditions.
    pub all: usize,
    /// Without each line of the conditions.
    pub without: Vec<usize>,
    /// After a press on each choice in the view: in Only, then in No.
    pub pressed: Vec<[usize; 2]>,
}

/// The most results of a search that the pane shows.
const RESULTS: usize = 12;

impl Studio {
    /// The choices in the view: the results of the search, or the open group.
    pub fn condition_choices(&self) -> Vec<Filter> {
        let text = self.condition_search.text.trim();
        if text.is_empty() {
            let group = self.condition_group.and_then(|i| choices().get(i));
            return group.map_or_else(Vec::new, |(_, choices)| choices.clone());
        }
        // The Types section owns the types of the form.
        let mut found = find(text);
        found.retain(|f| !matches!(f, Filter::Type(_)));
        found.truncate(RESULTS);
        found
    }

    /// True when the counts are for the rules and the choices in the view.
    pub fn counts_are_current(&self) -> bool {
        self.condition_counts.as_ref().map(|c| &c.key) == Some(&self.counts_key())
    }

    fn counts_key(&self) -> Key {
        let open = self.rule_section == Some(RuleSection::Conditions);
        let text = || self.condition_search.text.trim().to_lowercase();
        (self.version, open.then(|| (self.condition_group, text())))
    }

    /// Counts the forms again after a change of the rules or the view. A late answer goes.
    pub(super) fn follow_conditions(&mut self) {
        let shown = self.screen == Screen::Workspace && self.inspector.open && !self.details;
        let draft = &self.editor.draft;
        let used = draft
            .advanced
            .as_ref()
            .is_some_and(|a| a.eligibility.is_some());
        let key = self.counts_key();
        let open = key.1.is_some();
        if !shown || !(open || used) || self.counting.as_ref() == Some(&key) {
            return;
        }
        self.counting = Some(key.clone());
        let draft = self.draft();
        let view = if open {
            self.condition_choices()
        } else {
            vec![]
        };
        self.spawn(
            move || {
                let now = Conditions::of(&draft);
                let lines = now.lines();
                let mut options = vec![now.clone(), Conditions::default()];
                options.extend(lines.iter().map(|line| line.without.clone()));
                for choice in &view {
                    options.extend([List::Only, List::Never].map(|list| now.toggle(list, choice)));
                }
                let counts = count(&draft, &options)?;
                let (without, pressed) = counts[2..].split_at(lines.len());
                Ok::<_, String>(Counts {
                    now: counts[0],
                    all: counts[1],
                    without: without.to_vec(),
                    pressed: pressed.as_chunks::<2>().0.to_vec(),
                    key,
                })
            },
            |s, counts, _| match counts {
                Ok(counts) if s.counting.as_ref() == Some(&counts.key) => {
                    s.condition_counts = Some(counts);
                }
                Ok(_) => {}
                Err(_) => s.condition_counts = None,
            },
        );
    }
}
