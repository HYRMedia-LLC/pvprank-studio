//! The Matchups tab: the group, its opponents, the shields of the view and the core.

use rune::TextEdit;
use std::sync::Arc;
use studio_analysis::Report;
use studio_analysis::matchups::{ratings, totals};

use studio_formats::team::problems;
use studio_formats::{Advanced, Part};

use super::cup::compute;
use super::quick_add::{Names, one_line};
use super::{Studio, Tab, is_list, set_text};

pub type Matrix = Vec<Vec<i32>>;

/// The largest core. A player takes three Pokémon to a battle.
pub const CORE: usize = 3;

/// Forms of the run.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// The first forms of the official Overall ranking.
    Top(usize),
    Custom(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sort {
    Rank,
    Wins,
    Average,
    Against(String),
}

/// A list of the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Group,
    Opponents,
}

pub struct Board {
    pub group: Pick,
    /// None shows the group on both sides.
    pub opponents: Option<Pick>,
    /// None uses the shields of the run.
    pub shields: Option<i32>,
    pub sort: Sort,
    pub reversed: bool,
    pub core: Vec<String>,
    /// Only the first lines of the core show, so that the grid has more rows.
    pub core_closed: bool,
    pub search: TextEdit,
    names: Names,
    pub error: String,
    /// The ratings at each shield count that the report does not have.
    others: [Option<Matrix>; 3],
    report: Option<Arc<Report>>,
    pub(super) loading: bool,
    /// The team rules for the forms of the run.
    pub rules: Part,
    /// Why no team of the forms of the run can be legal.
    pub no_team: Option<String>,
    /// What `rules` comes from. A member of a core is a row of this report.
    ruled: Option<(Arc<Report>, Option<Advanced>)>,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            group: Pick::Top(12),
            opponents: None,
            shields: None,
            sort: Sort::Rank,
            reversed: false,
            core: vec![],
            core_closed: false,
            search: TextEdit::default(),
            names: Names::default(),
            error: String::new(),
            others: Default::default(),
            report: None,
            loading: false,
            rules: Part::default(),
            no_team: None,
            ruled: None,
        }
    }
}

impl Studio {
    /// The shields of the Matchups tab. They do not change the rules.
    pub fn board_shields(&self) -> i32 {
        let run = self.run.as_ref().map_or(1, |run| run.draft.shields);
        self.board.shields.unwrap_or(run)
    }

    /// The ratings of the run when each side has `shields`, if they are ready.
    pub fn ratings_at(&self, shields: i32) -> Option<&Matrix> {
        let run = self.run.as_ref()?;
        if shields == run.draft.shields {
            return Some(&run.report.matrix);
        }
        let ready = self.board.report.as_ref()?;
        let others = self.board.others.get(usize::try_from(shields).ok()?)?;
        others.as_ref().filter(|_| Arc::ptr_eq(ready, &run.report))
    }

    fn picked(&self, pick: &Pick) -> Vec<usize> {
        let Some(run) = &self.run else { return vec![] };
        let rows = &run.report.rows;
        match pick {
            Pick::Top(n) => (0..rows.len().min(*n)).collect(),
            Pick::Custom(ids) => {
                let row = |id: &String| rows.iter().position(|row| row.id == *id);
                ids.iter().filter_map(row).collect()
            }
        }
    }

    /// The rows of the report on one side of the board, in the order of the ranking or the list.
    pub fn board_side(&self, side: Side) -> Vec<usize> {
        match (side, &self.board.opponents) {
            (Side::Opponents, Some(pick)) => self.picked(pick),
            _ => self.picked(&self.board.group),
        }
    }

