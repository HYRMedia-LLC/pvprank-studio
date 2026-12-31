//! The search for a few rule changes that improve the balance of a cup.

use serde::Serialize;
use std::{cmp::Ordering, collections::HashSet, panic::resume_unwind, thread};
use studio_analysis::{Balance, Battles, Field, Report, analyze};
use studio_formats::quick_add::{NameResult, match_names};
use studio_formats::team::problems;
use studio_formats::{Draft, eligible, official_cup, roster_needs, snapshot};

/// More changes than this make a different cup.
pub const MAX_EDITS: usize = 10;

// Each exception admits a form outside the cup's types. Limit how far a
// result can move from the theme of the starting rules.
const MAX_EXCEPTIONS: usize = 3;

/// How many forms outside the cup's types the search can admit.
const OUTSIDE_FORMS: usize = 48;

/// About how many pairs of edits the search tests. This is every pair in a cup with up to 100
/// single edits. In a larger cup the pairs start from the best single edits.
const PAIR_TESTS: usize = 10_000;

/// About how many tests each later step runs. It continues from the best results of the step
/// before.
const STEP_TESTS: usize = 1_000;

/// The part of a goal that each edit must win back on average. A result with less than this
/// changes the cup without a clear effect.
const EDIT_COST: f64 = 0.02;

/// What the designer lets the search do.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// From 1 to `MAX_EDITS`.
    pub max_edits: usize,
    /// Forms that no edit bans. A form also protects its Shadow form from a ban of its own, but
    /// not from the ban of all Shadow forms.
    pub never_ban: Vec<String>,
    /// Never ban all Shadow forms.
    pub keep_shadows: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            max_edits: MAX_EDITS,
            never_ban: vec![],
            keep_shadows: false,
        }
    }
}

/// The forms that a list of names protects. A name with more than one form means all of them.
pub fn forms_to_keep(names: &str) -> Result<Vec<String>, String> {
    let gm = snapshot()?;
    let mut ids = vec![];
    let mut errors = vec![];
    for name in match_names(names) {
        match name.result {
            NameResult::Form(id) => ids.push(id),
            NameResult::Forms(forms) => ids.extend(forms),
            NameResult::Similar(near) => {
                let near: Vec<_> = near
                    .iter()
                    .filter_map(|id| Some(gm.pokemon_by_id(id)?.species_name.as_str()))
                    .collect();
                errors.push(format!(
                    "'{}' has no exact match. The nearest names are {}.",
                    name.text,
                    near.join(", ")
                ));
            }
            NameResult::Unknown => errors.push(format!("'{}' has no match.", name.text)),
        }
    }
    if errors.is_empty() {
        Ok(ids)
    } else {
        Err(errors.join(" "))
    }
}

/// One edit of a trial.
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub action: String,
    /// The balance of the trial without this edit.
    pub without: Balance,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub id: String,
    pub action: String,
    /// The edits in the order of `action`.
    pub changes: Vec<Change>,
    pub draft: Draft,
    pub edits: usize,
    pub balance: Balance,
    pub retained_species: usize,
    pub species: usize,
    pub forms: usize,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Stop {
    TargetsMet,
    /// No team can obey one of the starting rules, or the cup has too few Pokémon.
    /// `Search::problem` tells why.
    NoRoster,
    NoImprovement,
    EditLimit,
    Stopped,
}

#[derive(Clone, Debug, Serialize)]
pub struct Progress {
    pub tested: usize,
    pub edits: usize,
    pub balance: Balance,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    pub edit_limit: usize,
    pub tested: usize,
    pub stop: Stop,
    /// Why the cup has no legal team.
    pub problem: Option<String>,
    pub original_species: usize,
    pub original_forms: usize,
    /// Whether the first trial is worth its edits.
    pub improved: bool,
    /// The recommended result, then the best result for each other number of edits.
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

fn total_gap(balance: &Balance) -> f64 {
    gaps(balance).map_or(f64::INFINITY, |(total, _)| total)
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

/// One rule change. None of them undoes a ban or a switch of the designer.
#[derive(Clone, Debug)]
enum Edit {
    Ban(String),
    BanShadows,
    BanMegas,
    Admit(String),
}

impl Edit {
    fn apply(&self, draft: &Draft) -> Draft {
        let mut next = draft.clone();
        match self {
            Self::Ban(id) => next.bans.push(id.clone()),
            Self::BanShadows => next.shadows = false,
            Self::BanMegas => next.megas = false,
            Self::Admit(id) => next.exceptions.push(id.clone()),
        }
        next
    }

    fn id(&self) -> String {
        match self {
            Self::Ban(id) => format!("ban-{id}"),
            Self::BanShadows => "shadows".into(),
            Self::BanMegas => "megas".into(),
            Self::Admit(id) => format!("admit-{id}"),
        }
    }
}

/// The rules after some edits.
struct State {
    draft: Draft,
    field: Field,
    balance: Balance,
    retained: usize,
    id: String,
    edits: Vec<Edit>,
    actions: Vec<String>,
}

/// A tested edit of the state at `parent`.
struct Candidate {
    parent: usize,
    edit: Edit,
    field: Field,
    balance: Balance,
    retained: usize,
    id: String,
}

fn compare(a: &Candidate, b: &Candidate) -> Ordering {
    compare_gaps(&a.balance, &b.balance)
        .then_with(|| b.retained.cmp(&a.retained))
        .then_with(|| a.id.cmp(&b.id))
}

/// Applies `f` to each item on all cores. The results keep the order of the items.
fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let part = items.len().div_ceil(threads).max(1);
    let f = &f;
    thread::scope(|scope| {
        let parts: Vec<_> = items
            .chunks(part)
            .map(|part| scope.spawn(move || part.iter().map(f).collect::<Vec<_>>()))
            .collect();
        let join = |part: thread::ScopedJoinHandle<'_, Vec<R>>| {
            part.join().unwrap_or_else(|panic| resume_unwind(panic))
        };
        parts.into_iter().flat_map(join).collect()
    })
}

