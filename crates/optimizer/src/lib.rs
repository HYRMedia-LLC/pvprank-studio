use serde::Serialize;
use std::{
    cmp::Ordering,
    collections::HashSet,
    panic,
    sync::atomic::{AtomicUsize, Ordering as AtomicOrdering},
    thread,
};
use studio_analysis::{Balance, Report, analyze, evaluate};
use studio_formats::{Draft, eligible, snapshot};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub id: String,
    pub action: String,
    pub draft: Draft,
    pub edits: usize,
    pub balance: Balance,
    pub retained_species: usize,
    pub species: usize,
    pub hard_pairs: usize,
    pub pairs: usize,
    pub pressure: f64,
    pub cycle_exposure: Option<f64>,
    pub improves_all: bool,
}

fn outside_counter(
    draft: &Draft,
    field: &HashSet<&str>,
    threat: &str,
) -> Result<Option<(String, String, String)>, String> {
    if draft.types.is_empty() {
        return Ok(None);
    }
    let mut open = draft.clone();
    open.types.clear();
    // Keep the exceptions that admitted the target. The field check below
    // removes all existing members from the outside candidates.
    let outside: Vec<_> = eligible(&open)?
        .into_iter()
        .filter(|id| !field.contains(id.as_str()))
        .collect();
    if outside.is_empty() {
        return Ok(None);
    }
    let step = outside.len().div_ceil(48);
    let mut pool: Vec<_> = outside.into_iter().step_by(step).collect();
    pool.push(threat.to_owned());
    let probe = evaluate(&open, Some(pool))?;
    let target = probe
        .rows
        .iter()
        .position(|r| r.id == threat)
        .ok_or("Missing target in counter search.")?;
    let best = probe
        .rows
        .iter()
        .enumerate()
        .filter(|(i, _)| probe.matrix[*i][target] > probe.matrix[target][*i])
        .max_by_key(|(i, _)| probe.matrix[*i][target]);
    Ok(best.and_then(|(_, r)| {
        r.types
            .first()
            .map(|ty| (r.id.clone(), r.name.clone(), ty.clone()))
    }))
}

// A saved alternative only needs the threats used to generate its next edits.
// The battle matrix can be released as soon as a field has been assessed.
struct Choices {
    leader: String,
    bans: Vec<(String, String)>,
}

impl Choices {
    fn from_report(draft: &Draft, report: &Report) -> Self {
        Self {
            leader: report.threats[0].id.clone(),
            bans: report
                .threats
                .iter()
                .filter(|t| !draft.is_exception(&t.id))
                .take(2)
                .map(|t| {
                    let name = report
                        .rows
                        .iter()
                        .find(|r| r.id == t.id)
                        .map_or(&t.id, |r| &r.name);
                    (t.id.clone(), name.clone())
                })
                .collect(),
        }
    }
}