    /// The group in the order of the sort.
    pub fn board_rows(&self) -> Vec<usize> {
        let mut rows = self.board_side(Side::Group);
        let opponents = self.board_side(Side::Opponents);
        rows.sort_unstable();
        if let Some(matrix) = self.ratings_at(self.board_shields()) {
            match &self.board.sort {
                Sort::Rank => {}
                Sort::Wins => rows.sort_by_key(|&row| {
                    let totals = totals(matrix, row, &opponents);
                    std::cmp::Reverse((totals.wins, totals.draws))
                }),
                Sort::Average => rows.sort_by(|&a, &b| {
                    let average = |row| totals(matrix, row, &opponents).average;
                    average(b).total_cmp(&average(a))
                }),
                Sort::Against(id) => {
                    if let [column] = self.picked(&Pick::Custom(vec![id.clone()]))[..] {
                        rows.sort_by_key(|&row| std::cmp::Reverse(matrix[row][column]));
                    }
                }
            }
        }
        if self.board.reversed {
            rows.reverse();
        }
        rows
    }

    /// The rows of the core.
    pub fn board_core(&self) -> Vec<usize> {
        self.picked(&Pick::Custom(self.board.core.clone()))
    }

    /// Sorts by `sort`. A second press reverses the order.
    pub fn sort_board(&mut self, sort: Sort) {
        self.board.reversed = self.board.sort == sort && !self.board.reversed;
        self.board.sort = sort;
    }

    /// Shows `pick` on one side. None shows the group as the opponents.
    pub fn pick_board(&mut self, side: Side, pick: Option<Pick>) {
        match (side, pick) {
            (Side::Group, Some(pick)) => self.board.group = pick,
            (Side::Group, None) => {}
            (Side::Opponents, pick) => self.board.opponents = pick,
        }
    }

    fn ids(&self, rows: &[usize]) -> Vec<String> {
        let Some(run) = &self.run else { return vec![] };
        rows.iter()
            .map(|&i| run.report.rows[i].id.clone())
            .collect()
    }

    /// Adds `id` to one side, or removes it. The side becomes a list of its own.
    pub fn toggle_board(&mut self, side: Side, id: &str) {
        let mut ids = self.ids(&self.board_side(side));
        match ids.iter().position(|other| other == id) {
            Some(i) => drop(ids.remove(i)),
            None => ids.push(id.to_owned()),
        }
        self.pick_board(side, Some(Pick::Custom(ids)));
        if side == Side::Group {
            self.keep_core();
        }
    }

    /// A member of the core is always in the group.
    fn keep_core(&mut self) {
        let group = self.ids(&self.board_side(Side::Group));
        self.board.core.retain(|id| group.contains(id));
    }

    /// Adds `id` to the core, or removes it.
    pub fn toggle_core(&mut self, id: &str) {
        let core = &mut self.board.core;
        if let Some(i) = core.iter().position(|other| other == id) {
            core.remove(i);
        } else if core.len() < CORE {
            core.push(id.to_owned());
            if !self
                .ids(&self.board_side(Side::Group))
                .iter()
                .any(|other| other == id)
            {
                self.toggle_board(Side::Group, id);
            }
        }
    }

    pub fn board_is_list(&self) -> bool {
        is_list(&self.board.search.text)
    }

    /// The forms of the run that a pasted list names, and the names without one.
    pub fn board_listed(&self) -> (Vec<String>, Vec<String>) {
        let (mut ids, mut unknown) = (vec![], vec![]);
        let rows = self.run.iter().flat_map(|run| &run.report.rows);
        let known: Vec<&String> = rows.map(|row| &row.id).collect();
        for name in self.board.names.of(&self.board.search.text).iter() {
            match name.form() {
                Ok(id) if known.contains(&&id) => ids.push(id),
                _ => unknown.push(name.text.clone()),
            }
        }
        (ids, unknown)
    }

    /// Shows the forms of the pasted list on one side. The names without a form stay in the search.
    pub fn show_listed(&mut self, side: Side) {
        let (ids, unknown) = self.board_listed();
        if ids.is_empty() {
            return;
        }
        self.pick_board(side, Some(Pick::Custom(ids)));
        self.keep_core();
        // The last comma keeps the names a list.
        let rest: String = unknown.iter().map(|name| format!("{name}, ")).collect();
        set_text(&mut self.board.search, &rest);
    }