/// The battles between all forms that an edit can admit.
struct Pool {
    battles: Battles,
    /// The Pokédex number of each form.
    dex: Vec<i32>,
    /// Forms that an exception can admit.
    outside: Vec<String>,
    /// All forms that only the types of the cup keep out.
    admissible: HashSet<usize>,
    /// The species of the starting rules.
    original: HashSet<i32>,
    start: Draft,
    start_balance: Balance,
    needs: Vec<Groups>,
    /// Forms that no ban of a species removes.
    never_ban: HashSet<usize>,
    ban_shadows: bool,
    ban_megas: bool,
}

/// A `studio_formats::Need`, with the group of each form of a `Battles`.
struct Groups {
    groups: Vec<Option<usize>>,
    count: usize,
}

/// The form `id`, and the Shadow and XS forms that a ban on it covers.
fn covered(id: &str) -> [String; 3] {
    ["", "_shadow", "_xs"].map(|suffix| format!("{id}{suffix}"))
}

/// The Pokédex number of each form.
fn dex<'a>(ids: impl Iterator<Item = &'a String>) -> Result<Vec<i32>, String> {
    let gm = snapshot()?;
    ids.map(|id| {
        gm.pokemon_by_id(id)
            .map(|form| form.dex)
            .ok_or_else(|| format!("Unknown ranked form {id}."))
    })
    .collect()
}

impl Pool {
    fn new(
        draft: &Draft,
        options: &Options,
        inside: &[String],
        original: HashSet<i32>,
        start_balance: Balance,
    ) -> Result<Self, String> {
        let mut outside = vec![];
        let mut kept_out = vec![];
        if !draft.types.is_empty() {
            let mut open = draft.clone();
            open.types.clear();
            outside = eligible(&open)?;
            let inside: HashSet<_> = inside.iter().collect();
            outside.retain(|id| !inside.contains(id));
            kept_out.clone_from(&outside);
            let step = outside.len().div_ceil(OUTSIDE_FORMS).max(1);
            outside = outside.into_iter().step_by(step).collect();
        }
        let mut every = draft.clone();
        every.exceptions.extend(outside.iter().cloned());
        let battles = Battles::run(&every)?;
        let needs = roster_needs(draft, battles.ids())?
            .into_iter()
            .map(|need| Groups {
                groups: battles
                    .ids()
                    .iter()
                    .map(|id| need.forms.get(id).copied())
                    .collect(),
                count: need.count,
            })
            .collect();
        let gm = snapshot()?;
        let keeps = |tag| {
            let form = |id: &String| gm.pokemon_by_id(id).is_some_and(|p| p.has_tag(tag));
            options.never_ban.iter().any(form)
        };
        Ok(Self {
            needs,
            never_ban: options
                .never_ban
                .iter()
                .flat_map(|id| covered(id))
                .filter_map(|id| battles.index(&id))
                .collect(),
            ban_shadows: !options.keep_shadows && !keeps("shadow"),
            ban_megas: !keeps("mega"),
            start: draft.clone(),
            start_balance,
            admissible: kept_out.iter().filter_map(|id| battles.index(id)).collect(),
            dex: dex(battles.ids().iter())?,
            battles,
            outside,
            original,
        })
    }

    fn species(&self, field: &Field) -> HashSet<i32> {
        field.members().iter().map(|i| self.dex[*i]).collect()
    }

    /// The members of the field that a ban on `id` removes.
    fn banned(&self, state: &State, id: &str) -> Vec<usize> {
        covered(id)
            .into_iter()
            .filter(|form| !state.draft.is_exception(form))
            .filter_map(|form| self.battles.index(&form))
            .filter(|i| state.field.members().binary_search(i).is_ok())
            .collect()
    }