fn candidates(draft: &Draft, choices: &Choices) -> Result<Vec<(String, String, Draft)>, String> {
    let mut edits = vec![];
    let ids = eligible(draft)?;
    let field: HashSet<_> = ids.iter().map(String::as_str).collect();
    for (id, name) in &choices.bans {
        let mut trial = draft.clone();
        trial.bans.push(id.clone());
        let shadow = format!("{id}_shadow");
        let note = if field.contains(shadow.as_str()) && !draft.is_exception(&shadow) {
            " and its Shadow form"
        } else {
            ""
        };
        edits.push((format!("ban-{id}"), format!("Ban {name}{note}"), trial));
    }
    if let Some(ban) = draft.bans.first() {
        let mut trial = draft.clone();
        trial.bans.remove(0);
        edits.push(("unban".into(), format!("Remove the {ban} ban"), trial));
    }
    for (id, label, flag) in [
        ("shadows", "Shadows", draft.shadows),
        ("megas", "Megas", draft.megas),
    ] {
        let mut trial = draft.clone();
        if id == "shadows" {
            trial.shadows = !flag;
        } else {
            trial.megas = !flag;
        }
        let verb = if flag { "Ban" } else { "Allow" };
        edits.push((id.into(), format!("{verb} {label}"), trial));
    }
    if draft.types.len() > 1 {
        let mut trial = draft.clone();
        let ty = trial.types.remove(0);
        edits.push((
            "remove-type".into(),
            format!("Remove {ty} from allowed types"),
            trial,
        ));
    }
    if let Some((id, name, ty)) = outside_counter(draft, &field, &choices.leader)? {
        let mut trial = draft.clone();
        trial.exceptions.push(id);
        edits.push((
            "exception".into(),
            format!("Admit {name} by exception"),
            trial,
        ));
        let mut trial = draft.clone();
        trial.types.push(ty.clone());
        edits.push(("add-type".into(), format!("Allow the {ty} type"), trial));
    }
    Ok(edits)
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Stop {
    TargetsMet,
    MissingExposure,
    NoImprovement,
    SearchLimit,
    Stopped,
}

#[derive(Debug, Serialize)]
pub struct Progress {
    pub remaining: usize,
    pub backtracks: usize,
    pub tested: usize,
    pub edits: usize,
    pub balance: Balance,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    pub backtrack_limit: usize,
    pub backtracks: usize,
    pub stop: Stop,
    pub original_species: usize,
    pub improved: bool,
    pub trials: Vec<Trial>,
}

// A gap of 0.1 means the measurement exceeds its own goal by 10%.
// A value below its goal cannot offset a shortfall on another measure.
fn gaps(balance: &Balance) -> Option<(f64, f64)> {
    let mut worst = 0.0_f64;
    let mut total = 0.0;
    for target in [balance.hard_pairs, balance.pressure, balance.cycle_exposure] {
        let gap = (target.value? / target.good - 1.0).max(0.0);
        worst = worst.max(gap);
        total += gap;
    }
    Some((total, worst))
}

fn compare_gaps(a: &Balance, b: &Balance) -> Ordering {
    match (gaps(a), gaps(b)) {
        (Some((total_a, worst_a)), Some((total_b, worst_b))) => total_a
            .total_cmp(&total_b)
            .then_with(|| worst_a.total_cmp(&worst_b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare(a: &Trial, b: &Trial) -> Ordering {
    compare_gaps(&a.balance, &b.balance)
        .then_with(|| b.retained_species.cmp(&a.retained_species))
        .then_with(|| a.edits.cmp(&b.edits))
        .then_with(|| a.id.cmp(&b.id))
}

fn species(report: &Report) -> Result<HashSet<i32>, String> {
    let gm = snapshot()?;
    report
        .rows
        .iter()
        .map(|row| {
            gm.pokemon_by_id(&row.id)
                .map(|form| form.dex)
                .ok_or_else(|| format!("Unknown ranked form {}.", row.id))
        })
        .collect()
}

fn edit_count(start: &Draft, end: &Draft) -> usize {
    let changes = |a: &[String], b: &[String]| {
        a.iter().filter(|id| !b.contains(id)).count()
            + b.iter().filter(|id| !a.contains(id)).count()
    };
    changes(&start.types, &end.types)
        + changes(&start.bans, &end.bans)
        + changes(&start.exceptions, &end.exceptions)
        + usize::from(start.shadows != end.shadows)
        + usize::from(start.megas != end.megas)
}

// Limit unsuccessful exploration after a stall, never the number of edits.
const BACKTRACK_TESTS: usize = 32;

struct Branch {
    index: usize,
    choices: Choices,
}

#[derive(Default)]
struct Frontier {
    pending: Vec<Branch>,
    expanded: HashSet<(Vec<String>, bool, bool)>,
}

impl Frontier {
    fn profile(draft: &Draft) -> (Vec<String>, bool, bool) {
        let mut types = draft.types.clone();
        types.sort();
        (types, draft.shadows, draft.megas)
    }

    fn next(
        &mut self,
        mut children: Vec<Branch>,
        search: &mut Search,
        improved: Option<usize>,
    ) -> Option<Branch> {
        // Follow a new best immediately. Otherwise return to an earlier
        // fork, even if the alternative was worse on its first test.
        let next = if let Some(i) = children
            .iter()
            .position(|branch| Some(branch.index) == improved)
        {
            children.swap_remove(i)
        } else {
            if self.pending.is_empty() {
                self.pending.append(&mut children);
            }
            let (i, _) = self.pending.iter().enumerate().min_by(|(_, a), (_, b)| {
                let (a, b) = (&search.trials[a.index], &search.trials[b.index]);
                self.expanded
                    .contains(&Self::profile(&a.draft))
                    .cmp(&self.expanded.contains(&Self::profile(&b.draft)))
                    .then_with(|| compare(a, b))
            })?;
            search.backtracks += 1;
            self.pending.swap_remove(i)
        };
        self.pending.extend(children);
        Some(next)
    }
}

pub fn optimize_with_report(draft: &Draft) -> Result<(Report, Search), String> {
    optimize_until(draft, |_| true)
}

/// Rank the drafts of one step at the same time. Return the reports in input
/// order, so the search reads them in the same sequence as a serial run.
fn analyze_each<'a>(drafts: impl Iterator<Item = &'a Draft>) -> Vec<Result<Report, String>> {
    let drafts: Vec<_> = drafts.collect();
    let count = drafts.len();
    let workers = thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
        .min(count);
    if workers == 0 {
        return Vec::new();
    }
    let next = AtomicUsize::new(0);
    let ranked = thread::scope(|scope| {
        let runs: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let i = next.fetch_add(1, AtomicOrdering::Relaxed);
                        if i >= count {
                            break;
                        }
                        local.push((i, analyze(drafts[i])));
                    }
                    local
                })
            })
            .collect();
        runs.into_iter()
            .flat_map(|run| run.join().unwrap_or_else(|e| panic::resume_unwind(e)))
            .collect::<Vec<_>>()
    });
    let mut reports: Vec<Option<Result<Report, String>>> = (0..count).map(|_| None).collect();
    for (i, report) in ranked {
        reports[i] = Some(report);
    }
    reports
        .into_iter()
        .map(|report| report.expect("each draft is ranked"))
        .collect()
}

