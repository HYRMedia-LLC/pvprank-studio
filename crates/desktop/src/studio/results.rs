//! Runs and their results: rankings, the optimizer search, the comparison and the inspector.

use rune::Tx;
use std::sync::atomic::{AtomicU64, Ordering};
use studio_formats::Draft;

use super::cup::compute;
use super::*;

/// The version whose search must stop.
static STOP_SEARCH: AtomicU64 = AtomicU64::new(0);
/// The version whose search runs, or 0.
static SEARCH: AtomicU64 = AtomicU64::new(0);

impl Studio {
    /// Ranks `draft` for the current version.
    pub fn rank(&mut self, draft: Draft) {
        self.job = Some(Job::Analyze);
        let version = self.version;
        self.spawn(
            move || compute(|| studio_analysis::analyze(&draft)),
            move |s, report, _| match report {
                Ok(report) => s.ranked(version, Arc::new(report), None),
                Err(e) => s.failed(version, e),
            },
        );
    }

    pub fn run_rankings(&mut self) {
        if self.job.is_none() {
            self.version += 1;
            self.error.clear();
            self.rank(self.draft());
        }
    }

    /// A completed run of `version`: it becomes the current run, and the run before it the
    /// previous one.
    fn ranked(&mut self, version: u64, report: Arc<Report>, suggestions: Option<Arc<Search>>) {
        if self.version != version {
            return;
        }
        let draft = self.draft();
        let previous = self.previous_run(&draft);
        let selected = report
            .rows
            .iter()
            .find(|row| row.id == self.selected)
            .or(report.rows.first())
            .map(|row| row.id.clone())
            .unwrap_or_default();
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
            time: studio_library::clock(),
        });
        self.previous = previous;
        self.selected = selected;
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
        self.version += 1;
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
        SEARCH.store(version.unwrap_or(0), Ordering::Relaxed);
        let Some(version) = version else { return };
        let draft = self.draft();
        let handle = self.handle.clone();
        std::thread::spawn(move || {
            let live = || SEARCH.load(Ordering::Relaxed) == version;
            let result = compute(|| {
                if !live() {
                    return Ok(None);
                }
                studio_optimizer::optimize_until(&draft, |progress| {
                    if !live() || STOP_SEARCH.load(Ordering::Relaxed) == version {
                        return false;
                    }
                    handle.update(move |s: &mut Studio, _| {
                        if s.version == version && s.job == Some(Job::Optimize) {
                            s.progress = Some(progress);
                        }
                    });
                    true
                })
                .map(Some)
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
            STOP_SEARCH.store(self.version, Ordering::Relaxed);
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
        set_text(&mut self.search, "");
        self.applied_trial = Some(AppliedTrial {
            edits: trial.edits,
            retained_species: trial.retained_species,
            species: trial.species,
            original_species: search.original_species,
        });
        self.rank(trial.draft.clone());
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
            self.publication.busy = true;
            self.publication.error.clear();
            self.ask_proposal();
        }
    }

    /// Mod+F: the rankings search.
    pub fn find(&mut self, tx: &mut Tx) {
        self.tab = Tab::Rankings;
        tx.focus("search", false);
    }

    /// Shows the details of form `id`.
    pub fn inspect(&mut self, id: String) {
        self.details = true;
        self.selected = id;
        self.opponent.clear();
        self.match_page = 0;
        set_text(&mut self.opponent_search, "");
        self.match_filter = MatchFilter::All;
        self.inspector.open = true;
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
