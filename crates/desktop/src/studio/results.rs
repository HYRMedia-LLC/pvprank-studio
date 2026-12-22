//! Runs and their results: rankings, the optimizer search, the comparison and the inspector.

use rune::Tx;
use std::sync::atomic::Ordering;
use studio_formats::Draft;

use super::cup::compute;
use super::*;

/// The local wall-clock time as `HH:MM:SS`.
fn clock() -> String {
    let since = rune::time::system_now().duration_since(rune::time::UNIX_EPOCH);
    let now = rune::time::LocalTime::at(since.map_or(0, |d| d.as_millis() as i64));
    format!("{:02}:{:02}:{:02}", now.hour, now.minute, now.second)
}

/// Every battle rating of a report is from 0 to 1000.
fn check_ratings(matrix: &[Vec<i32>]) -> Result<(), String> {
    match matrix.iter().flatten().find(|r| !(0..=1000).contains(*r)) {
        Some(rating) => Err(format!("Unexpected battle rating {rating}.")),
        None => Ok(()),
    }
}

impl Studio {
    /// Starts a new version of the rules and runs. Results of older versions go.
    pub(super) fn next_version(&mut self) {
        self.version += 1;
        self.versions.rules.store(self.version, Ordering::Relaxed);
    }

    /// Ranks `draft` for the current version.
    pub fn rank(&mut self, draft: Draft) {
        self.job = Some(Job::Analyze);
        let version = self.version;
        let versions = self.versions.clone();
        self.spawn(
            move || {
                compute(|| {
                    if versions.rules.load(Ordering::Relaxed) != version {
                        return Ok(None);
                    }
                    let report = studio_analysis::analyze(&draft)?;
                    check_ratings(&report.matrix)?;
                    Ok(Some(report))
                })
            },
            move |s, report, _| match report {
                Ok(Some(report)) => s.ranked(version, Arc::new(report), None),
                Ok(None) => {}
                Err(e) => s.failed(version, e),
            },
        );
    }

    pub fn run_rankings(&mut self) {
        if self.job.is_none() && !self.sheet_open() {
            self.next_version();
            self.error.clear();
            self.rank(self.draft());
        }
    }

    /// A completed run of `version`: it becomes the current run, and the run before it the
    /// previous one.
    pub(super) fn ranked(
        &mut self,
        version: u64,
        report: Arc<Report>,
        suggestions: Option<Arc<Search>>,
    ) {
        if self.version != version {
            return;
        }
        let draft = self.draft();
        let previous = self.previous_run(&draft);
        // Open details stay on their form, also when the form left the cup.
        if !self.details && !report.rows.iter().any(|row| row.id == self.selected) {
            self.selected = report
                .rows
                .first()
                .map_or_else(String::new, |r| r.id.clone());
        }
        self.before = false;
        // Without a recommendation the current rules stay on the screen.
        if suggestions.as_ref().is_some_and(|s| !s.improved) {
            self.trial_index = None;
        }
        self.suggestions = suggestions;
        self.progress = None;
        self.stopping = false;
        self.round = 1;
        self.page = 0;
        self.match_page = 0;
        self.job = None;
        self.run = Some(Run {
            draft,
            report,
            time: clock(),
        });
        self.previous = previous;
        // A moves sheet for a form that left the cup has nothing to show.
        if let Some(moves) = &self.editing_moves {
            let id = &moves.id;
            if !self
                .run
                .as_ref()
                .is_some_and(|r| r.report.rows.iter().any(|row| &row.id == id))
            {
                self.editing_moves = None;
            }
        }
        self.opponent.clear();
        set_text(&mut self.opponent_search, "");
        self.match_filter = MatchFilter::All;
        self.review_changed();
    }

    fn failed(&mut self, version: u64, message: String) {
        if self.version != version {
            return;
        }
        let what = if self.job == Some(Job::Optimize) {
            "Optimization failed. "
        } else {
            "Analysis failed. "
        };
        self.error = format!("{what}{message}");
        self.job = None;
        self.progress = None;
        self.stopping = false;
    }

