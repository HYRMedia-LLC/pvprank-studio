//! The alternate scenarios of the open matchup: the moves, the baits and the ways to play that the designer selects
//! there. They do not change the draft.

use rune::Tx;
use std::sync::Arc;
use studio_analysis::Report;
use studio_analysis::alternates::{Matchup, Moveset, Scenarios, Way, run};

use super::{Run, Studio};

/// The rows of each side before **Show more**.
const FIRST_ROWS: usize = 8;
const MORE_ROWS: usize = 40;

/// The panel of one matchup.
pub struct Alternates {
    /// The run that the matchup comes from.
    report: Arc<Report>,
    /// What the designer selected.
    asked: Matchup,
    /// The last results. They stay in view until the ones for `asked` are ready.
    pub found: Option<Scenarios>,
    pub error: String,
    /// The number of rows of each side.
    pub shown: [usize; 2],
}

impl Alternates {
    /// Whether `moves` are the selected moves of one side.
    fn has_moves(&self, side: usize, moves: &Moveset) -> bool {
        match &self.asked.moves[side] {
            Some(asked) => asked == moves,
            None => self.shown_moves(side) == Some(moves),
        }
    }

    /// The selected moves of one side in the results that show.
    fn shown_moves(&self, side: usize) -> Option<&Moveset<'static>> {
        let mut rows = self.found.as_ref()?.results.sides[side].rows.iter();
        rows.find(|row| row.selected).map(|row| &row.moveset)
    }

    pub fn shields(&self) -> i32 {
        self.asked.shields
    }

    fn waits(&self) -> bool {
        let ready = self.found.as_ref().is_some_and(|f| f.matchup == self.asked);
        !ready && self.error.is_empty()
    }
}

impl Studio {
    /// The run that the details show. A form that left the cup shows its baseline run.
    pub fn shown_run(&self) -> Option<&Run> {
        if self.before {
            self.baseline()
        } else {
            self.run.as_ref()
        }
    }

    /// The panel, while its matchup is the one of the details.
    pub fn open_alternates(&self) -> Option<&Alternates> {
        let run = self.shown_run().filter(|_| self.details)?;
        self.alternates.as_ref().filter(|open| {
            Arc::ptr_eq(&open.report, &run.report)
                && open.asked.forms == [&self.selected, &self.opponent].map(String::clone)
        })
    }

    /// Opens the scenarios of the matchup in the details when each side has `shields`.
    pub fn show_alternates(&mut self, shields: i32, tx: &mut Tx) {
        let Some(run) = self.shown_run() else { return };
        self.alternates = Some(Alternates {
            report: run.report.clone(),
            asked: Matchup {
                forms: [self.selected.clone(), self.opponent.clone()],
                shields,
                moves: [None, None],
                baits: None,
                plays: [None, None],
            },
            found: None,
            error: String::new(),
            shown: [FIRST_ROWS; 2],
        });
        crate::ui::focus_on(tx, "alternates-back");
    }

    pub fn hide_alternates(&mut self, tx: &mut Tx) {
        if let Some(open) = self.alternates.take() {
            crate::ui::focus_on(tx, &format!("shields-{}", open.asked.shields));
        }
    }

    fn select_scenario(&mut self, select: impl FnOnce(&mut Matchup)) {
        if let Some(open) = &mut self.alternates {
            select(&mut open.asked);
            open.error.clear();
        }
    }

    /// Selects the moves of one side in the panel only. Other moves go back to the choice of the simulator.
    pub fn select_moves(&mut self, side: usize, moves: Moveset<'static>) {
        let open = self.alternates.as_ref();
        let same = open.is_some_and(|open| open.has_moves(side, &moves));
        self.select_scenario(|asked| {
            asked.moves[side] = Some(moves);
            if !same {
                asked.plays[side] = None;
            }
        });
    }

    /// Selects how one side plays in the panel only. While a run with other moves plays, the panel still shows
    /// the ways of the old moves, and the new moves do not have them.
    pub fn select_way(&mut self, side: usize, way: Way) {
        let open = self.alternates.as_ref();
        let current = |open: &Alternates| {
            let shown = open.shown_moves(side);
            shown.is_some_and(|moves| open.has_moves(side, moves))
        };
        if open.is_some_and(current) {
            self.select_scenario(|asked| asked.plays[side] = way);
        }
    }

    /// Selects the baits of both sides in the panel only.
    pub fn select_baits(&mut self, baits: [usize; 2]) {
        self.select_scenario(|asked| asked.baits = Some(baits));
    }

    pub fn show_more_movesets(&mut self, side: usize) {
        if let Some(open) = &mut self.alternates {
            open.shown[side] += MORE_ROWS;
        }
    }

    /// Runs the selected scenario. One run plays at a time, on one thread, so it does not wait for a search or
    /// for the battles at the other shield counts.
    pub(super) fn follow_alternates(&mut self) {
        if self.open_alternates().is_none() {
            self.alternates = None;
        }
        let (Some(open), Some(run_of)) = (&self.alternates, self.shown_run()) else {
            return;
        };
        if self.playing_alternates || !open.waits() {
            return;
        }
        let (draft, asked, report) = (
            run_of.draft.clone(),
            open.asked.clone(),
            open.report.clone(),
        );
        self.playing_alternates = true;
        let work = {
            let asked = asked.clone();
            move || run(&draft, &asked)
        };
        self.spawn(work, move |s, done, _| s.played(&report, &asked, done));
    }