/// Rank each step in parallel, then report progress after each ranking in input
/// order. Return false to stop: finish the current step, keep completed tests up
/// to the stop, and discard the rest of that step.
pub fn optimize_until(
    draft: &Draft,
    mut keep_going: impl FnMut(Progress) -> bool,
) -> Result<(Report, Search), String> {
    let base = analyze(draft)?;
    let original = species(&base)?;
    let mut search = Search {
        backtrack_limit: BACKTRACK_TESTS,
        backtracks: 0,
        stop: Stop::NoImprovement,
        original_species: original.len(),
        improved: false,
        trials: vec![],
    };
    if gaps(&base.balance).is_none() {
        search.stop = Stop::MissingExposure;
        return Ok((base, search));
    }
    if base.balance.met == 3 {
        search.stop = Stop::TargetsMet;
        return Ok((base, search));
    }

    let progress = Progress {
        remaining: BACKTRACK_TESTS,
        backtracks: 0,
        tested: 0,
        edits: 0,
        balance: base.balance,
    };
    if !keep_going(progress) {
        search.stop = Stop::Stopped;
        return Ok((base, search));
    }

    let mut ids = eligible(draft)?;
    ids.sort();
    let mut seen = HashSet::from([ids]);
    let initial = Choices::from_report(draft, &base);
    let mut parent: Option<Branch> = None;
    let mut frontier = Frontier::default();
    let mut leader: Option<usize> = None;
    let mut without_gain = 0;

    'search: loop {
        let (rules, choices, edits) = match &parent {
            None => (draft, &initial, 1),
            Some(branch) => {
                let prior = &search.trials[branch.index];
                (&prior.draft, &branch.choices, prior.edits + 1)
            }
        };
        frontier.expanded.insert(Frontier::profile(rules));
        let mut children = vec![];
        let mut improved = None;
        let mut tests = vec![];
        // A serial search reads the earlier reports before this error.
        let mut failure = None;
        for (mut id, mut action, revised) in candidates(rules, choices)? {
            if edit_count(draft, &revised) != edits {
                continue;
            }
            let mut ids = match eligible(&revised) {
                Ok(ids) => ids,
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            };
            ids.sort();
            if ids.len() < 3 || !seen.insert(ids) {
                continue;
            }
            if let Some(branch) = &parent {
                let prior = &search.trials[branch.index];
                id = format!("{}+{id}", prior.id);
                action = format!("{} → {action}", prior.action);
            }
            tests.push((id, action, revised));
        }
        let reports = analyze_each(tests.iter().map(|(_, _, revised)| revised));
        for ((id, action, revised), report) in tests.into_iter().zip(reports) {
            let report = report?;
            let field = species(&report)?;
            let trial = Trial {
                id,
                action,
                edits,
                draft: revised,
                retained_species: original.intersection(&field).count(),
                species: field.len(),
                balance: report.balance,
                hard_pairs: report.hard_pairs,
                pairs: report.pairs,
                pressure: report.threats[0].pressure,
                cycle_exposure: report.cycle_exposure,
                improves_all: report.hard_pairs * base.pairs < base.hard_pairs * report.pairs
                    && report.threats[0].pressure < base.threats[0].pressure
                    && report
                        .cycle_exposure
                        .zip(base.cycle_exposure)
                        .is_some_and(|(now, before)| now < before),
            };
            let index = search.trials.len();
            let best = leader.map(|i| &search.trials[i]);
            let gain = compare_gaps(&trial.balance, best.map_or(&base.balance, |t| &t.balance));
            if gain.is_lt() {
                improved = Some(index);
                leader = Some(index);
                without_gain = 0;
            } else {
                if gain.is_eq() && best.is_some_and(|t| compare(&trial, t).is_lt()) {
                    if improved.is_some() {
                        improved = Some(index);
                    }
                    leader = Some(index);
                }
                if search.backtracks > 0 {
                    without_gain += 1;
                }
            }
            children.push(Branch {
                index,
                choices: Choices::from_report(&trial.draft, &report),
            });
            search.trials.push(trial);
            if report.balance.met == 3 {
                search.stop = Stop::TargetsMet;
                break 'search;
            }
            if without_gain >= BACKTRACK_TESTS {
                search.stop = Stop::SearchLimit;
                break 'search;
            }
            let best = leader.map(|i| &search.trials[i]);
            if !keep_going(Progress {
                tested: search.trials.len(),
                edits: best.map_or(0, |t| t.edits),
                balance: best.map_or(base.balance, |t| t.balance),
                backtracks: search.backtracks,
                remaining: BACKTRACK_TESTS - without_gain,
            }) {
                search.stop = Stop::Stopped;
                break 'search;
            }
        }

        if let Some(e) = failure {
            return Err(e);
        }
        parent = frontier.next(children, &mut search, improved);
        if parent.is_none() {
            break;
        }
    }
    search.trials.sort_by(compare);
    search.improved = leader.is_some();
    Ok((base, search))
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_formats::{Advanced, Filter};

    #[test]
    fn only_the_excess_above_each_goal_counts() {
        let exact = Balance::assess(0.45, 0.50, Some(0.03));
        let better = Balance::assess(0.30, 0.20, Some(0.01));
        assert_eq!(compare_gaps(&exact, &better), Ordering::Equal);
        let missing = Balance::assess(0.0, 0.0, None);
        assert!(compare_gaps(&missing, &exact).is_gt());
        for missed in [
            Balance::assess(0.495, 0.0, Some(0.0)),
            Balance::assess(0.0, 0.55, Some(0.0)),
            Balance::assess(0.0, 0.0, Some(0.033)),
        ] {
            let (total, _) = gaps(&missed).unwrap();
            assert!((total - 0.1).abs() < 1e-12);
        }
    }

    fn small_field(ids: &[&str]) -> Draft {
        Draft {
            types: vec![],
            advanced: Some(Advanced {
                eligibility: Some(Filter::Or(
                    ids.iter().map(|id| Filter::Form((*id).into())).collect(),
                )),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn parallel_reports_keep_the_serial_order_and_error_position() {
        let workers = thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1);
        let mut drafts = vec![
            small_field(&["murkrow_shadow", "annihilape_shadow", "greninja_shadow"]),
            small_field(&["murkrow"]),
            small_field(&["drapion", "guzzlord", "bulbasaur", "wigglytuff"]),
        ];
        let extra = [
            ["hariyama", "latios", "hitmonlee"],
            ["spiritomb", "swoobat", "primeape"],
            ["malamar", "morgrem", "obstagoon"],
            ["medicham", "pangoro", "hitmontop"],
        ];
        while drafts.len() <= workers {
            drafts.push(small_field(&extra[drafts.len() % extra.len()]));
        }
        assert!(drafts.len() > workers);
        let parallel = analyze_each(drafts.iter());
        assert_eq!(parallel.len(), drafts.len());
        assert!(parallel[1].is_err());
        for (draft, report) in drafts.iter().zip(parallel) {
            let serial = analyze(draft);
            match (serial, report) {
                (Ok(a), Ok(b)) => assert_eq!(
                    serde_json::to_value(a).unwrap(),
                    serde_json::to_value(b).unwrap()
                ),
                (Err(a), Err(b)) => assert_eq!(a, b),
                (a, b) => panic!("serial {:?} and parallel {:?} differ", a.is_ok(), b.is_ok()),
            }
        }
    }

    #[test]
    fn stop_when_all_goals_are_met_and_leave_the_result_alone_on_retest() {
        let draft = small_field(&[
            "murkrow_shadow",
            "annihilape_shadow",
            "greninja_shadow",
            "wigglytuff",
        ]);
        let (_, search) = optimize_with_report(&draft).unwrap();
        assert_eq!(search.stop, Stop::TargetsMet);
        assert!(search.improved);
        let winner = &search.trials[0];
        assert_eq!(winner.id, "ban-wigglytuff");
        assert_eq!(winner.balance.met, 3);
        let (base, retest) = optimize_with_report(&winner.draft).unwrap();
        assert_eq!(base.balance.met, 3);
        assert_eq!(retest.stop, Stop::TargetsMet);
        assert!(retest.trials.is_empty());
        assert!(!retest.improved);
    }

    #[test]
    fn no_recommendation_for_missing_evidence_or_a_stalled_search() {
        let ids = ["murkrow", "drapion", "guzzlord", "bulbasaur"];
        let (_, small) = optimize_with_report(&small_field(&ids[..2])).unwrap();
        assert_eq!(small.stop, Stop::MissingExposure);
        assert!(small.trials.is_empty());
        let (_, stalled) = optimize_with_report(&small_field(&ids)).unwrap();
        assert_eq!(stalled.stop, Stop::NoImprovement);
        assert!(!stalled.improved);
        assert!(!stalled.trials.is_empty());
    }

    #[test]
    fn a_pvprank_base_exception_keeps_the_shadow_threat_in_counter_trials() {
        let draft = studio_formats::import_pvprank(r#"{
            "league":1500,"levelCap":50,"allowedTypes":["ice"],"bannedTypes":["fighting"],
            "allowedSpecies":["primeape"],"bannedSpecies":[],"shadowAllowed":true,"megaAllowed":false
        }"#).unwrap();
        let report = analyze(&draft).unwrap();
        assert_eq!(report.threats[0].id, "primeape_shadow");
        let edits = candidates(&draft, &Choices::from_report(&draft, &report)).unwrap();
        assert!(edits.iter().any(|(id, _, _)| id == "exception"));
        assert!(
            !edits
                .iter()
                .any(|(id, _, _)| id.starts_with("ban-primeape"))
        );
    }

    fn forked_field() -> Draft {
        small_field(&[
            "hariyama",
            "latios",
            "hitmonlee",
            "spiritomb",
            "swoobat",
            "primeape",
            "armarouge",
        ])
    }

    #[test]
    fn revisit_an_earlier_choice_after_the_best_first_ban_stalls() {
        let draft = forked_field();
        let mut previous = None;
        let mut reset = false;
        let (_, search) = optimize_until(&draft, |progress| {
            if let Some(prior) = previous {
                let change = compare_gaps(&progress.balance, &prior);
                assert!(!change.is_gt());
                if progress.backtracks > 0 && change.is_lt() {
                    assert_eq!(progress.remaining, BACKTRACK_TESTS);
                    reset = true;
                }
            }
            previous = Some(progress.balance);
            true
        })
        .unwrap();
        assert!(reset);
        let mut fields = HashSet::new();
        for trial in &search.trials {
            let mut ids = eligible(&trial.draft).unwrap();
            ids.sort();
            assert!(fields.insert(ids), "repeated field for {}", trial.id);
            assert_eq!(trial.edits, edit_count(&draft, &trial.draft));
        }
        assert_eq!(search.stop, Stop::TargetsMet);
        let best = &search.trials[0];
        assert_eq!(best.balance.met, 3);
        assert!(search.backtracks > 0);
        assert!(best.draft.bans.starts_with(&draft.bans));
        assert_eq!(
            best.draft.bans[draft.bans.len()..],
            ["swoobat", "latios", "armarouge"]
        );
    }

    #[test]
    fn stop_during_backtracking_keeps_the_best_completed_path() {
        let mut last = None;
        let (_, search) = optimize_until(&forked_field(), |progress| {
            let keep_going = progress.backtracks == 0 || progress.remaining == BACKTRACK_TESTS;
            last = Some(progress);
            keep_going
        })
        .unwrap();
        assert_eq!(search.stop, Stop::Stopped);
        let last = last.unwrap();
        assert!(last.backtracks > 0);
        assert_eq!(last.remaining, BACKTRACK_TESTS - 1);
        assert_eq!(last.tested, search.trials.len());
        assert_eq!(last.edits, search.trials[0].edits);
        assert_eq!(gaps(&last.balance), gaps(&search.trials[0].balance));
        assert_eq!(search.trials[0].id, "ban-swoobat+ban-latios");
    }

    #[test]
    fn a_fifth_edit_can_meet_the_last_target() {
        let draft = small_field(&[
            "malamar",
            "morgrem",
            "obstagoon",
            "medicham",
            "primeape",
            "pangoro",
            "hitmontop",
            "oranguru",
            "honchkrow",
            "scrafty",
        ]);
        let mut completed = 0;
        let (_, search) = optimize_until(&draft, |progress| {
            assert_eq!(progress.tested, completed);
            assert!(progress.balance.met < 3);
            completed += 1;
            true
        })
        .unwrap();
        assert_eq!(search.stop, Stop::TargetsMet);
        assert_eq!(completed, search.trials.len());
        let best = &search.trials[0];
        assert_eq!(best.edits, 5);
        assert_eq!(best.balance.met, 3);
        assert_eq!(analyze(&best.draft).unwrap().balance.met, 3);
        assert_eq!(best.retained_species, 5);
        assert_eq!(
            search
                .trials
                .iter()
                .filter(|trial| trial.balance.met == 3)
                .count(),
            1
        );
    }

    #[test]
    fn stopping_keeps_the_best_full_field_result_and_the_original() {
        let draft = Draft::default();
        let mut last = None;
        let (base, search) = optimize_until(&draft, |progress| {
            let keep_going = progress.edits < 3;
            last = Some(progress);
            keep_going
        })
        .unwrap();
        let trials = search.trials;
        assert!(search.improved);
        let best = &trials[0];
        let last = last.unwrap();
        assert_eq!(search.stop, Stop::Stopped);
        assert_eq!(trials.len(), last.tested);
        assert_eq!(last.edits, 3);
        assert_eq!(last.edits, best.edits);
        assert_eq!(gaps(&last.balance), gaps(&best.balance));
        assert_eq!(search.original_species, 217);
        assert!(best.improves_all);
        assert!(compare_gaps(&best.balance, &base.balance).is_lt());
        assert!(
            trials
                .iter()
                .filter(|t| t.edits == 1)
                .all(|single| compare_gaps(&best.balance, &single.balance).is_lt())
        );
        let exception = trials.iter().find(|e| e.id == "exception").unwrap();
        assert_eq!(exception.draft.exceptions.len(), 1);
        assert!(!exception.improves_all);
        assert!(trials.iter().any(|t| t.id == "add-type" && t.improves_all));
        assert_eq!(exception.pairs, 335 * 334 / 2);
        let report = analyze(&exception.draft).unwrap();
        assert_eq!(exception.hard_pairs, report.hard_pairs);
        assert_eq!(exception.pressure, report.threats[0].pressure);
        assert_eq!(draft, Draft::default());
        assert!(trials.windows(2).all(|p| compare(&p[0], &p[1]).is_le()));
    }
}
