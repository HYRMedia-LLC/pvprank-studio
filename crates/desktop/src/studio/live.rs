//! Live game data: Studio follows the data of PvPRank while it runs.
//!
//! A download waits until no worker runs. Each worker counts until the window has its result, so a
//! worker never reads two versions of the data, and no result of old data arrives after an install.

use std::cell::Cell;
use std::time::Duration;
use studio_formats::{Data, RankCheck, data};

use super::*;

/// The time between two checks. A check without new data is seven small requests.
const INTERVAL: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Live {
    pub checking: bool,
    /// The workers whose results the window does not have yet.
    workers: Cell<usize>,
    /// Valid data that waits for the workers to end.
    waiting: Option<Data>,
    /// The local date and time of the last good check.
    pub checked: Option<String>,
    /// Why the last check failed.
    pub error: String,
    /// Why Studio could not keep the last download on this device.
    pub keep_error: String,
    warning_dismissed: bool,
}

impl Live {
    pub(super) fn worker_started(&self) {
        self.workers.set(self.workers.get() + 1);
    }

    pub(super) fn worker_ended(&self) {
        self.workers.set(self.workers.get().saturating_sub(1));
    }

    /// New data is on this device, and it waits for the current work.
    pub fn waits(&self) -> bool {
        self.waiting.is_some()
    }
}

/// The day of a UTC timestamp, such as "24 December 2026".
pub fn day(timestamp: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let date = timestamp.split([' ', 'T']).next().unwrap_or_default();
    let parts: Vec<usize> = date.split('-').filter_map(|p| p.parse().ok()).collect();
    match parts[..] {
        [year, month @ 1..=12, day] => format!("{day} {} {year}", MONTHS[month - 1]),
        _ => timestamp.into(),
    }
}

/// The local date and time, such as "24 December 2026, 14:02".
fn local_time() -> String {
    let since = rune::time::system_now().duration_since(rune::time::UNIX_EPOCH);
    let now = rune::time::LocalTime::at(since.map_or(0, |d| d.as_millis() as i64));
    let date = day(&format!("{}-{}-{}", now.year, now.month, now.day));
    format!("{date}, {:02}:{:02}", now.hour, now.minute)
}

/// Whether the check of the ranks says that this engine does not give PvPRank's list.
fn ranks_differ(ranks: Option<&RankCheck>) -> bool {
    ranks.is_some_and(|r| !r.same && r.engine == studio_analysis::ENGINE)
}

/// What the designer must know when PvPoke has battle rules that this Studio does not have.
pub fn rank_warning() -> Option<&'static str> {
    ranks_differ(data().ranks.as_ref()).then_some(
        "PvPoke changed the battle rules. Ranks can be different from PvPRank. Install the newest Studio.",
    )
}

/// Whether `new` can change a result. The check of the ranks alone cannot.
fn changes_results(old: &Data, new: &Data) -> bool {
    old.sha256 != new.sha256
        || old.leagues != new.leagues
        || old.official_cups != new.official_cups
        || old.bundle().files != new.bundle().files
}

impl Studio {
    /// Checks at the start, then after each interval.
    pub(super) fn follow_pvprank(&self) {
        let handle = self.handle.clone();
        std::thread::spawn(move || {
            loop {
                handle.update(|s: &mut Studio, _| s.check_data());
                std::thread::sleep(INTERVAL);
            }
        });
    }

    /// Asks PvPRank for newer data. One check runs at a time, and none while a download waits.
    pub fn check_data(&mut self) {
        if self.live.checking || self.live.waits() {
            return;
        }
        self.live.checking = true;
        let handle = self.handle.clone();
        let keep_again = !self.live.keep_error.is_empty();
        // Not `spawn`: the check must not hold back an install, and no install can occur before
        // it ends.
        std::thread::spawn(move || {
            let found = caught(|| studio_exchange::refresh(data()));
            let kept = match &found {
                Ok(Some(new)) => caught(|| studio_library::keep_data(new)),
                Ok(None) if keep_again => caught(|| studio_library::keep_data(data())),
                _ => Ok(()),
            };
            handle.update(move |s: &mut Studio, _| s.data_checked(found, kept));
        });
    }