    /// Keeps the results of `asked`. A panel with another selection does not take them.
    fn played(&mut self, report: &Arc<Report>, asked: &Matchup, done: Result<Scenarios, String>) {
        self.playing_alternates = false;
        let open = self.alternates.as_mut();
        let Some(open) = open.filter(|o| Arc::ptr_eq(&o.report, report) && o.asked == *asked)
        else {
            return;
        };
        match done {
            Ok(found) => open.found = Some(found),
            Err(e) => open.error = e,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::studio;
    use super::*;
    use studio_formats::Draft;

    fn opened() -> Studio {
        let mut s = studio();
        let draft = Draft::default();
        let report = Arc::new(studio_analysis::analyze(&draft).unwrap());
        s.run = Some(Run {
            draft,
            report,
            time: String::new(),
        });
        s.show_match("medicham".into(), "malamar".into());
        s.show_alternates(1, &mut Tx::default());
        // The tests give the results. No worker starts.
        s.playing_alternates = true;
        s
    }

    fn play(s: &mut Studio, asked: &Matchup) {
        let run_of = s.run.as_ref().unwrap();
        let (report, done) = (run_of.report.clone(), run(&run_of.draft, asked));
        s.played(&report, asked, done);
        s.playing_alternates = true;
    }

    fn asked(s: &Studio) -> Matchup {
        s.open_alternates().unwrap().asked.clone()
    }

    #[test]
    fn the_panel_drops_the_result_of_an_older_selection() {
        let mut s = opened();
        let first = asked(&s);
        s.select_baits([0, 2]);
        play(&mut s, &first);
        assert!(s.open_alternates().unwrap().found.is_none());
        let second = asked(&s);
        play(&mut s, &second);
        let open = s.open_alternates().unwrap();
        assert_eq!(open.found.as_ref().unwrap().baits, [0, 2]);
        assert!(!open.waits());
        // The other matchup has the same shields.
        s.show_match("medicham".into(), "umbreon".into());
        s.follow_alternates();
        assert!(s.alternates.is_none());
        s.show_alternates(1, &mut Tx::default());
        play(&mut s, &first);
        assert!(s.open_alternates().unwrap().found.is_none());
    }

    #[test]
    fn a_selection_changes_the_panel_and_not_the_draft() {
        let mut s = opened();
        let before = [&s.editor.draft, &s.run.as_ref().unwrap().draft].map(Clone::clone);
        let first = asked(&s);
        play(&mut s, &first);
        let rows = &s.open_alternates().unwrap().found.as_ref().unwrap();
        let other = rows.results.sides[1].rows.iter().find(|row| !row.selected);
        let moves = other.unwrap().moveset.clone();
        s.select_moves(1, moves.clone());
        assert!(s.open_alternates().unwrap().waits());
        let next = asked(&s);
        play(&mut s, &next);
        let found = s.open_alternates().unwrap().found.as_ref().unwrap();
        let selected = found.results.sides[1].rows.iter().find(|row| row.selected);
        assert_eq!(selected.unwrap().moveset, moves);
        let after = [&s.editor.draft, &s.run.as_ref().unwrap().draft].map(Clone::clone);
        assert_eq!(after, before);
        s.hide_alternates(&mut Tx::default());
        assert!(s.open_alternates().is_none() && !s.opponent.is_empty());
    }

    #[test]
    fn a_way_to_play_stays_until_its_side_has_other_moves() {
        let mut s = opened();
        let first = asked(&s);
        play(&mut s, &first);
        let sides = &s.open_alternates().unwrap().found.as_ref().unwrap();
        let sides = sides.results.sides.clone();
        let way = |side: usize| sides[side].plays.last().unwrap().moves;
        let moves = |side: usize, selected: bool| {
            let mut rows = sides[side].rows.iter();
            let row = rows.find(|row| row.selected == selected).unwrap();
            row.moveset.clone()
        };
        let ways = [way(0), way(1)];
        assert!(ways.iter().all(Option::is_some));
        s.select_way(0, ways[0]);
        s.select_way(1, ways[1]);
        assert!(s.open_alternates().unwrap().waits());
        let next = asked(&s);
        assert_eq!(next.plays, ways);
        play(&mut s, &next);
        let found = s.open_alternates().unwrap().found.as_ref().unwrap();
        for (side, way) in found.results.sides.iter().zip(ways) {
            let selected = side.plays.iter().find(|p| p.selected).unwrap();
            assert_eq!((selected.moves, selected.outcome), (way, found.selected()));
        }

        // The selected row and the baits keep the ways.
        s.select_moves(0, moves(0, true));
        s.select_baits([0, 2]);
        assert_eq!(asked(&s).plays, ways);
        s.select_moves(0, moves(0, false));
        assert_eq!(asked(&s).plays, [None, ways[1]]);
        // The panel still shows the ways of the old moves.
        s.select_way(0, ways[0]);
        assert_eq!(asked(&s).plays, [None, ways[1]]);
        s.select_way(1, None);
        assert_eq!(asked(&s).plays, [None, None]);
    }
}