    /// Pastes text with line breaks as a list. Returns whether it pasted the text.
    pub fn paste_board(&mut self, text: &str) -> bool {
        let Some(names) = one_line(text) else {
            return false;
        };
        self.board.search.paste(&names);
        true
    }

    /// Runs the battles again after an error.
    pub fn retry_board(&mut self) {
        self.board.error.clear();
    }

    /// Runs the battles at the other shield counts when a view needs them.
    pub(super) fn follow_board(&mut self) {
        let Some(run) = &self.run else { return };
        let same = self
            .board
            .report
            .as_ref()
            .is_some_and(|r| Arc::ptr_eq(r, &run.report));
        if !same {
            self.board.report = Some(run.report.clone());
            self.board.others = Default::default();
            self.board.error.clear();
            let known = |id: &String| run.report.rows.iter().any(|row| row.id == *id);
            self.board.core.retain(known);
        }
        let advanced = &self.editor.draft.advanced;
        let ruled = self
            .board
            .ruled
            .as_ref()
            .is_some_and(|(report, of)| Arc::ptr_eq(report, &run.report) && of == advanced);
        let shown = matches!(self.tab, Tab::Matchups | Tab::Balance | Tab::Optimize);
        if shown && !ruled {
            let draft = run.draft.clone().with_team_rules(&self.editor.draft);
            let ids: Vec<_> = run.report.rows.iter().map(|row| row.id.clone()).collect();
            let rules = Part::new(&draft, &ids);
            let problems = problems(&draft, &ids).unwrap_or_default();
            self.board.no_team = problems.into_iter().next();
            self.board.ruled = Some((run.report.clone(), advanced.clone()));
            self.board.rules = rules.unwrap_or_else(|e| {
                self.error = e;
                Part::default()
            });
        }
        let opened = self.tab == Tab::Matchups || self.details && !self.opponent.is_empty();
        if !opened || self.board.loading || self.job.is_some() || !self.board.error.is_empty() {
            return;
        }
        let first = self.board_shields();
        let missing = [first, 0, 1, 2]
            .into_iter()
            .find(|n| self.ratings_at(*n).is_none());
        let Some(shields) = missing else { return };
        self.board.loading = true;
        let report = run.report.clone();
        let draft = run.draft.clone();
        self.spawn(
            move || {
                let ids: Vec<_> = report.rows.iter().map(|row| row.id.clone()).collect();
                compute(|| ratings(&draft, &ids, shields)).map(|matrix| (report, matrix))
            },
            move |s, done, _| {
                s.board.loading = false;
                match done {
                    Ok((report, matrix)) => {
                        let now = s.board.report.as_ref();
                        if now.is_some_and(|now| Arc::ptr_eq(now, &report)) {
                            s.board.others[shields as usize] = Some(matrix);
                        }
                    }
                    Err(e) => s.board.error = e,
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::studio;
    use super::super::{Run, Studio};
    use super::*;
    use studio_formats::Draft;

    fn with_run() -> Studio {
        let mut s = studio();
        let draft = Draft::default();
        let report = Arc::new(studio_analysis::analyze(&draft).unwrap());
        s.run = Some(Run {
            draft,
            report,
            time: String::new(),
        });
        s
    }

    #[test]
    fn a_core_member_joins_the_group_and_leaves_with_it() {
        let mut s = with_run();
        let ids = s.ids(&(0..20).collect::<Vec<_>>());
        s.toggle_core(&ids[0]);
        s.toggle_core(&ids[15]);
        assert_eq!(s.board_side(Side::Group).len(), 13);
        assert_eq!(s.board_core(), [0, 15]);
        s.toggle_core(&ids[1]);
        s.toggle_core(&ids[2]);
        assert_eq!(s.board.core.len(), CORE);
        s.toggle_board(Side::Group, &ids[15]);
        assert_eq!(s.board_core(), [0, 1]);
        s.pick_board(Side::Opponents, Some(Pick::Top(24)));
        assert_eq!(s.board_side(Side::Opponents).len(), 24);
        assert_eq!(s.board_side(Side::Group).len(), 12);
    }

    #[test]
    fn a_sort_uses_the_ratings_and_a_second_press_reverses_it() {
        let mut s = with_run();
        assert_eq!(s.board_rows(), (0..12).collect::<Vec<_>>());
        let id = s.ids(&[3]).remove(0);
        s.sort_board(Sort::Against(id.clone()));
        let rows = s.board_rows();
        let matrix = s.ratings_at(1).unwrap();
        assert!(rows.is_sorted_by_key(|&row| std::cmp::Reverse(matrix[row][3])));
        s.sort_board(Sort::Against(id));
        let back = s.board_rows();
        assert_eq!(rows.iter().rev().copied().collect::<Vec<_>>(), back);
    }

    #[test]
    fn the_team_rules_follow_a_run_that_ends_on_another_tab() {
        let mut s = with_run();
        let dark = serde_json::json!({"filter": {"type": "dark"}, "max": 1});
        s.editor.draft.advanced =
            serde_json::from_value(serde_json::json!({"roster": {"limits": [dark]}})).unwrap();
        let dark = |s: &Studio| {
            let rows = s.run.as_ref().unwrap().report.rows.iter().enumerate();
            let dark = rows.filter(|(_, row)| row.types.iter().any(|t| t == "dark"));
            dark.map(|(i, _)| i).collect::<Vec<_>>()
        };
        let follow = |s: &mut Studio, tab| {
            s.tab = tab;
            s.board.loading = true;
            s.follow_board();
        };
        follow(&mut s, Tab::Matchups);
        assert!(s.board.rules.broken(&dark(&s)[..2]).is_some());
        // The next run has other forms, and ends while the tab is closed.
        let mut draft = Draft::default();
        (draft.megas, draft.shadows) = (true, false);
        let report = Arc::new(studio_analysis::analyze(&draft).unwrap());
        s.run = Some(Run {
            draft,
            report,
            time: String::new(),
        });
        follow(&mut s, Tab::Rankings);
        follow(&mut s, Tab::Matchups);
        assert_eq!(s.board.no_team, None);
        let rows = s.run.as_ref().unwrap().report.rows.len();
        let dark = dark(&s);
        for i in (0..rows).filter(|i| *i != dark[0]) {
            let clash = dark.contains(&i);
            assert_eq!(s.board.rules.broken(&[dark[0], i]).is_some(), clash, "{i}");
        }
    }

    #[test]
    fn balance_knows_a_cup_without_a_legal_roster() {
        let mut s = with_run();
        s.tab = Tab::Balance;
        s.follow_board();
        assert_eq!(s.board.no_team, None);
        let limit = serde_json::json!({"filter": {"baseForm": "machamp"}, "min": 2});
        s.editor.draft.advanced = serde_json::from_value(
            serde_json::json!({"roster": {"uniqueDex": true, "limits": [limit]}}),
        )
        .unwrap();
        s.follow_board();
        assert_eq!(
            s.board.no_team.as_deref(),
            Some("Machamp and its Shadow: the team needs 2, but the cup has 1.")
        );
    }

    #[test]
    fn a_pasted_list_becomes_the_group() {
        let mut s = with_run();
        let run = s.run.as_ref().unwrap();
        let names: Vec<_> = run.report.rows[4..7]
            .iter()
            .map(|r| r.name.clone())
            .collect();
        assert!(s.paste_board(&format!("{}\nZzyzx", names.join("\n"))));
        assert_eq!(s.board_listed().1, ["Zzyzx"]);
        s.show_listed(Side::Group);
        assert_eq!(s.board_side(Side::Group), [4, 5, 6]);
        assert_eq!(s.board.search.text, "Zzyzx, ");
        assert_eq!(s.board_listed(), (vec![], vec!["Zzyzx".into()]));
        s.show_listed(Side::Group);
        assert_eq!(s.board_side(Side::Group), [4, 5, 6]);
    }
}
