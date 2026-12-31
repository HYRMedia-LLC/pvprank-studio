//! Runs and their results: rankings, the optimizer search, the comparison and the inspector.

use rune::Tx;
use std::sync::atomic::Ordering;
use studio_formats::Draft;
use studio_optimizer::Stop;

use super::cup::compute;
use super::*;

impl Versions {
    fn rank(&self, draft: &Draft, version: u64) -> Result<Option<Report>, String> {
        let report = studio_analysis::analyze_until(draft, || {
            self.rules.load(Ordering::Relaxed) != version
        })?;
        if let Some(report) = &report {
            check_ratings(&report.matrix)?;
        }
        Ok(report)
    }
}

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

impl Run {
    fn shield_balances(&self) -> Result<[Balance; 3], String> {
        let at = |shields| {
            if shields == self.draft.shields {
                Ok(self.report.balance)
            } else {
                studio_analysis::balance_at(&self.draft, shields)
            }
        };
        Ok([at(0)?, at(1)?, at(2)?])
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
            move || compute(|| versions.rank(&draft, version)),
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
        self.show_report(report, clock(), suggestions);
    }

    pub(super) fn show_report(
        &mut self,
        report: Arc<Report>,
        time: String,
        suggestions: Option<Arc<Search>>,
    ) {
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
        self.round = report.forecast.rounds.len().saturating_sub(1);
        // A shield comparison can still be running for this report.
        let time = if let Some(run) = self
            .run
            .as_ref()
            .filter(|r| Arc::ptr_eq(&r.report, &report))
        {
            run.time.clone()
        } else {
            self.shield_balances = None;
            self.comparing_shields = false;
            time
        };
        self.page = 0;
        self.match_page = 0;
        self.job = None;
        self.run = Some(Run {
            draft,
            report,
            time,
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

    pub(super) fn failed(&mut self, version: u64, message: String) {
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
        let (draft, options) = (self.draft(), self.search_options.clone());
        let run = self.run.clone();
        let (handle, versions) = (self.handle.clone(), self.versions.clone());
        self.live.worker_started();
        std::thread::spawn(move || {
            let live = || versions.search.load(Ordering::Relaxed) == version;
            let result = compute(|| {
                if !live() {
                    return Ok(None);
                }
                search(&draft, &options, run, |progress| {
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
                .map(Some)
            });
            let live = live();
            handle.update(move |s: &mut Studio, tx| {
                s.live.worker_ended();
                if !live {
                    return;
                }
                match result {
                    Ok(Some((report, search))) => s.searched(version, &draft, report, search),
                    Ok(None) => {}
                    Err(e) => s.failed(version, e),
                }
                // The Stop search button had the focus, and it goes away.
                if s.job.is_none() && tx.focus_within("stop-search") {
                    let next = match s.tab {
                        Tab::Balance => "test-balance",
                        _ if s.suggestions.is_some() => "search-outcome",
                        _ => "optimize",
                    };
                    tx.focus(next, tx.focus_visible());
                }
            });
        });
    }

    /// Takes the result of the search that started with `draft`.
    fn searched(&mut self, version: u64, draft: &Draft, report: Arc<Report>, search: Search) {
        // Another team rule can make a legal team possible.
        let old = search.stop == Stop::NoRoster && self.editor.draft.advanced != draft.advanced;
        self.ranked(version, report, (!old).then(|| Arc::new(search)));
    }

    pub fn stop_search(&mut self) {
        if self.job == Some(Job::Optimize) && !self.stopping {
            self.stopping = true;
            self.versions
                .stop_search
                .store(self.version, Ordering::Relaxed);
        }
    }

    /// Takes `options` for the next search. Results of other options go.
    pub fn set_search_options(&mut self, options: Options) {
        if self.search_options != options {
            self.search_options = options;
            self.suggestions = None;
        }
    }

    pub fn never_ban_typed(&mut self) {
        self.never_ban_error.clear();
    }

    /// Adds the names in the field to the Pokémon that the search never bans.
    pub fn add_never_ban(&mut self) {
        match studio_optimizer::forms_to_keep(&self.never_ban.text) {
            Ok(ids) => {
                let mut options = self.search_options.clone();
                for id in ids {
                    if !options.never_ban.contains(&id) {
                        options.never_ban.push(id);
                    }
                }
                self.set_search_options(options);
                set_text(&mut self.never_ban, "");
            }
            Err(e) => self.never_ban_error = e,
        }
    }

    /// Calculates the balance of the current run at each shield count.
    pub fn compare_shields(&mut self) {
        let Some(run) = self.run.clone().filter(|_| !self.comparing_shields) else {
            return;
        };
        self.comparing_shields = true;
        let report = run.report.clone();
        self.spawn(
            move || compute(|| run.shield_balances()),
            move |s, balances, _| {
                let current = |run: &Run| Arc::ptr_eq(&run.report, &report);
                if !s.run.as_ref().is_some_and(current) {
                    return;
                }
                s.comparing_shields = false;
                match balances {
                    Ok(balances) => s.shield_balances = Some(balances),
                    Err(e) => s.error = format!("The shield comparison failed. {e}"),
                }
            },
        );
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
        // The search does not use the name and the team rules. They can be newer than the search.
        let draft = trial.draft.clone().with_team_rules(&self.draft());
        self.change(edit(&draft), false);
        self.tab = Tab::Balance;
        self.show_all_forms();
        self.applied_trial = Some(AppliedTrial {
            edits: trial.edits,
            forms: trial.forms,
            original_forms: search.original_forms,
            retained_species: trial.retained_species,
            species: trial.species,
            original_species: search.original_species,
        });
        self.rank(draft);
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

    /// Shows form `id` with the battles that it loses.
    pub fn show_losses(&mut self, id: String) {
        self.inspect(id);
        self.match_filter = MatchFilter::Losses;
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

fn search(
    draft: &Draft,
    options: &Options,
    run: Option<Run>,
    keep_going: impl FnMut(Progress) -> bool,
) -> Result<(Arc<Report>, Search), String> {
    let report = match run.filter(|r| r.draft == *draft) {
        Some(run) => run.report,
        None => Arc::new(studio_analysis::analyze(draft)?),
    };
    let search = studio_optimizer::optimize_from_report(draft, options, &report, keep_going)?;
    check_ratings(&report.matrix)?;
    Ok((report, search))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::tests::studio;

    fn small_cup() -> Draft {
        Draft {
            types: vec![],
            advanced: serde_json::from_value(serde_json::json!({"eligibility": {"or": [
                {"form": "poliwag"}, {"form": "pikachu_5th_anniversary"}, {"form": "vulpix"},
                {"form": "lokix"}, {"form": "raticate_shadow"}, {"form": "bibarel_shadow"},
                {"form": "swampert"}
            ]}}))
            .unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn a_search_reuses_only_the_report_of_the_same_draft() {
        let draft = small_cup();
        let options = Options::default();
        let mut s = studio();
        s.change(edit(&draft), false);
        let run_search = |run, proceed| {
            let mut events = vec![];
            let (report, found) = search(&draft, &options, run, |progress| {
                events.push(progress);
                proceed
            })
            .unwrap();
            let evidence = serde_json::to_value((&found, events)).unwrap();
            (report, found, evidence)
        };
        for (proceed, stop) in [(true, Stop::TargetsMet), (false, Stop::Stopped)] {
            let (report, fresh, expected) = run_search(None, proceed);
            assert_eq!(fresh.stop, stop);
            s.ranked(s.version, report.clone(), None);
            assert!(!s.comparing_shields);
            assert_ne!(s.run.as_ref().unwrap().time, "original");
            s.run.as_mut().unwrap().time = "original".into();
            s.comparing_shields = true;
            let (same, reused, actual) = run_search(s.run.clone(), proceed);
            assert!(Arc::ptr_eq(&same, &report));
            assert_eq!(actual, expected);
            s.searched(s.version, &draft, same, reused);
            assert!(s.comparing_shields);
            assert_eq!(s.run.as_ref().unwrap().time, "original");
        }

        let mut renamed = draft.clone();
        renamed.name.push_str(" copy");
        for edited in [
            renamed,
            Draft {
                shields: 0,
                ..draft
            },
        ] {
            let (new, _) = search(&edited, &options, s.run.clone(), |_| true).unwrap();
            assert!(!Arc::ptr_eq(&new, &s.run.as_ref().unwrap().report));
            assert_eq!(
                new.matrix,
                studio_analysis::analyze(&edited).unwrap().matrix
            );
        }
    }

    #[test]
    fn an_exact_match_still_checks_the_draft_before_an_early_result() {
        let options = Options::default();
        let (_, first) = search(&small_cup(), &options, None, |_| true).unwrap();
        let mut draft = first.trials[0].draft.clone();
        let mut s = studio();
        let impossible = serde_json::from_str(r#"{"budget":5,"floor":1}"#).unwrap();
        for (roster, stop) in [(None, Stop::TargetsMet), (Some(impossible), Stop::NoRoster)] {
            draft.advanced.as_mut().unwrap().roster = roster;
            let (report, fresh) = search(&draft, &options, None, |_| unreachable!()).unwrap();
            assert_eq!(fresh.stop, stop);
            s.change(edit(&draft), false);
            s.ranked(s.version, report, None);
            let (_, reused) = search(&draft, &options, s.run.clone(), |_| unreachable!()).unwrap();
            assert_eq!(
                serde_json::to_value(fresh).unwrap(),
                serde_json::to_value(reused).unwrap()
            );
        }

        // A ranking can finish after the designer clears the name.
        let report = s.run.as_ref().unwrap().report.clone();
        draft.name.clear();
        s.change(edit(&draft), false);
        s.ranked(s.version, report, None);
        assert_eq!(s.run.as_ref().unwrap().draft, draft);
        for run in [None, s.run] {
            assert_eq!(
                search(&draft, &options, run, |_| unreachable!()).unwrap_err(),
                "Enter a cup name."
            );
        }
    }

    #[test]
    fn a_search_without_a_recommendation_keeps_the_current_rules_on_the_screen() {
        let draft = small_cup();
        let (report, search) =
            studio_optimizer::optimize_with_report(&draft, &Options::default()).unwrap();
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
            // The search does not use a budget. A new limit can make each result illegal.
            s.edit_team(|rules| rules.budget = Some(100.0.try_into().unwrap()));
            assert!(s.suggestions.is_some());
            s.open_team_item(Some(super::super::TeamItem::Limit(0)));
            s.add_team_choices(&[studio_formats::Filter::Type("water".into())]);
            assert!(s.suggestions.is_none() && s.run.is_some());
        }
    }

    #[test]
    fn a_late_message_about_the_team_does_not_describe_new_rules() {
        let start = studio_formats::Draft {
            advanced: serde_json::from_value(
                serde_json::json!({"roster": {"budget": 5, "floor": 1}}),
            )
            .unwrap(),
            ..Default::default()
        };
        let (report, search) =
            studio_optimizer::optimize_with_report(&start, &Options::default()).unwrap();
        assert_eq!(search.stop, Stop::NoRoster);
        let report = Arc::new(report);
        for edited in [false, true] {
            let mut s = studio();
            s.open_format(start.clone(), None);
            s.job = None;
            s.optimize();
            let version = s.version;
            if edited {
                s.edit_team(|rules| rules.budget = None);
            }
            // The edit changes no result, so the search does not end.
            assert_eq!((s.version, s.job), (version, Some(Job::Optimize)));
            s.searched(version, &start, report.clone(), search.clone());
            assert!(s.job.is_none() && s.run.is_some());
            assert_eq!(s.suggestions.is_none(), edited);
        }
    }

    #[test]
    fn names_that_the_search_must_keep_stay_until_the_designer_corrects_them() {
        let mut s = studio();
        set_text(&mut s.never_ban, "Lugia, Garchmop");
        s.add_never_ban();
        assert!(s.never_ban_error.contains("Garchomp"));
        assert!(s.search_options.never_ban.is_empty());
        set_text(&mut s.never_ban, "Lugia, Garchomp, lugia");
        s.never_ban_typed();
        s.add_never_ban();
        assert_eq!(s.search_options.never_ban, ["lugia", "garchomp"]);
        assert!(s.never_ban.text.is_empty() && s.never_ban_error.is_empty());
        // A protected name of one cup does not limit the search of the next cup.
        s.open_format(Draft::default(), None);
        assert_eq!(s.search_options, Options::default());
    }

    #[test]
    fn a_rule_edit_discards_the_old_job_and_only_the_replacement_can_finish() {
        let mut s = studio();
        let mut draft = Draft::default();
        s.change(edit(&draft), false);
        let old = s.version;
        s.job = Some(Job::Analyze);
        let late = s.versions.rank(&draft, old).unwrap().unwrap();

        draft.shields = 0;
        s.change(edit(&draft), false);
        assert!(s.job.is_none());
        assert!(s.versions.rank(&draft, old).unwrap().is_none());
        s.job = Some(Job::Analyze);
        s.ranked(old, Arc::new(late), None);
        s.failed(old, "late error".into());
        assert_eq!(s.job, Some(Job::Analyze));
        assert!(s.error.is_empty() && s.run.is_none());

        let report = s.versions.rank(&draft, s.version).unwrap().unwrap();
        s.ranked(s.version, Arc::new(report), None);
        assert!(s.job.is_none());
        assert_eq!(s.run.unwrap().draft, draft);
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

    #[test]
    fn each_run_gives_the_same_three_balances_as_a_full_shield_comparison() {
        let mut draft: Draft =
            serde_json::from_str(include_str!("../../../../examples/charm.json")).unwrap();
        let expected = studio_analysis::shield_balances(&draft).unwrap();
        for shields in 0..=2 {
            draft.shields = shields;
            let run = Run {
                report: Arc::new(studio_analysis::analyze(&draft).unwrap()),
                draft: draft.clone(),
                time: String::new(),
            };
            assert_eq!(
                serde_json::to_value(run.shield_balances().unwrap()).unwrap(),
                serde_json::to_value(expected).unwrap(),
                "{shields} shields"
            );
        }
    }
}