    /// The changes to test on `state`. The starting rules have `exceptions` exceptions.
    fn edits(&self, exceptions: usize, state: &State) -> Vec<Edit> {
        let draft = &state.draft;
        let strongest = self.battles.strongest(&state.field).into_iter();
        let mut edits: Vec<_> = strongest
            .map(|i| &self.battles.ids()[i])
            .filter(|id| !draft.is_exception(id))
            .filter(|id| {
                let gone = self.banned(state, id);
                !gone.iter().any(|i| self.never_ban.contains(i))
            })
            .cloned()
            .map(Edit::Ban)
            .collect();
        if draft.shadows && self.ban_shadows {
            edits.push(Edit::BanShadows);
        }
        if draft.megas && self.ban_megas {
            edits.push(Edit::BanMegas);
        }
        if draft.exceptions.len() < exceptions + MAX_EXCEPTIONS {
            let new = |id: &&String| !draft.exceptions.contains(id);
            edits.extend(self.outside.iter().filter(new).cloned().map(Edit::Admit));
        }
        edits
    }

    /// Whether the forms of `field` are enough for a legal roster.
    fn has_roster(&self, field: &Field) -> bool {
        self.needs.iter().all(|need| {
            let groups = field.members().iter().filter_map(|i| need.groups[*i]);
            groups.collect::<HashSet<_>>().len() >= need.count
        })
    }

    /// The balance that `analyze` gives for the rules `draft`, which admit `field`.
    fn balance(&self, draft: &Draft, field: &Field) -> Result<Balance, String> {
        // Edits can also give the rules of a league or an official cup, with its moves.
        if official_cup(draft).is_some() {
            Ok(analyze(draft)?.balance)
        } else {
            Ok(self.battles.balance(field))
        }
    }

    /// The field after `edit`. An exception can also admit the Shadow form of its species. The
    /// result is `None` if a ban or another rule of the designer keeps that form out.
    fn field(&self, state: &State, edit: &Edit) -> Result<Option<Field>, String> {
        if let Edit::Ban(id) = edit {
            let gone = self.banned(state, id);
            return Ok(Some(self.battles.without(&state.field, &gone)));
        }
        let field = self.battles.field(&eligible(&edit.apply(&state.draft))?)?;
        let allowed = field
            .members()
            .iter()
            .all(|i| self.admissible.contains(i) || state.field.members().binary_search(i).is_ok());
        Ok(allowed.then_some(field))
    }

    fn action(&self, state: &State, edit: &Edit) -> Result<String, String> {
        let gm = snapshot()?;
        let name = |id: &str| {
            gm.pokemon_by_id(id)
                .map_or_else(|| id.to_owned(), |p| p.species_name.clone())
        };
        Ok(match edit {
            Edit::Ban(id) => {
                let shadow = self.battles.index(&format!("{id}_shadow"));
                let both = shadow.is_some_and(|i| self.banned(state, id).contains(&i));
                let note = if both { " and its Shadow form" } else { "" };
                format!("Ban {}{note}", name(id))
            }
            Edit::BanShadows => "Ban Shadows".into(),
            Edit::BanMegas => "Ban Megas".into(),
            Edit::Admit(id) => format!("Admit {} by exception", name(id)),
        })
    }

    /// The rules after `found`, an edit of `state`.
    fn next(&self, state: &State, found: Candidate) -> Result<State, String> {
        let action = self.action(state, &found.edit)?;
        Ok(State {
            draft: found.edit.apply(&state.draft),
            balance: found.balance,
            retained: found.retained,
            field: found.field,
            id: found.id,
            edits: [state.edits.as_slice(), &[found.edit]].concat(),
            actions: [state.actions.as_slice(), &[action]].concat(),
        })
    }

    /// The balance of the rules of `state` without its edit `index`.
    fn without(&self, state: &State, index: usize) -> Result<Balance, String> {
        if state.edits.len() == 1 {
            return Ok(self.start_balance);
        }
        let others = state.edits.iter().enumerate().filter(|(i, _)| *i != index);
        let draft = others.fold(self.start.clone(), |draft, (_, edit)| edit.apply(&draft));
        self.balance(&draft, &self.battles.field(&eligible(&draft)?)?)
    }

    fn trial(&self, state: &State) -> Result<Trial, String> {
        let edits: Vec<_> = (0..state.edits.len()).collect();
        let changes = parallel(&edits, |i| {
            Ok(Change {
                action: state.actions[*i].clone(),
                without: self.without(state, *i)?,
            })
        });
        Ok(Trial {
            id: state.id.clone(),
            action: state.actions.join(" → "),
            changes: changes.into_iter().collect::<Result<_, String>>()?,
            draft: state.draft.clone(),
            edits: edits.len(),
            balance: state.balance,
            retained_species: state.retained,
            species: self.species(&state.field).len(),
            forms: state.field.members().len(),
        })
    }
}