    /// The end of a check. A failed check keeps the data in use.
    fn data_checked(&mut self, found: Result<Option<Data>, String>, kept: Result<(), String>) {
        self.live.checking = false;
        match found {
            Ok(new) => {
                self.live.checked = Some(local_time());
                self.live.error.clear();
                self.live.keep_error = kept.err().unwrap_or_default();
                if new.is_some() {
                    self.live.waiting = new;
                }
            }
            Err(e) => self.live.error = e,
        }
    }

    /// Installs the data that waits, when no worker runs. `poll` calls this before it starts
    /// other workers, so they read the new data.
    pub(super) fn follow_data(&mut self) -> bool {
        // The next poll starts the worker of a search.
        if self.live.workers.get() > 0 || self.job == Some(Job::Optimize) {
            return false;
        }
        let Some(new) = self.live.waiting.take() else {
            return false;
        };
        let changed = changes_results(data(), &new);
        studio_formats::install(new);
        self.live.warning_dismissed = false;
        if changed {
            self.data_replaced();
        }
        true
    }

    /// Removes what the old data gave, and ranks the open cup again. The rules, their undo
    /// history and the saved revision stay.
    fn data_replaced(&mut self) {
        self.load_pokemon();
        self.browse_community();
        self.condition_counts = None;
        self.counting = None;
        self.team.forget_surveys();
        self.forget_review();
        self.go_search = None;
        self.result = None;
        if self.screen == Screen::Setup {
            self.choose_setup(self.setup.clone());
        }
        self.count_preview();
        if !self.has_cup {
            return;
        }
        self.drop_results();
        self.run = None;
        self.previous = None;
        self.pinned = None;
        self.shield_balances = None;
        self.comparing_shields = false;
        self.error.clear();
        let p = &mut self.publication;
        p.proposal = None;
        p.blocked = None;
        p.confirming = false;
        self.review_changed();
        self.rank(self.draft());
        if self.tab == Tab::Publish && !self.publication.busy {
            self.ask_proposal();
        }
    }