    /// Starts the optimizer search. It runs while the job stays `Optimize` at this version.
    pub fn optimize(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.next_version();
        self.tab = Tab::Optimize;
        self.job = Some(Job::Optimize);
        self.error.clear();
        self.suggestions = None;
        self.progress = None;
        self.stopping = false;
        self.trial_index = Some(0);
        self.applied_trial = None;
        self.show_targets = false;
    }

    /// Runs the search of `version`, and ends the one before. A late result of an old search
    /// is dropped.
    pub(super) fn start_search(&mut self, version: Option<u64>) {
        self.versions
            .search
            .store(version.unwrap_or(0), Ordering::Relaxed);
        let Some(version) = version else { return };
        let draft = self.draft();
        let (handle, versions) = (self.handle.clone(), self.versions.clone());
        std::thread::spawn(move || {
            let live = || versions.search.load(Ordering::Relaxed) == version;
            let result = compute(|| {
                if !live() {
                    return Ok(None);
                }
                studio_optimizer::optimize_until(&draft, |progress| {
                    if !live() || versions.stop_search.load(Ordering::Relaxed) == version {
                        return false;
                    }
                    handle.update(move |s: &mut Studio, _| {
                        if s.version == version && s.job == Some(Job::Optimize) {
                            s.progress = Some(progress);
                        }
                    });
                    true
                })
                .and_then(|(report, search)| {
                    check_ratings(&report.matrix)?;
                    Ok(Some((report, search)))
                })
            });
            if !live() {
                return;
            }
            handle.update(move |s: &mut Studio, _| match result {
                Ok(Some((report, search))) => {
                    s.ranked(version, Arc::new(report), Some(Arc::new(search)))
                }
                Ok(None) => {}
                Err(e) => s.failed(version, e),
            });
        });
    }

    pub fn stop_search(&mut self) {
        if self.job == Some(Job::Optimize) && !self.stopping {
            self.stopping = true;
            self.versions
                .stop_search
                .store(self.version, Ordering::Relaxed);
        }
    }

    pub fn toggle_targets(&mut self) {
        self.show_targets = !self.show_targets;
    }

    pub fn select_trial(&mut self, index: Option<usize>) {
        self.trial_index = index;
    }

    /// Takes the rules of alternative `index` and ranks them.
    pub fn try_trial(&mut self, index: usize) {
        let Some(search) = self.suggestions.clone() else {
            return;
        };
        let Some(trial) = search.trials.get(index) else {
            return;
        };
        if self.job.is_some() {
            return;
        }
        self.change(edit(&trial.draft), false);
        self.tab = Tab::Balance;
        self.show_all_forms();
        self.applied_trial = Some(AppliedTrial {
            edits: trial.edits,
            retained_species: trial.retained_species,
            species: trial.species,
            original_species: search.original_species,
        });
        self.rank(trial.draft.clone());
    }

    /// Removes the search and the type filter of the ranking list.
    pub(super) fn show_all_forms(&mut self) {
        set_text(&mut self.search, "");
        self.list_type = None;
        self.page = 0;
    }

    pub fn pin(&mut self) {
        self.pinned = self.run.clone();
    }

    /// Compares with the previous run again. A flip filter goes when the previous run lacks
    /// the selected form.
    pub fn unpin(&mut self) {
        self.pinned = None;
        let kept = self
            .previous
            .as_ref()
            .is_some_and(|p| p.report.rows.iter().any(|row| row.id == self.selected));
        if self.match_filter == MatchFilter::Flips && !kept {
            self.match_filter = MatchFilter::All;
            self.match_page = 0;
        }
    }