/// Keeps the trials that have a smaller gap than `base` and each trial with fewer edits. `best` has the
/// best trial for each number of edits. Puts the recommended trial first, and tells whether
/// there is one.
fn recommend(base: &Balance, best: Vec<Trial>) -> (bool, Vec<Trial>) {
    let mut trials: Vec<Trial> = vec![];
    for trial in best {
        let last = trials.last().map_or(base, |t| &t.balance);
        if compare_gaps(&trial.balance, last).is_lt() {
            trials.push(trial);
        }
    }
    let value = |t: &Trial| total_gap(base) - total_gap(&t.balance) - EDIT_COST * t.edits as f64;
    // Only the last trial can meet every goal, because the search stops there.
    let met = trials.iter().position(|t| t.balance.met == 3);
    let pick = met.or_else(|| {
        let worth = trials.iter().enumerate().filter(|(_, t)| value(t) > 0.0);
        worth
            .max_by(|(_, a), (_, b)| value(a).total_cmp(&value(b)).then(b.edits.cmp(&a.edits)))
            .map(|(i, _)| i)
    });
    if let Some(i) = pick {
        trials[..=i].rotate_right(1);
    }
    (pick.is_some(), trials)
}

pub fn optimize_with_report(draft: &Draft, options: &Options) -> Result<(Report, Search), String> {
    optimize_until(draft, options, |_| true)
}

/// Report the best result often. Return false to stop and keep the completed tests.
pub fn optimize_until(
    draft: &Draft,
    options: &Options,
    keep_going: impl FnMut(Progress) -> bool,
) -> Result<(Report, Search), String> {
    let base = analyze(draft)?;
    let search = optimize_from_report(draft, options, &base, keep_going)?;
    Ok((base, search))
}