    /// The warning about other battle rules, until the designer dismisses it.
    pub fn workspace_warning(&self) -> Option<&'static str> {
        rank_warning().filter(|_| !self.live.warning_dismissed)
    }

    pub fn dismiss_warning(&mut self) {
        self.live.warning_dismissed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::studio;
    use super::*;

    /// A download with the data in use and another check of the ranks, so that the install does
    /// not change the results of other tests in this process.
    fn download() -> Data {
        let mut bundle = data().bundle();
        bundle.ranks = Some(RankCheck {
            engine: "another engine".into(),
            same: false,
        });
        Data::new(bundle).unwrap()
    }

    /// A Studio with an open cup, an unsaved edit and a completed run.
    fn with_cup() -> Studio {
        let mut s = studio();
        s.open_format(Draft::default(), None);
        let edited = Draft {
            bans: vec![],
            ..Draft::default()
        };
        s.change(edit(&edited), false);
        let report = Arc::new(studio_analysis::analyze(&edited).unwrap());
        s.ranked(s.version, report, None);
        s.live.workers.set(0);
        s
    }

    #[test]
    fn a_download_waits_for_each_worker_and_then_applies() {
        let mut s = with_cup();
        s.spawn(|| Ok(()), |_, _, _| {});
        s.spawn(|| Ok(()), |_, _, _| {});
        s.data_checked(Ok(Some(download())), Ok(()));
        for _ in 0..2 {
            assert!(!s.follow_data() && s.live.waits());
            // No other check starts while a download waits.
            s.check_data();
            assert!(!s.live.checking);
            s.live.worker_ended();
        }
        // The optimizer has no worker until the next poll.
        s.job = Some(Job::Optimize);
        assert!(!s.follow_data());
        s.job = None;
        let run = s.run.clone().unwrap();
        assert!(s.follow_data() && !s.live.waits());
        // Only the check of the ranks changed, so the run stays.
        assert!(Arc::ptr_eq(&s.run.as_ref().unwrap().report, &run.report));
        assert_eq!(s.job, None);
        assert!(!s.follow_data());
    }

    #[test]
    fn a_running_search_counts_as_a_worker_until_it_ends() {
        let mut s = with_cup();
        s.optimize();
        s.start_search(Some(s.version));
        assert_eq!(s.live.workers.get(), 1);
        s.drop_results();
        s.start_search(None);
        // The thread can still read the data.
        s.data_checked(Ok(Some(download())), Ok(()));
        assert!(!s.follow_data() && s.live.waits());
    }

    #[test]
    fn new_data_replaces_the_results_and_keeps_the_rules() {
        let mut s = with_cup();
        s.previous = s.run.clone();
        s.pinned = s.run.clone();
        let (draft, steps, version) = (s.draft(), s.past.len(), s.version);
        s.condition_counts = Some(Counts {
            now: 1,
            all: 1,
            without: vec![],
            pressed: vec![],
            key: (version, None),
        });
        s.counting = Some((version, None));
        s.notice = "Studio restored your unsaved changes.".into();
        s.data_replaced();
        assert!(s.run.is_none() && s.baseline().is_none());
        assert!(s.condition_counts.is_none() && s.counting.is_none());
        assert!(s.version > version);
        assert_eq!(s.job, Some(Job::Analyze));
        assert_eq!((s.draft(), s.past.len()), (draft.clone(), steps));
        assert!(s.unsaved_changes());
        assert_eq!(s.notice, "Studio restored your unsaved changes.");
        let report = Arc::new(studio_analysis::analyze(&draft).unwrap());
        s.ranked(s.version, report, None);
        // The first run with new data has no baseline of old data.
        assert!(s.baseline().is_none());
        s.undo();
        assert_eq!(s.draft(), Draft::default());
    }

    #[test]
    fn new_data_requires_a_new_review_before_publication() {
        let mut s = with_cup();
        let draft = s.draft();
        s.saved = Some(Saved {
            id: "1".into(),
            draft: draft.clone(),
        });
        let p = &mut s.publication;
        p.staged = Some("1".into());
        p.remote = Remote::Review {
            account: "Editor".into(),
            format_id: "fmt_test".into(),
            set_id: "set_test".into(),
            snapshot: "fixture".into(),
            eligible: vec![],
            rankings: vec![],
        };
        s.data_replaced();
        // The new ranking and the new rule check make the revision ready again.
        let report = Arc::new(studio_analysis::analyze(&draft).unwrap());
        s.ranked(s.version, report, None);
        s.publication.asking = Some(s.version);
        let proposal = Proposal {
            changes: false,
            draft,
            notes: vec![],
            added: vec![],
            slug: None,
        };
        s.proposed(s.version, Ok(Ok(proposal)));
        assert!(s.ready_to_publish());
        s.confirm_publish(true);
        s.remote_action(PublishAction::Publish);
        assert!(!s.publication.busy);
        // The status of the same private format gives the new review.
        assert!(matches!(
            &s.publication.remote,
            Remote::Draft { account, format_id, .. }
                if account == "Editor" && format_id == "fmt_test"
        ));
        s.remote_action(PublishAction::Status);
        assert!(s.publication.busy);
        assert_eq!(s.publication.staged.as_deref(), Some("1"));
    }

    #[test]
    fn rules_that_the_new_data_refuses_stay_open_with_the_error() {
        let mut s = with_cup();
        let draft = s.draft();
        s.data_replaced();
        s.failed(s.version, "Unknown form 'missingno'.".into());
        assert_eq!(s.error, "Analysis failed. Unknown form 'missingno'.");
        assert!(s.draft() == draft && s.run.is_none());
    }

    #[test]
    fn without_a_cup_new_data_gives_no_ranking() {
        let mut s = studio();
        s.data_replaced();
        assert_eq!(s.job, None);
    }

    #[test]
    fn a_failed_check_is_quiet_and_the_next_good_check_clears_it() {
        let mut s = with_cup();
        s.live.checking = true;
        s.data_checked(Err("no route".into()), Ok(()));
        assert!(!s.live.checking && s.live.checked.is_none());
        assert_eq!(s.live.error, "no route");
        assert!(s.error.is_empty() && s.notice.is_empty());
        s.data_checked(Ok(None), Ok(()));
        assert!(s.live.error.is_empty() && s.live.checked.is_some());
    }

    #[test]
    fn only_a_failed_check_of_this_engine_gives_the_warning() {
        let check = |engine: &str, same| RankCheck {
            engine: engine.into(),
            same,
        };
        assert!(ranks_differ(Some(&check(studio_analysis::ENGINE, false))));
        assert!(!ranks_differ(Some(&check(studio_analysis::ENGINE, true))));
        assert!(!ranks_differ(Some(&check("another engine", false))));
        assert!(!ranks_differ(None));
    }

    #[test]
    fn a_day_reads_as_words() {
        assert_eq!(day("2026-12-04 21:54:36"), "4 December 2026");
        assert_eq!(day("unknown"), "unknown");
    }
}