    /// Shows `tab`. The Publish tab asks PvPRank what it accepts.
    pub fn pick_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.page = 0;
        let p = &self.publication;
        if tab == Tab::Publish && !p.busy && p.proposal.is_none() {
            self.ask_proposal();
        }
    }

    /// Mod+F: the rankings search.
    pub fn find(&mut self, tx: &mut Tx) {
        if self.sheet_open() {
            return;
        }
        self.tab = Tab::Rankings;
        tx.focus("search", false);
    }

    /// Shows the details of form `id`.
    pub fn inspect(&mut self, id: String) {
        self.details = true;
        self.selected = id;
        self.before = false;
        self.opponent.clear();
        self.match_page = 0;
        set_text(&mut self.opponent_search, "");
        self.match_filter = MatchFilter::All;
        self.inspector.open = true;
    }

    /// Shows the details that form `id` had in the baseline run.
    pub fn inspect_before(&mut self, id: String) {
        self.inspect(id);
        self.before = true;
    }

    pub fn match_page_picked(&mut self, page: usize) {
        self.match_page = page;
        self.opponent.clear();
    }

    /// The designer typed in the opponent search.
    pub fn opponents_searched(&mut self) {
        self.match_page = 0;
        self.opponent.clear();
    }

    pub fn filter_matches(&mut self, filter: MatchFilter) {
        self.match_filter = filter;
        self.match_page = 0;
        self.opponent.clear();
    }

    /// Shows the battle of `id` against `opponent` (none: the matchup list).
    pub fn show_match(&mut self, id: String, opponent: String) {
        self.details = true;
        self.before &= self.selected == id;
        self.selected = id;
        self.opponent = opponent;
        self.inspector.open = true;
        if self.tab == Tab::Balance {
            self.match_page = 0;
            set_text(&mut self.opponent_search, "");
            self.match_filter = MatchFilter::All;
        }
    }

    pub fn hide_details(&mut self) {
        self.details = false;
    }

    /// Opens the rule pane in the inspector.
    pub fn show_rules(&mut self) {
        self.pane_changed(
            false,
            Pane {
                open: true,
                ..self.inspector
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::tests::studio;

    #[test]
    fn a_search_without_a_recommendation_keeps_the_current_rules_on_the_screen() {
        let draft = studio_formats::Draft {
            types: vec![],
            advanced: serde_json::from_value(serde_json::json!({"eligibility": {"or": [
                {"form": "murkrow_shadow"}, {"form": "annihilape_shadow"},
                {"form": "greninja_shadow"}, {"form": "wigglytuff"}
            ]}}))
            .unwrap(),
            ..Default::default()
        };
        let (report, search) = studio_optimizer::optimize_with_report(&draft).unwrap();
        let report = Arc::new(report);
        for improved in [true, false] {
            let mut s = studio();
            s.optimize();
            let search = Search {
                improved,
                ..search.clone()
            };
            s.ranked(s.version, report.clone(), Some(Arc::new(search)));
            assert_eq!(s.trial().is_some(), improved);
        }
    }

    #[test]
    fn a_run_with_other_shields_or_another_name_keeps_the_baseline() {
        let rank = |s: &mut Studio, draft: &Draft| {
            s.change(edit(draft), false);
            let report = Arc::new(studio_analysis::analyze(draft).unwrap());
            s.ranked(s.version, report, None);
        };
        let small = |forms: &[&str]| Draft {
            types: vec![],
            bans: vec![],
            advanced: serde_json::from_value(serde_json::json!({"eligibility": {
                "or": forms.iter().map(|id| serde_json::json!({"form": id})).collect::<Vec<_>>()
            }}))
            .unwrap(),
            ..Draft::default()
        };
        let first = small(&["murkrow", "annihilape", "wigglytuff"]);
        let second = small(&["murkrow", "wigglytuff"]);
        let mut s = studio();
        rank(&mut s, &first);
        s.inspect("annihilape".into());
        rank(&mut s, &second);
        for (name, shields) in [("Copy", 1), ("Copy", 0)] {
            let next = Draft {
                name: name.into(),
                shields,
                ..second.clone()
            };
            rank(&mut s, &next);
            assert_eq!(s.baseline().unwrap().draft, first);
        }
        // The open form left the cup. The details do not change to another form.
        assert_eq!((s.selected.as_str(), s.before), ("annihilape", false));
        s.inspect_before("annihilape".into());
        s.show_match("annihilape".into(), "murkrow".into());
        assert!(s.before);
        s.inspect("murkrow".into());
        assert!(!s.before);
    }

    #[test]
    fn a_battle_rating_outside_0_to_1000_fails_the_run() {
        assert_eq!(check_ratings(&[vec![0, 500], vec![1000, 0]]), Ok(()));
        assert_eq!(
            check_ratings(&[vec![0, 1001]]),
            Err("Unexpected battle rating 1001.".into())
        );
        assert_eq!(
            check_ratings(&[vec![-1]]),
            Err("Unexpected battle rating -1.".into())
        );
    }
}