/// Search from a completed analysis of this draft with the same game data.
/// Return false from `keep_going` to stop and keep the completed tests.
pub fn optimize_from_report(
    draft: &Draft,
    options: &Options,
    base: &Report,
    mut keep_going: impl FnMut(Progress) -> bool,
) -> Result<Search, String> {
    let original: HashSet<_> = dex(base.rows.iter().map(|row| &row.id))?
        .into_iter()
        .collect();
    let max_edits = options.max_edits.clamp(1, MAX_EDITS);
    let inside = eligible(draft)?;
    let mut search = Search {
        edit_limit: max_edits,
        tested: 0,
        stop: Stop::NoImprovement,
        problem: problems(draft, &inside)?.into_iter().next(),
        original_species: original.len(),
        original_forms: base.rows.len(),
        improved: false,
        trials: vec![],
    };
    if search.problem.is_some() {
        search.stop = Stop::NoRoster;
        return Ok(search);
    }
    let start = |edits, balance, tested| Progress {
        tested,
        edits,
        balance,
    };
    if base.balance.met == 3 {
        search.stop = Stop::TargetsMet;
        return Ok(search);
    }
    if !keep_going(start(0, base.balance, 0)) {
        search.stop = Stop::Stopped;
        return Ok(search);
    }
    let pool = Pool::new(draft, options, &inside, original, base.balance)?;
    let field = pool.battles.field(&inside)?;
    let mut seen = HashSet::from([(field.key(), draft.expand_exceptions())]);
    let mut beam = vec![State {
        draft: draft.clone(),
        balance: base.balance,
        retained: search.original_species,
        field,
        id: String::new(),
        edits: vec![],
        actions: vec![],
    }];
    let mut best: Vec<Trial> = vec![];
    let mut leader = (0, base.balance);
    let mut singles = 0;
    for edits in 1..=max_edits {
        let mut found: Vec<Candidate> = vec![];
        let mut stopped = false;
        for (parent, state) in beam.iter().enumerate() {
            let changes = pool.edits(draft.exceptions.len(), state);
            let fields = parallel(&changes, |edit| {
                let field = pool.field(state, edit)?;
                Ok::<_, String>(field.filter(|field| pool.has_roster(field)))
            });
            let mut tests = vec![];
            for (edit, field) in changes.into_iter().zip(fields) {
                // The same forms can allow different exceptions at the next step.
                let expands = state.draft.expand_exceptions() && !matches!(edit, Edit::BanShadows);
                if let Some(field) = field?
                    && seen.insert((field.key(), expands))
                {
                    tests.push((edit, field));
                }
            }
            let results = parallel(&tests, |(edit, field)| {
                let kept = pool.species(field).intersection(&pool.original).count();
                let balance = pool.balance(&edit.apply(&state.draft), field)?;
                Ok::<_, String>((balance, kept))
            });
            search.tested += tests.len();
            for ((edit, field), result) in tests.into_iter().zip(results) {
                let (balance, retained) = result?;
                if compare_gaps(&balance, &leader.1).is_lt() {
                    leader = (edits, balance);
                }
                let mut id = edit.id();
                if !state.id.is_empty() {
                    id = format!("{}+{id}", state.id);
                }
                found.push(Candidate {
                    parent,
                    edit,
                    field,
                    balance,
                    retained,
                    id,
                });
            }
            if edits == 1 {
                singles = found.len();
            }
            // The next step tests about `singles` edits on each result that this step keeps.
            let tests = if edits == 1 { PAIR_TESTS } else { STEP_TESTS };
            found.sort_by(compare);
            found.truncate((tests / singles.max(1)).max(1));
            if !keep_going(start(leader.0, leader.1, search.tested)) {
                stopped = true;
                break;
            }
        }
        beam = found
            .into_iter()
            .map(|found| pool.next(&beam[found.parent], found))
            .collect::<Result<_, _>>()?;
        if let Some(first) = beam.first() {
            best.push(pool.trial(first)?);
        }
        if leader.1.met == 3 {
            search.stop = Stop::TargetsMet;
            break;
        }
        if stopped {
            search.stop = Stop::Stopped;
            break;
        }
        if beam.is_empty() {
            break;
        }
        if edits == max_edits {
            search.stop = Stop::EditLimit;
        }
    }
    (search.improved, search.trials) = recommend(&base.balance, best);
    Ok(search)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_formats::{Advanced, Filter, Limit, TeamRules, covers, import_pvprank};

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

    /// A small field in which a team uses each species one time.
    fn unique(ids: &[&str]) -> Draft {
        let mut draft = small_field(ids);
        draft.advanced.as_mut().unwrap().roster = Some(TeamRules {
            unique_dex: true,
            ..Default::default()
        });
        draft
    }

    fn nightfall() -> Draft {
        import_pvprank(include_str!("../../../examples/pvprank.json")).unwrap()
    }

    fn optimize(draft: &Draft) -> (Report, Search) {
        optimize_with_report(draft, &Options::default()).unwrap()
    }

    /// The battles of a search for `draft`, and its first state.
    fn start(draft: &Draft, options: &Options) -> (Pool, State) {
        let inside = eligible(draft).unwrap();
        let original = dex(inside.iter()).unwrap().into_iter().collect();
        let balance = Balance::assess(0.0, 0.0, None);
        let pool = Pool::new(draft, options, &inside, original, balance).unwrap();
        let state = State {
            draft: draft.clone(),
            field: pool.battles.field(&inside).unwrap(),
            balance,
            retained: 0,
            id: String::new(),
            edits: vec![],
            actions: vec![],
        };
        (pool, state)
    }

    #[test]
    fn a_ban_removes_a_form_with_its_shadow_and_xs_forms() {
        let ids = || snapshot().unwrap().pokemon.iter().map(|p| &p.species_id);
        for banned in ids() {
            let forms = covered(banned);
            for id in ids() {
                assert_eq!(covers(banned, id), forms.contains(id), "{banned} {id}");
            }
        }
    }

    /// Prints the best time of some runs. Run it with `--release` and `--ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark"]
    fn benchmark() {
        let (pool, state) = start(&nightfall(), &Options::default());
        let time = |_| {
            let start = std::time::Instant::now();
            assert!(!pool.edits(0, &state).is_empty());
            start.elapsed().as_secs_f64() * 1e3
        };
        let time = (0..200).map(time).fold(f64::INFINITY, f64::min);
        println!("bench optimizer_edits {time:.6}");
    }

    #[test]
    fn only_the_excess_above_each_goal_counts() {
        let exact = Balance::assess(0.45, 0.50, Some(0.04));
        let better = Balance::assess(0.30, 0.20, Some(0.01));
        assert_eq!(compare_gaps(&exact, &better), Ordering::Equal);
        let missing = Balance::assess(0.0, 0.0, None);
        assert!(compare_gaps(&missing, &exact).is_gt());
        for missed in [
            Balance::assess(0.495, 0.0, Some(0.0)),
            Balance::assess(0.0, 0.55, Some(0.0)),
            Balance::assess(0.0, 0.0, Some(0.044)),
        ] {
            let (total, _) = gaps(&missed).unwrap();
            assert!((total - 0.1).abs() < 1e-12);
        }
    }

    #[test]
    fn an_open_cup_is_not_judged_by_its_weak_forms() {
        let draft = Draft {
            cp: 10000,
            types: vec![],
            bans: vec![],
            ..Draft::default()
        };
        let (base, search) = optimize(&draft);
        assert!(base.rows.len() > 1500);
        assert_eq!(base.balance.met, 3);
        assert_eq!(search.stop, Stop::TargetsMet);
        assert!(search.trials.is_empty() && !search.improved);
    }

    #[test]
    fn a_result_is_exact_and_keeps_the_rules_of_the_designer() {
        for draft in [Draft::default(), nightfall()] {
            let (base, search) = optimize(&draft);
            assert!(search.improved);
            assert!(search.trials.len() <= MAX_EDITS);
            for trial in &search.trials {
                assert_eq!(trial.draft.types, draft.types);
                assert_eq!(trial.draft.excluded_types, draft.excluded_types);
                assert!(trial.draft.bans.starts_with(&draft.bans), "{}", trial.id);
                assert!(trial.draft.exceptions.starts_with(&draft.exceptions));
                assert!(draft.shadows || !trial.draft.shadows);
                assert!(draft.megas || !trial.draft.megas);
                let bans = trial.draft.bans.len() - draft.bans.len();
                let exceptions = trial.draft.exceptions.len() - draft.exceptions.len();
                let switches = usize::from(trial.draft.shadows != draft.shadows)
                    + usize::from(trial.draft.megas != draft.megas);
                assert_eq!(bans + exceptions + switches, trial.edits);
                assert!((1..=MAX_EDITS).contains(&trial.edits));
                assert!(exceptions <= MAX_EXCEPTIONS);
            }
            // The search does not run these battles again. The rankings must agree.
            for trial in search.trials.iter().take(3) {
                let report = analyze(&trial.draft).unwrap();
                assert_eq!(
                    serde_json::to_value(trial.balance).unwrap(),
                    serde_json::to_value(report.balance).unwrap(),
                    "{}",
                    trial.id
                );
            }
            assert!(compare_gaps(&search.trials[0].balance, &base.balance).is_lt());
            // Each alternative with more edits has a smaller gap.
            let mut others: Vec<_> = search.trials.iter().collect();
            others.sort_by_key(|t| t.edits);
            assert!(
                others
                    .windows(2)
                    .all(|t| compare_gaps(&t[1].balance, &t[0].balance).is_lt())
            );
        }
    }

    #[test]
    fn a_result_admits_at_most_three_new_exceptions() {
        let draft = nightfall();
        let (_, search) = optimize(&draft);
        let added = search
            .trials
            .iter()
            .map(|t| t.draft.exceptions.len() - draft.exceptions.len());
        assert_eq!(added.max(), Some(MAX_EXCEPTIONS));
    }

    #[test]
    fn a_recommended_edit_must_earn_its_place() {
        let trial = |edits: usize, pressure| Trial {
            id: edits.to_string(),
            action: String::new(),
            changes: vec![],
            draft: Draft::default(),
            edits,
            balance: Balance::assess(0.0, pressure, Some(0.0)),
            retained_species: 0,
            species: 0,
            forms: 0,
        };
        let base = Balance::assess(0.0, 0.60, Some(0.0));
        let pick = |best: &[(usize, f64)]| {
            let best = best.iter().map(|(n, p)| trial(*n, *p)).collect();
            let (found, trials) = recommend(&base, best);
            (found, trials.iter().map(|t| t.edits).collect::<Vec<_>>())
        };
        // One point of pressure is 2% of its goal. The later edits add less.
        assert_eq!(
            pick(&[(1, 0.58), (2, 0.55), (3, 0.545), (4, 0.541)]),
            (true, vec![2, 1, 3, 4])
        );
        // An edit without a smaller gap is not an alternative.
        assert_eq!(pick(&[(1, 0.57), (2, 0.57), (3, 0.58)]), (true, vec![1]));
        // Small effects do not justify a change, but the designer can see them.
        assert_eq!(pick(&[(1, 0.595), (2, 0.59)]), (false, vec![1, 2]));
        // A result that meets every goal comes first at any size.
        assert_eq!(
            pick(&[(1, 0.51), (2, 0.505), (9, 0.50)]),
            (true, vec![9, 1, 2])
        );
        assert_eq!(pick(&[]), (false, vec![]));
    }

    #[test]
    fn stop_when_all_goals_are_met_and_leave_the_result_alone_on_retest() {
        let draft = small_field(&[
            "poliwag",
            "pikachu_5th_anniversary",
            "vulpix",
            "lokix",
            "raticate_shadow",
            "bibarel_shadow",
            "swampert",
        ]);
        let (_, search) = optimize(&draft);
        assert_eq!(search.stop, Stop::TargetsMet);
        assert!(search.improved);
        let winner = &search.trials[0];
        assert_eq!(winner.id, "ban-poliwag");
        assert_eq!(winner.balance.met, 3);
        let (base, retest) = optimize(&winner.draft);
        assert_eq!(base.balance.met, 3);
        assert_eq!(retest.stop, Stop::TargetsMet);
        assert!(retest.trials.is_empty());
        assert!(!retest.improved);
    }

    #[test]
    fn a_result_always_leaves_a_legal_roster() {
        let ids = ["murkrow", "drapion", "bulbasaur", "lugia", "mew", "pichu"];
        // The Shadow form is a sixth Pokémon, but not a sixth species.
        let five = [&ids[..5], &["murkrow_shadow"]].concat();
        assert_ne!(optimize(&small_field(&five)).1.stop, Stop::NoRoster);
        let (_, small) = optimize(&unique(&five));
        assert_eq!(small.stop, Stop::NoRoster);
        let few = "The team needs 6 species, but the cup has 5.";
        assert_eq!(small.problem.as_deref(), Some(few));
        assert!(small.trials.is_empty());
        // Each ban leaves five species.
        let (_, stalled) = optimize(&unique(&ids));
        assert_eq!((stalled.stop, stalled.tested), (Stop::NoImprovement, 0));
        assert!(!stalled.improved && stalled.trials.is_empty());

        // The best result bans a form that a team rule needs.
        let limit = |filter, min, max| {
            let mut draft = small_field(&[
                "poliwag",
                "pikachu_5th_anniversary",
                "vulpix",
                "lokix",
                "raticate_shadow",
                "bibarel_shadow",
                "swampert",
            ]);
            draft.advanced.as_mut().unwrap().roster = Some(TeamRules {
                limits: vec![Limit {
                    name: None,
                    filter,
                    min,
                    max,
                }],
                ..Default::default()
            });
            optimize(&draft).1
        };
        let water = || Filter::Type("water".into());
        let least = |min| limit(water(), Some(min), None);
        let keeps = |search: Search| search.trials.iter().all(|t| !t.id.contains("poliwag"));
        assert_eq!(least(2).trials[0].id, "ban-poliwag");
        assert!(keeps(least(3)));
        assert_eq!(least(4).stop, Stop::NoRoster);
        // A maximum for the other types needs Water Pokémon in the same way.
        let most = |max| limit(Filter::Not(Box::new(water())), None, Some(max));
        assert_eq!(most(4).trials[0].id, "ban-poliwag");
        assert!(keeps(most(3)));
        let none = most(2);
        assert_eq!((none.stop, none.trials.len()), (Stop::NoRoster, 0));
        assert!(
            none.problem
                .unwrap()
                .contains("at most 2, so the team needs 4")
        );
    }

    #[test]
    fn an_exception_does_not_bring_back_a_banned_form() {
        let ids = [
            "malamar",
            "overqwil",
            "mandibuzz",
            "vullaby",
            "mabosstiff",
            "guzzlord",
            "sableye",
            "primeape",
            "primeape_shadow",
        ];
        let mut draft = small_field(&ids);
        draft.types = vec!["dark".into()];
        draft.advanced.as_mut().unwrap().expand_exceptions = true;
        let admits = |draft: &Draft| {
            let (_, search) = optimize(draft);
            search
                .trials
                .iter()
                .any(|t| t.id.contains("admit-primeape"))
        };
        assert!(admits(&draft));
        draft.bans = vec!["primeape_shadow".into()];
        assert!(!admits(&draft));
    }

    #[test]
    fn two_edits_with_the_same_field_can_allow_different_exceptions() {
        let mut draft = small_field(&[
            "mightyena",
            "muk_alolan",
            "bombirdier",
            "zweilous",
            "zoroark",
            "liepard",
            "darkrai_shadow",
            "beedrill",
            "beedrill_shadow",
        ]);
        draft.types = vec!["dark".into()];
        draft.bans = vec!["beedrill_shadow".into()];
        draft.megas = false;
        draft.advanced.as_mut().unwrap().expand_exceptions = true;
        // A ban on Shadow Darkrai leaves the same field as a ban on all Shadow forms. Only the
        // second one lets Beedrill in without its banned Shadow form.
        let (_, search) = optimize(&draft);
        assert_eq!(search.stop, Stop::TargetsMet);
        assert_eq!(search.trials[0].id, "shadows+admit-beedrill");
    }

    #[test]
    fn two_edits_that_meet_the_goals_come_before_a_longer_result() {
        // The single ban with the smallest gap leads to a result with three bans.
        let draft = small_field(&[
            "murkrow",
            "gumshoos",
            "delibird",
            "drilbur",
            "carnivine",
            "machamp",
            "indeedee_male",
            "urshifu_rapid_strike",
        ]);
        let (_, search) = optimize(&draft);
        assert_eq!(search.stop, Stop::TargetsMet);
        assert_eq!(search.trials[0].edits, 2);
        assert_eq!(analyze(&search.trials[0].draft).unwrap().balance.met, 3);
    }

    #[test]
    fn an_edit_that_gives_a_league_has_the_balance_of_the_league() {
        let draft = Draft {
            cp: 10000,
            types: vec![],
            bans: vec![],
            megas: true,
            ..Draft::default()
        };
        let (_, search) = optimize(&draft);
        let master = search.trials.iter().find(|t| t.id == "megas").unwrap();
        assert_eq!(official_cup(&master.draft), Some("all"));
        let league = analyze(&master.draft).unwrap();
        let values = |b: &Balance| [b.hard_pairs, b.pressure, b.cycle_exposure].map(|t| t.value);
        assert_eq!(values(&master.balance), values(&league.balance));
    }

    #[test]
    fn a_result_without_a_smaller_gap_is_not_an_alternative() {
        let ids = [
            "charjabug_shadow",
            "ledian",
            "braviary",
            "scatterbug",
            "pichu",
            "slowbro",
            "braviary_hisuian",
        ];
        let (_, search) = optimize(&unique(&ids));
        assert_eq!(search.stop, Stop::NoImprovement);
        assert!(search.tested > 0);
        assert!(!search.improved && search.trials.is_empty());
    }

    #[test]
    fn the_search_never_bans_an_exception() {
        let draft = import_pvprank(r#"{
            "league":1500,"levelCap":50,"allowedTypes":["ice"],"bannedTypes":["fighting"],
            "allowedSpecies":["primeape"],"bannedSpecies":[],"shadowAllowed":true,"megaAllowed":false
        }"#).unwrap();
        let (base, search) = optimize(&draft);
        assert_eq!(base.threats[0].id, "primeape_shadow");
        assert!(!search.trials.is_empty());
        for trial in &search.trials {
            assert!(!trial.id.contains("ban-primeape"), "{}", trial.id);
        }
    }

    #[test]
    fn the_best_second_edit_does_not_hide_a_better_third_edit() {
        let draft = small_field(&[
            "flareon",
            "weezing_galarian",
            "walrein",
            "electrode_hisuian",
            "pumpkaboo_super",
            "skiddo",
            "roserade",
            "bellsprout",
            "chespin",
        ]);
        let (_, search) = optimize(&draft);
        assert_eq!(search.stop, Stop::TargetsMet);
        let ids: Vec<_> = search.trials.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "ban-chespin+ban-skiddo+ban-electrode_hisuian",
                "ban-flareon",
                "ban-flareon+ban-bellsprout"
            ]
        );
        let best = &search.trials[0];
        assert_eq!((best.edits, best.retained_species, best.species), (3, 6, 6));
        assert_eq!(analyze(&best.draft).unwrap().balance.met, 3);
    }

    #[test]
    fn stopping_keeps_the_best_completed_result() {
        let draft = Draft::default();
        let mut last = None;
        let (_, search) = optimize_until(&draft, &Options::default(), |progress| {
            if let Some((tested, balance)) = last {
                assert!(progress.tested > tested);
                assert!(!compare_gaps(&progress.balance, &balance).is_gt());
            }
            last = Some((progress.tested, progress.balance));
            progress.edits < 3
        })
        .unwrap();
        let (tested, balance) = last.unwrap();
        assert_eq!(search.stop, Stop::Stopped);
        assert_eq!(search.tested, tested);
        assert_eq!(search.original_species, 217);
        let best = search.trials.iter().max_by_key(|t| t.edits).unwrap();
        assert_eq!(best.edits, 3);
        assert_eq!(gaps(&best.balance), gaps(&balance));
        let (_, none) = optimize_until(&draft, &Options::default(), |_| false).unwrap();
        assert_eq!(none.original_species, 217);
        assert_eq!((none.stop, none.tested), (Stop::Stopped, 0));
        assert!(none.trials.is_empty());
    }

    #[test]
    fn the_search_obeys_the_options_of_the_designer() {
        let draft = Draft::default();
        let options = Options {
            max_edits: 3,
            never_ban: forms_to_keep("Pawniard, hoopa").unwrap(),
            keep_shadows: true,
        };
        let (_, search) = optimize_with_report(&draft, &options).unwrap();
        assert_eq!((search.edit_limit, search.stop), (3, Stop::EditLimit));
        assert!(!search.trials.is_empty());
        for trial in &search.trials {
            assert!(trial.edits <= 3 && trial.draft.shadows, "{}", trial.id);
            let left = eligible(&trial.draft).unwrap();
            for id in ["pawniard", "hoopa"] {
                assert!(left.iter().any(|form| form == id), "{} {id}", trial.id);
            }
        }
        // To protect a Shadow form is to keep Shadow forms in the cup.
        let options = Options {
            max_edits: 1,
            never_ban: forms_to_keep("Shadow Murkrow").unwrap(),
            keep_shadows: false,
        };
        let (_, search) = optimize_with_report(&draft, &options).unwrap();
        assert!(search.trials.iter().all(|t| t.draft.shadows));
    }

    #[test]
    fn a_protected_name_can_mean_each_form_but_not_a_guess() {
        let ids = forms_to_keep("Giratina, Lugia").unwrap();
        assert_eq!(ids, ["giratina_altered", "giratina_origin", "lugia"]);
        let error = forms_to_keep("Lugia, Garchmop, Zzyzx").unwrap_err();
        assert!(error.contains("The nearest names are Garchomp"), "{error}");
        assert!(error.contains("'Zzyzx' has no match."), "{error}");
        assert_eq!(forms_to_keep(" "), Ok(vec![]));
    }

    #[test]
    fn the_effect_of_an_edit_is_the_result_without_it() {
        let options = Options {
            max_edits: 3,
            ..Options::default()
        };
        let draft = Draft::default();
        let (base, search) = optimize_with_report(&draft, &options).unwrap();
        let json = |b: &Balance| serde_json::to_value(b).unwrap();
        let find = |edits| search.trials.iter().find(|t| t.edits == edits).unwrap();
        assert_eq!(json(&find(1).changes[0].without), json(&base.balance));
        let trial = find(3);
        assert_eq!(trial.changes[0].action, "Ban Shadows");
        assert_eq!(trial.changes.len(), 3);
        let mut without = trial.draft.clone();
        without.shadows = true;
        let left = analyze(&without).unwrap();
        assert_eq!(json(&trial.changes[0].without), json(&left.balance));
        let rows = analyze(&trial.draft).unwrap().rows.len();
        assert_eq!((trial.forms, search.original_forms), (rows, 334));
    }
}
