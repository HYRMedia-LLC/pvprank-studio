//! The open format: new formats, rule edits, undo, saved revisions, deletion and rule tools.

use rune::Tx;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};
use studio_formats::{Draft, MoveOverride};
use studio_library::Library as Revisions;
use studio_optimizer::Stop;

use super::*;
use crate::draft::{gardevoir_example, ids, named, project_roots};

/// Runs one compute job at a time: an analysis, a search or an export.
pub fn compute<T>(run: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    static JOB: Mutex<()> = Mutex::new(());
    // A panic is caught inside the lock, so it does not poison the lock for the next job.
    let _guard = JOB.lock().unwrap_or_else(PoisonError::into_inner);
    caught(run)
}

/// Runs `work` and turns a panic into an error, so the task that waits for the result ends.
pub fn caught<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|panic| {
        let why = panic
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("no details");
        Err(format!(
            "An internal error stopped the task: {why}. Try again."
        ))
    })
}

/// The saved appearance. No saved appearance is System. A value that Studio cannot read, or a
/// preferences file that Rune could not parse and moved to `prefs.json.bad`, is an error.
fn saved_theme(prefs: &rune::prefs::Prefs) -> Result<Appearance, &'static str> {
    let unreadable = "Cannot read the saved appearance. Studio uses System.";
    match prefs.get::<String>("appearance") {
        None if !prefs.contains("appearance") => {
            let moved = prefs.path().is_some_and(|path| {
                let mut bad = path.as_os_str().to_owned();
                bad.push(".bad");
                std::path::Path::new(&bad).exists()
            });
            if moved {
                Err(unreadable)
            } else {
                Ok(Appearance::System)
            }
        }
        saved => saved
            .as_deref()
            .and_then(Appearance::parse)
            .ok_or(unreadable),
    }
}

/// Writes `work`, unless a newer request replaced request `id`. Writes run one at a time.
fn write_work(versions: &Versions, id: u64, work: &[Work]) -> Result<(), String> {
    static WRITE: Mutex<()> = Mutex::new(());
    let _guard = WRITE.lock().unwrap_or_else(PoisonError::into_inner);
    if versions.works.load(Ordering::SeqCst) != id {
        return Ok(());
    }
    studio_library::keep_work(work)
}

/// The pretty JSON of the advanced rules, or `{}`.
pub fn advanced_json(draft: &Draft) -> String {
    match &draft.advanced {
        Some(a) => serde_json::to_string_pretty(a).unwrap_or_default(),
        None => "{}".into(),
    }
}

/// The element that takes focus when the rule pane changes section.
fn focus_rule(previous: Option<RuleSection>, section: Option<RuleSection>) -> &'static str {
    match (section, previous) {
        (Some(RuleSection::Name), _) => "name",
        (Some(_), _) | (None, None) => "rules-done",
        (None, Some(RuleSection::Types)) => "edit-types",
        (None, Some(RuleSection::Conditions)) => "edit-conditions",
        (None, Some(RuleSection::Team)) => "edit-team",
        (None, Some(RuleSection::QuickAdd)) => "quick-add",
        (None, Some(RuleSection::Name)) => "edit-name",
        (None, Some(RuleSection::Gardevoir)) => "edit-gardevoir",
    }
}

impl Studio {
    /// A sheet, a save, a publication step or a search keeps the open format.
    pub fn cannot_switch(&self) -> bool {
        self.saving
            || self.exchanging
            || self.updates.open
            || self.deletion.is_some()
            || self.tool.is_some()
            || self.editing_moves.is_some()
            || self.publication.busy
            || self.job == Some(Job::Optimize)
    }

    /// The run that `draft` compares with: the last run that ranked with other rules.
    pub(super) fn previous_run(&self, draft: &Draft) -> Option<Run> {
        match &self.run {
            Some(run) if !run.draft.ranks_like(draft) => Some(run.clone()),
            _ => self.previous.clone(),
        }
    }

    fn undo_step(&self, cross_project: bool) -> UndoStep {
        UndoStep {
            editor: self.editor.clone(),
            project: cross_project.then(|| self.saved.clone()),
        }
    }

    /// Takes `editor` as the rules. Proposals and messages of the old rules go. Results go when
    /// the new rules change them.
    fn invalidate(&mut self, editor: Editor) {
        let (next, now) = (inputs(&editor), self.draft());
        let searching = self.job == Some(Job::Optimize);
        if !next.same_results(&now) || searching && !next.same_search(&now) {
            self.drop_results();
        } else if !next.same_search(&now) {
            self.suggestions = None;
        }
        // Each team rule can make a legal team possible again.
        self.suggestions.take_if(|s| s.stop == Stop::NoRoster);
        if self.rule_section == Some(RuleSection::Gardevoir)
            && !gardevoir_example(&inputs(&editor).types)
        {
            self.rule_section = None;
        }
        let p = &mut self.publication;
        if p.asking.take().is_some() {
            p.busy = false;
        }
        p.proposal = None;
        p.blocked = None;
        p.confirming = false;
        p.error.clear();
        set_text(&mut self.name, &editor.draft.name);
        self.editor = editor;
        self.editing_moves = None;
        self.exchange.clear();
        self.error.clear();
        self.notice.clear();
        self.notice_undo = false;
        self.save_error.clear();
        self.renaming = None;
        self.unkept = true;
    }

    /// Ends the runs of the current version and removes the search results.
    pub(super) fn drop_results(&mut self) {
        self.next_version();
        self.job = None;
        self.applied_trial = None;
        self.suggestions = None;
        self.progress = None;
        self.stopping = false;
    }

    /// Whether `draft` is work that only the open window has. An untouched example is not.
    fn is_work(&self, draft: &Draft, saved: Option<&Saved>) -> bool {
        match saved {
            Some(saved) => saved.draft != *draft,
            None => {
                let mut examples = self.community.iter().flatten().map(|c| &c.draft);
                *draft != Draft::default() && !examples.any(|example| example == draft)
            }
        }
    }

    pub fn unsaved_changes(&self) -> bool {
        self.has_cup && self.is_work(&self.draft(), self.saved.as_ref())
    }

    /// The unsaved format that `step` opens again, if it opens one.
    fn left_work(&self, step: &UndoStep) -> Option<Work> {
        let saved = step.project.clone()?;
        let draft = inputs(&step.editor);
        self.is_work(&draft, saved.as_ref())
            .then_some(Work { draft, saved })
    }

    /// The open format after each unsaved format that Undo or Redo can still open. Empty when
    /// all work is saved.
    fn work(&self) -> Vec<Work> {
        let steps = self.past.iter().chain(self.future.iter().rev());
        let mut work: Vec<Work> = steps.filter_map(|step| self.left_work(step)).collect();
        if !work.is_empty() || self.unsaved_changes() {
            work.push(Work {
                draft: self.draft(),
                saved: self.saved.clone(),
            });
        }
        work
    }

    /// Keeps the unsaved work on this device after a short pause in the edits.
    pub(super) fn keep_work(&mut self) {
        let work = self.work();
        let versions = self.versions.clone();
        let id = versions.works.fetch_add(1, Ordering::SeqCst) + 1;
        self.spawn(
            move || {
                std::thread::sleep(std::time::Duration::from_millis(300));
                write_work(&versions, id, &work)
            },
            |s, kept, _| {
                if let Err(e) = kept {
                    s.notice = e;
                }
            },
        );
    }

    /// Keeps the unsaved work before the app quits.
    pub fn quit(&mut self) {
        if self.unkept || self.versions.works.load(Ordering::SeqCst) > 0 {
            let id = self.versions.works.fetch_add(1, Ordering::SeqCst) + 1;
            if let Err(e) = write_work(&self.versions, id, &self.work()) {
                eprintln!("studio: {e}");
            }
        }
    }

    /// Opens the work that the last session kept. Undo returns to the saved rules, then to each
    /// format that the designer left.
    pub(super) fn restore(&mut self, mut work: Vec<Work>) {
        let Some(open) = work.pop() else { return };
        self.open_format(open.draft, None);
        self.saved = open.saved;
        self.past = work
            .into_iter()
            .map(|w| UndoStep {
                editor: edit(&w.draft),
                project: Some(w.saved),
            })
            .collect();
        if self.unsaved_changes() {
            if let Some(saved) = &self.saved {
                self.past.push(UndoStep {
                    editor: edit(&saved.draft),
                    project: None,
                });
            }
            self.notice = "Studio restored your unsaved changes.".into();
        } else if let Some(left) = self.past.last() {
            self.left_unsaved(left.editor.draft.name.clone());
        }
    }

    pub fn dismiss_notice(&mut self) {
        self.notice.clear();
        self.notice_undo = false;
    }

    /// Tells that the format `name` closed with unsaved changes.
    fn left_unsaved(&mut self, name: String) {
        let name = if name.trim().is_empty() {
            "The last cup".into()
        } else {
            name
        };
        self.notice = format!("{name} has unsaved changes. Undo opens it again.");
        self.notice_undo = true;
    }

    /// Takes `editor` as the rules, as a step that Undo reverses.
    pub fn change(&mut self, editor: Editor, cross_project: bool) {
        let step = self.undo_step(cross_project);
        self.invalidate(editor);
        // A step with an unsaved format stays: no other place has that work.
        let others: Vec<usize> = (0..self.past.len())
            .filter(|&i| self.left_work(&self.past[i]).is_none())
            .collect();
        if others.len() > 99 {
            self.past.remove(others[0]);
        }
        self.past.push(step);
        // Redo ends here, so Undo opens its unsaved formats after all the older steps.
        let mut left = std::mem::take(&mut self.future);
        left.retain(|step| self.left_work(step).is_some());
        self.past.splice(0..0, left.into_iter().rev());
    }

    /// An edit of the rule pane.
    pub fn edit_rules(&mut self, editor: Editor) {
        if !self.updates.open {
            self.change(editor, false);
        }
    }

    /// The designer typed in the format name field.
    pub fn renamed(&mut self) {
        let mut editor = self.editor.clone();
        editor.draft.name = self.name.text.clone();
        self.type_name(Naming::Cup, editor);
    }

    /// Takes `editor` after a letter in the name field of `what`.
    pub(super) fn type_name(&mut self, what: Naming, editor: Editor) {
        if self.renaming == Some(what) {
            self.invalidate(editor);
        } else {
            self.edit_rules(editor);
        }
        self.renaming = Some(what);
    }

    pub fn new_format(&mut self) {
        if self.cannot_switch() {
            return;
        }
        self.screen = Screen::League;
        self.sidebar.open = true;
        self.library = None;
        // The rule pane and the Pokémon details stay, so Return to draft shows them again.
        self.open_select = None;
    }

    /// Opens the format of the setup, and clears the setup for the next one.
    pub fn create_format(&mut self) {
        if self.cannot_open_format() {
            return;
        }
        let setup = std::mem::replace(&mut self.setup, blank());
        set_text(&mut self.setup_name, "");
        self.open_format(named(&setup), None);
    }

    pub fn back_to_leagues(&mut self) {
        self.screen = Screen::League;
    }

    pub fn resume(&mut self) {
        if self.has_cup {
            self.screen = Screen::Workspace;
        }
    }

    /// Shows the setup of `draft` and counts its eligible forms.
    pub fn choose_setup(&mut self, draft: Draft) {
        self.setup_id += 1;
        self.screen = Screen::Setup;
        set_text(&mut self.setup_name, &draft.name);
        self.setup = draft.clone();
        self.eligible = None;
        self.setup_error.clear();
        let id = self.setup_id;
        self.spawn(
            move || studio_formats::eligible(&named(&draft)).map(|list| list.len()),
            move |s, count, _| {
                if id == s.setup_id {
                    (s.eligible, s.setup_error) = match count {
                        Ok(count) => (Some(count), String::new()),
                        Err(e) => (None, e),
                    };
                }
            },
        );
    }

    /// The designer typed in the setup's name field.
    pub fn setup_renamed(&mut self) {
        self.setup.name = self.setup_name.text.clone();
    }

    /// Applies the saved appearance, unless the designer already picked one.
    pub(super) fn load_theme(&mut self) {
        self.spawn(
            || Ok(saved_theme(&rune::prefs::Prefs::open(APP_ID))?),
            |s, theme, _| {
                if s.versions.theme_saves.load(Ordering::SeqCst) == 0 {
                    (s.theme, s.theme_error) = match theme {
                        Ok(theme) => (theme, String::new()),
                        Err(e) => (Appearance::System, e),
                    };
                    s.place_panes();
                }
            },
        );
    }

    /// Applies `theme` and saves it. Saves run one at a time, and a pick that a newer pick
    /// replaced is not saved.
    pub fn set_theme(&mut self, theme: Appearance) {
        self.theme = theme;
        self.theme_error.clear();
        self.place_panes();
        let id = self.versions.theme_saves.fetch_add(1, Ordering::SeqCst) + 1;
        let versions = self.versions.clone();
        self.spawn(
            move || {
                static WRITE: Mutex<()> = Mutex::new(());
                let _guard = WRITE.lock().unwrap_or_else(PoisonError::into_inner);
                if versions.theme_saves.load(Ordering::SeqCst) == id {
                    rune::prefs::Prefs::open(APP_ID)
                        .set("appearance", theme.label())
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            },
            move |s, saved, _| {
                if s.versions.theme_saves.load(Ordering::SeqCst) == id {
                    s.theme_error = saved.err().unwrap_or_default();
                }
            },
        );
    }

    /// Loads the species list of the species search. A name that two forms share shows their IDs.
    pub(super) fn load_pokemon(&mut self) {
        self.spawn(
            || {
                let gm = studio_formats::snapshot()?;
                Ok::<_, String>(
                    gm.pokemon
                        .iter()
                        .map(|p| Pokemon {
                            id: p.species_id.clone(),
                            name: studio_formats::form_name(&p.species_id),
                            types: p
                                .types
                                .iter()
                                .filter(|t| t.as_str() != "none")
                                .map(|t| t.as_str().to_owned())
                                .collect(),
                        })
                        .collect::<Vec<_>>(),
                )
            },
            |s, pokemon, _| s.pokemon = pokemon.unwrap_or_default(),
        );
    }

    pub fn undo(&mut self) {
        let Some(target) = self.past.last().cloned() else {
            return;
        };
        if self.saving || self.sheet_open() {
            return;
        }
        let back = self.undo_step(target.project.is_some());
        self.invalidate(target.editor);
        if let Some(project) = target.project {
            self.saved = project;
            self.return_to_format();
        }
        self.past.pop();
        self.future.insert(0, back);
        self.show_team_name();
    }

    pub fn redo(&mut self) {
        if self.future.is_empty() || self.saving || self.sheet_open() {
            return;
        }
        let mut rest = std::mem::take(&mut self.future);
        let target = rest.remove(0);
        self.change(target.editor, target.project.is_some());
        if let Some(project) = target.project {
            self.saved = project;
            self.return_to_format();
        }
        self.future = rest;
        self.show_team_name();
    }

    /// Saves the rules as a revision of the open format, or as a new format.
    pub fn save(&mut self, as_new: bool) {
        if self.saving || self.sheet_open() {
            return;
        }
        self.saving = true;
        self.save_error.clear();
        let draft = self.draft();
        let from = self.saved.clone().filter(|_| !as_new);
        self.spawn(
            {
                let draft = draft.clone();
                move || {
                    let library = Revisions::open()?;
                    match from {
                        Some(from) => library.save_edits(&draft, &from),
                        None => library.save(&draft, None),
                    }
                }
            },
            move |s, id, _| {
                s.saving = false;
                match id {
                    Ok(id) => {
                        s.saved = Some(Saved { id, draft });
                        s.renaming = None;
                        s.unkept = true;
                        s.list_revisions();
                    }
                    Err(e) => s.save_error = e,
                }
            },
        );
    }

    /// Reads the local revisions.
    pub fn list_revisions(&mut self) {
        self.spawn(
            || Revisions::open()?.history(),
            |s, revisions, _| match revisions {
                Ok(revisions) => s.revisions = Some(revisions),
                Err(e) => s.library_error = e,
            },
        );
    }

    /// Opens the Formats and history sheet.
    pub fn open_history(&mut self) {
        if self.cannot_switch() || self.library.is_some() {
            return;
        }
        self.library = Some(Library::Local);
        self.format_preview = None;
        set_text(&mut self.link, "");
        self.library_error.clear();
        self.revisions = None;
        set_text(&mut self.project_search, "");
        self.exchange.clear();
        self.go_search = None;
        self.list_revisions();
    }

    /// Asks to delete the format of revision `id`, with all its revisions.
    pub fn ask_delete(&mut self, id: &str) {
        let blocked = self.deletion.is_some() || self.cannot_switch() || self.library.is_some();
        let Some(revisions) = &self.revisions else {
            return;
        };
        let Some(revision) = revisions.iter().find(|r| r.id == id) else {
            return;
        };
        if blocked {
            return;
        }
        let roots = project_roots(revisions);
        let root = roots.get(id);
        let ids = revisions
            .iter()
            .filter(|r| roots.get(&r.id) == root)
            .map(|r| r.id.clone())
            .collect();
        self.deletion = Some(Deletion {
            name: revision.draft.name.clone(),
            id: id.to_owned(),
            ids,
            busy: false,
            error: String::new(),
        });
    }

    /// Closes the delete confirmation, unless the deletion runs.
    pub fn cancel_delete(&mut self) {
        if !self.deletion.as_ref().is_some_and(|d| d.busy) {
            self.deletion = None;
        }
    }

    pub fn confirm_delete(&mut self) {
        let Some(d) = &mut self.deletion else { return };
        if d.busy {
            return;
        }
        d.busy = true;
        d.error.clear();
        let id = d.id.clone();
        self.spawn(
            move || Revisions::open()?.delete_project(&id),
            |s, deleted, _| match deleted {
                Ok(_) => s.deleted(),
                Err(e) => {
                    if let Some(d) = &mut s.deletion {
                        d.busy = false;
                        d.error = format!("Delete failed. {e}");
                    }
                }
            },
        );
    }

    /// The format is gone. When it was open, Studio opens the unsaved format that the designer
    /// left before it, or returns to the league list.
    fn deleted(&mut self) {
        let ids = self.deletion.take().map(|d| d.ids).unwrap_or_default();
        if self.saved.as_ref().is_some_and(|s| ids.contains(&s.id)) {
            let gone = |w: &Work| w.saved.as_ref().is_some_and(|s| ids.contains(&s.id));
            let mut left = self.work();
            left.retain(|w| !gone(w));
            self.invalidate(edit(&blank()));
            self.drop_results();
            self.screen = Screen::League;
            self.has_cup = false;
            self.saved = None;
            self.past.clear();
            self.future.clear();
            self.run = None;
            self.previous = None;
            self.pinned = None;
            self.sidebar.open = true;
            self.review_changed();
            self.restore(left);
        }
        if let Some(revisions) = &mut self.revisions {
            revisions.retain(|r| !ids.contains(&r.id));
        }
        self.list_revisions();
    }

    /// True while a format cannot replace the open one. The question about what PvPRank accepts
    /// ends when the rules change, so it does not count.
    pub fn cannot_open_format(&self) -> bool {
        let p = &self.publication;
        self.saving || self.job == Some(Job::Optimize) || p.busy && p.asking.is_none()
    }

    /// Removes the results and the choices of the format that was open.
    fn clear_view(&mut self) {
        self.drop_results();
        self.run = None;
        self.previous = None;
        self.tab = Tab::Rankings;
        self.show_all_forms();
        self.selected.clear();
        self.details = false;
        self.board = Board::default();
        self.search_options = Options::default();
        self.never_ban_error.clear();
        set_text(&mut self.never_ban, "");
        set_text(&mut self.species_search, "");
        self.species_kind_picked(SpeciesList::Bans);
        self.type_filter = TypeFilter::Types;
        self.rule_section = None;
        self.open_team_item(None);
    }

    /// Ranks the format that Undo or Redo opened again.
    fn return_to_format(&mut self) {
        self.clear_view();
        self.pinned = None;
        self.review_changed();
        self.rank(self.draft());
    }

    pub fn duplicate(&mut self) {
        let mut copy = self.draft();
        copy.name.push_str(" copy");
        let run = self.run.clone().and_then(|mut run| {
            run.draft.name.clone_from(&copy.name);
            // Shield and board callbacks identify the open report by its address.
            (self.job.is_none()
                && self.error.is_empty()
                && !self.comparing_shields
                && !self.board.loading
                && run.draft == copy
                // A team edit can reach the run at completion without validation.
                && copy.validate(&studio_formats::data().gm).is_ok())
            .then_some(run)
        });
        self.open(copy, None, run);
    }

    /// Opens `draft` in the workspace and ranks it: a saved revision `id`, or a new local draft.
    pub fn open_format(&mut self, draft: Draft, id: Option<String>) {
        self.open(draft, id, None);
    }

    fn open(&mut self, draft: Draft, id: Option<String>, duplicate: Option<Run>) {
        if self.cannot_open_format() {
            return;
        }
        let had_cup = self.has_cup;
        let previous = if id.is_some() {
            self.previous_run(&draft)
        } else {
            None
        };
        let left = self.unsaved_changes().then(|| self.draft().name);
        self.change(edit(&draft), true);
        self.clear_view();
        self.screen = Screen::Workspace;
        self.has_cup = true;
        if !had_cup {
            self.past.clear();
        }
        self.library = None;
        self.exchanging = false;
        self.previous = previous;
        if id.is_none() {
            self.pinned = None;
        }
        self.inspector.open = true;
        self.saved = id.clone().map(|id| Saved {
            id,
            draft: draft.clone(),
        });
        if let Some(name) = left {
            self.left_unsaved(name);
        }
        if let Some(run) = duplicate {
            self.show_report(run.report, run.time, None);
        } else {
            self.review_changed();
            self.rank(draft);
        }
        if id.is_some() {
            self.list_revisions();
        }
    }

    /// Closes the Formats and history sheet or the rule tools.
    pub fn close_sheet(&mut self) {
        if !(self.checking || self.exchanging) {
            self.library = None;
            self.tool = None;
        }
    }

    /// Opens a section of the rule pane (`None` returns to the overview) and moves the focus.
    pub fn open_rule_section(&mut self, section: Option<RuleSection>, tx: &mut Tx) {
        tx.focus(focus_rule(self.rule_section, section), false);
        self.renaming = None;
        self.rule_section = section;
    }

    pub fn choose_moves(&mut self, moves: Option<MoveOverride>) {
        self.editing_moves = moves;
    }

    /// Opens the rule tools on the Eligibility tab, with the level cap and advanced rules.
    pub fn open_tools(&mut self) {
        if self.sheet_open() {
            return;
        }
        self.tool = Some(ToolTab::Eligibility);
        self.result = None;
        set_text(
            &mut self.level_cap,
            &self.editor.draft.level_cap.to_string(),
        );
        set_text(&mut self.advanced_json, &advanced_json(&self.editor.draft));
    }

    pub fn tool_tab(&mut self, tab: ToolTab) {
        if !self.checking {
            self.tool = Some(tab);
            self.result = None;
        }
    }

    /// The designer typed in a rule tool field.
    pub fn tool_edited(&mut self) {
        self.result = None;
    }

    /// Runs the check of the open rule tool.
    pub fn check_rules(&mut self) {
        let Some(tool) = self.tool else { return };
        if self.checking {
            return;
        }
        self.checking = true;
        self.result = None;
        let editor = self.editor.clone();
        let fields = [
            &self.form_id,
            &self.roster_ids,
            &self.selected_ids,
            &self.level_cap,
            &self.advanced_json,
        ]
        .map(|e| e.text.clone());
        self.spawn(
            move || Ok(check(tool, editor, fields)),
            |s, checked, _| {
                s.checking = false;
                match checked.unwrap_or_else(failed) {
                    Checked::Result(result) => s.result = Some(result),
                    Checked::Applied(editor, count) => {
                        if inputs(&editor) != s.draft() {
                            s.change(*editor, false);
                        }
                        s.result = Some(CheckResult {
                            title: format!(
                                "Rules applied  ·  {} eligible forms",
                                crate::ui::count(count)
                            ),
                            lines: vec![],
                            ok: true,
                        });
                    }
                }
            },
        );
    }
}

enum Checked {
    Result(CheckResult),
    /// The advanced rules apply: the new rules and their eligible forms.
    Applied(Box<Editor>, usize),
}

fn failed(message: impl Into<String>) -> Checked {
    Checked::Result(CheckResult {
        title: "Check failed".into(),
        ok: false,
        lines: vec![message.into()],
    })
}

/// The check of rule tool `tool`. `fields` are the form ID, roster, selected team, level cap
/// and advanced JSON.
fn check(tool: ToolTab, editor: Editor, fields: [String; 5]) -> Checked {
    let [form, roster, selected, level, json] = fields;
    let draft = inputs(&editor);
    match tool {
        ToolTab::Eligibility => {
            match studio_formats::explain(&draft, &form.trim().to_lowercase()) {
                Ok(e) => Checked::Result(CheckResult {
                    title: format!(
                        "{} ({})  ·  {}",
                        e.name,
                        e.id,
                        if e.eligible { "Eligible" } else { "Excluded" }
                    ),
                    ok: e.eligible,
                    lines: e.reasons,
                }),
                Err(e) => failed(e),
            }
        }
        ToolTab::Roster => {
            match studio_formats::check_roster(&draft, &ids(&roster), &ids(&selected)) {
                Ok(r) => {
                    let mut lines = r.violations;
                    lines.extend(
                        r.members.iter().filter(|_| r.points > 0.0).map(|m| {
                            format!("{}  ·  {}", m.name, crate::ui::plain_number(m.points))
                        }),
                    );
                    Checked::Result(CheckResult {
                        title: format!(
                            "{}  ·  Points {}",
                            if r.legal {
                                "Legal roster"
                            } else {
                                "Illegal roster"
                            },
                            crate::ui::plain_number(r.points)
                        ),
                        ok: r.legal,
                        lines,
                    })
                }
                Err(e) => failed(e),
            }
        }
        ToolTab::Advanced => advanced(editor, &level, &json),
    }
}

/// Reads a number as a designer types it: decimal, exponent, or an unsigned `0x`, `0o` or `0b`
/// integer.
fn number(text: &str) -> Option<f64> {
    let radix = |prefix: [&str; 2], base| {
        prefix.iter().find_map(|p| text.strip_prefix(p)).map(|d| {
            (!d.is_empty() && d.chars().all(|c| c.is_digit(base)))
                .then(|| u64::from_str_radix(d, base).ok())
                .flatten()
                .map(|n| n as f64)
        })
    };
    radix(["0x", "0X"], 16)
        .or_else(|| radix(["0o", "0O"], 8))
        .or_else(|| radix(["0b", "0B"], 2))
        .unwrap_or_else(|| text.parse::<f64>().ok().filter(|n| n.is_finite()))
}

/// Writes each whole JSON number, such as `2.0`, as an integer, so integer rule fields accept it.
fn whole_numbers(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9.0e15 => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(whole_numbers).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (k, whole_numbers(v)))
                .collect(),
        ),
        other => other,
    }
}

/// Applies a level cap and advanced JSON to the rules.
fn advanced(editor: Editor, level: &str, json: &str) -> Checked {
    let level = level.trim();
    let level = if level.is_empty() {
        Some(0.0)
    } else {
        number(level)
    };
    let Some(level) = level.filter(|l| l.fract() == 0.0 && (1.0..=51.0).contains(l)) else {
        return failed("Enter a whole number between 1 and 51.");
    };
    let json = json.trim();
    let value: serde_json::Value =
        match serde_json::from_str(if json.is_empty() { "{}" } else { json }) {
            Ok(v) => v,
            Err(e) => return failed(format!("Invalid JSON. {e}")),
        };
    let Some(object) = value.as_object() else {
        return failed("Use a JSON object for advanced rules.");
    };
    let mut next = editor;
    next.draft.level_cap = level as i32;
    next.draft.advanced = if object.is_empty() {
        None
    } else {
        match serde_json::from_value(whole_numbers(value.clone())) {
            Ok(a) => Some(a),
            Err(e) => return failed(e.to_string()),
        }
    };
    match studio_formats::eligible(&inputs(&next)) {
        Ok(list) => Checked::Applied(Box::new(next), list.len()),
        Err(e) => failed(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::tests::studio;

    fn cup(name: &str) -> Draft {
        Draft {
            name: name.into(),
            shadows: false,
            ..Draft::default()
        }
    }

    fn type_name(s: &mut Studio, letters: &str) {
        for c in letters.chars() {
            let name = format!("{}{c}", s.name.text);
            set_text(&mut s.name, &name);
            s.renamed();
        }
    }

    #[test]
    fn duplicate_keeps_the_report_and_time_but_starts_a_separate_draft() {
        let mut s = studio();
        let draft = Draft::default();
        let report = Arc::new(studio_analysis::analyze(&draft).unwrap());
        s.open_format(draft.clone(), Some("1".into()));
        s.ranked(s.version, report.clone(), None);
        s.run.as_mut().unwrap().time = "09:10:11".into();
        s.previous = s.run.clone();
        s.pinned = s.run.clone();
        s.inspect(report.rows[1].id.clone());
        s.toggle_core(&report.rows[1].id);
        type_name(&mut s, "!");

        s.duplicate();
        assert_eq!(s.job, None);
        let run = s.run.as_ref().unwrap();
        assert!(Arc::ptr_eq(&report, &run.report));
        assert_eq!(run.time, "09:10:11");
        assert_eq!(run.draft, s.draft());
        assert_eq!(run.draft.name, "Willpower Cup! copy");
        assert!(s.previous.is_none() && s.pinned.is_none() && s.saved.is_none());
        assert!(s.board.core.is_empty() && !s.details);
        assert_eq!(s.selected, report.rows[0].id);
        assert!(s.notice_undo && s.unsaved_changes());
        assert_eq!(s.work().len(), 2);

        s.undo();
        assert_eq!(s.draft().name, "Willpower Cup!");
        assert_eq!(
            s.saved,
            Some(Saved {
                id: "1".into(),
                draft
            })
        );
        assert!(s.run.is_none() && s.job == Some(Job::Analyze));
    }

    #[test]
    fn duplicate_ranks_again_if_the_report_cannot_follow_the_copy() {
        let report = Arc::new(studio_analysis::analyze(&Draft::default()).unwrap());
        let check = |change: fn(&mut Studio)| {
            let mut s = studio();
            s.editor = edit(&Draft::default());
            s.has_cup = true;
            s.ranked(s.version, report.clone(), None);
            change(&mut s);
            s.duplicate();
            assert_eq!(s.draft().name, "Willpower Cup copy");
            assert!(s.run.is_none() && s.job == Some(Job::Analyze));
        };
        check(|s| s.run = None);
        check(|s| s.job = Some(Job::Analyze));
        check(|s| s.error = "Analysis failed.".into());
        check(|s| s.comparing_shields = true);
        check(|s| s.board.loading = true);
        check(|s| s.editor.draft.shields = 0);
        check(|s| s.edit_team(|team| team.unique_dex = true));
        check(|s| {
            // An invalid team edit can arrive while the battles run.
            s.edit_team(|team| team.factions.push(vec![]));
            let report = s.run.as_ref().unwrap().report.clone();
            s.ranked(s.version, report, None);
        });
    }

    #[test]
    fn a_format_opens_without_the_results_and_the_choices_of_the_format_before() {
        let mut s = studio();
        let mountain = Draft {
            name: "Mountain Cup".into(),
            types: vec!["rock".into()],
            ..Draft::default()
        };
        s.open_format(Draft::default(), None);
        let leave = |s: &mut Studio| {
            let report = Arc::new(studio_analysis::analyze(&s.draft()).unwrap());
            s.ranked(s.version, report, None);
            s.toggle_core("medicham");
            s.rule_section = Some(RuleSection::Team);
            s.open_team_item(Some(TeamItem::Limit(0)));
        };
        let clean = |s: &Studio| {
            s.run.is_none()
                && s.previous.is_none()
                && s.board.core.is_empty()
                && s.team.open.is_none()
                && s.job == Some(Job::Analyze)
        };
        leave(&mut s);
        s.open_format(mountain, None);
        assert!(clean(&s));
        leave(&mut s);
        s.undo();
        assert_eq!(s.draft().name, "Willpower Cup");
        assert!(clean(&s));
        leave(&mut s);
        s.redo();
        assert_eq!(s.draft().name, "Mountain Cup");
        assert!(clean(&s));
    }

    #[test]
    fn a_format_with_unsaved_changes_is_one_undo_away() {
        let mut s = studio();
        s.open_format(cup("First"), None);
        assert!(s.unsaved_changes());
        s.open_format(cup("Second"), None);
        assert!(s.notice.starts_with("First has unsaved changes."));
        assert!(s.notice_undo);
        s.undo();
        assert_eq!(s.draft(), cup("First"));
        assert!(!s.notice_undo && s.notice.is_empty());

        // A saved format closes without a message.
        let mut s = studio();
        s.open_format(cup("First"), Some("1".into()));
        assert!(!s.unsaved_changes());
        s.open_format(cup("Second"), None);
        assert!(s.notice.is_empty());
    }

    #[test]
    fn the_next_session_has_the_work_of_the_last() {
        let mut s = studio();
        assert!(s.work().is_empty());
        s.open_format(cup("First"), None);
        s.open_format(cup("Second"), Some("2".into()));
        // More edits than Undo keeps do not push the unsaved format out.
        for i in 0..120 {
            let mut editor = s.editor.clone();
            editor.draft.shields = i % 3;
            s.edit_rules(editor);
        }
        type_name(&mut s, "!");

        let mut next = studio();
        next.restore(s.work());
        assert_eq!(next.draft(), s.draft());
        assert_eq!(next.saved, s.saved);
        assert!(next.unsaved_changes() && next.screen == Screen::Workspace);
        assert_eq!(next.notice, "Studio restored your unsaved changes.");
        next.undo();
        assert_eq!(next.draft(), cup("Second"));
        assert!(!next.unsaved_changes());
        next.undo();
        assert_eq!((next.draft(), next.saved.clone()), (cup("First"), None));

        // The deletion of the open format keeps the unsaved format.
        s.deletion = Some(Deletion {
            id: "2".into(),
            name: "Second".into(),
            ids: vec!["2".into()],
            busy: true,
            error: String::new(),
        });
        s.deleted();
        assert_eq!((s.draft(), s.saved.clone()), (cup("First"), None));

        // All work is saved: the next session starts as usual.
        let mut s = studio();
        s.open_format(cup("Second"), Some("2".into()));
        assert!(s.work().is_empty());
    }

    #[test]
    fn an_edit_keeps_each_unsaved_format_and_the_undo_limit_of_the_edits() {
        let mut s = studio();
        for i in 0..=100 {
            s.open_format(cup(&format!("Cup {i}")), None);
        }
        for i in 0..120 {
            let mut editor = s.editor.clone();
            editor.draft.shields = i % 3;
            s.edit_rules(editor);
        }
        let names: Vec<String> = s.work().into_iter().map(|w| w.draft.name).collect();
        let opened: Vec<String> = (0..=100).map(|i| format!("Cup {i}")).collect();
        assert_eq!(names, opened);
        let edits = s.past.iter().filter(|step| step.project.is_none());
        assert_eq!(edits.count(), 100);

        // A saved format has no work to lose, so its step counts as an edit.
        let mut s = studio();
        s.open_format(cup("First"), None);
        for i in 0..=120 {
            s.open_format(cup("Saved"), Some(i.to_string()));
        }
        assert_eq!(s.past.len(), 101);
        assert_eq!(s.work()[0].draft, cup("First"));
    }

    #[test]
    fn an_edit_after_undo_keeps_the_unsaved_formats_that_redo_opened() {
        let mut s = studio();
        for name in ["A", "B", "C"] {
            s.open_format(cup(name), None);
        }
        s.undo();
        s.undo();
        s.redo();
        s.undo();
        let mut editor = s.editor.clone();
        editor.draft.shields = 0;
        s.edit_rules(editor.clone());
        let names =
            |s: &Studio| -> Vec<String> { s.work().into_iter().map(|w| w.draft.name).collect() };
        assert_eq!(names(&s), ["C", "B", "A"]);
        assert!(s.future.is_empty());

        // Undo reverses the edit, then opens the other formats.
        s.undo();
        assert_eq!(s.draft(), cup("A"));
        s.undo();
        assert_eq!(s.draft(), cup("B"));
        s.undo();
        assert_eq!(s.draft(), cup("C"));
        for _ in 0..3 {
            s.redo();
        }
        assert_eq!(s.draft(), inputs(&editor));
        assert_eq!(names(&s), ["C", "B", "A"]);
    }

    #[test]
    fn a_format_opens_while_studio_asks_what_pvprank_accepts() {
        let mut s = studio();
        s.open_format(cup("First"), None);
        s.exchanging = true;
        s.publication.busy = true;
        s.publication.asking = Some(s.version);
        s.open_format(cup("Imported"), None);
        assert_eq!(s.draft(), cup("Imported"));
        assert!(!s.exchanging && !s.publication.busy);

        // A request to PvPRank still keeps the open format.
        s.publication.busy = true;
        s.open_format(cup("Other"), None);
        assert_eq!(s.draft(), cup("Imported"));
    }

    #[test]
    fn a_rename_is_one_undo_step_and_keeps_the_results() {
        let mut s = studio();
        s.open_format(cup("Cup"), Some("1".into()));
        let version = s.version;
        type_name(&mut s, " one");
        assert_eq!((s.draft().name.as_str(), s.past.len()), ("Cup one", 1));
        assert_eq!(s.version, version);
        s.undo();
        assert_eq!(s.draft().name, "Cup");
        assert_eq!(s.version, version);

        // Another edit ends the rename, and a rule that changes the results ends the run.
        type_name(&mut s, " a");
        let mut editor = s.editor.clone();
        editor.draft.shadows = true;
        s.edit_rules(editor);
        type_name(&mut s, "b");
        assert_eq!(s.past.len(), 3);
        assert_ne!(s.version, version);
    }

    #[test]
    fn new_format_keeps_the_setup_until_it_opens() {
        let mut s = studio();
        s.choose_setup(cup("My setup"));
        s.new_format();
        assert_eq!(s.setup, cup("My setup"));
        s.create_format();
        assert_eq!(s.draft(), cup("My setup"));
        assert_eq!(s.setup, blank());
    }

    #[test]
    fn a_panic_ends_its_task_with_an_error_and_the_next_job_runs() {
        let stopped = compute::<()>(|| panic!("broken matrix"));
        assert_eq!(
            stopped.unwrap_err(),
            "An internal error stopped the task: broken matrix. Try again."
        );
        let stopped = caught::<()>(|| panic!("row {}", 3));
        assert_eq!(
            stopped.unwrap_err(),
            "An internal error stopped the task: row 3. Try again."
        );
        assert_eq!(compute(|| Ok(7)), Ok(7));
    }

    #[test]
    fn a_truncated_preferences_file_shows_the_appearance_error() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("prefs.json");
        let open = || rune::prefs::Prefs::at(&path);
        assert_eq!(saved_theme(&open()), Ok(Appearance::System));
        open().set("appearance", "Dark").unwrap();
        assert_eq!(saved_theme(&open()), Ok(Appearance::Dark));
        open().set("appearance", "Sepia").unwrap();
        assert!(saved_theme(&open()).is_err());
        std::fs::write(&path, r#"{"appearance": "Da"#).unwrap();
        assert!(saved_theme(&open()).is_err());
        assert!(folder.path().join("prefs.json.bad").exists());
        // A new pick replaces the error.
        open().set("appearance", "Light").unwrap();
        assert_eq!(saved_theme(&open()), Ok(Appearance::Light));
    }

    #[test]
    fn advanced_rules_check_the_level_cap() {
        let editor = edit(&Draft::default());
        for level in ["0", "52", "1.5", "x", "", "+0x28", "-0x28", "0x+28"] {
            let Checked::Result(r) = advanced(editor.clone(), level, "") else {
                panic!("{level}")
            };
            assert_eq!(r.lines, ["Enter a whole number between 1 and 51."]);
        }
        let Checked::Result(r) = advanced(editor.clone(), "50", "[]") else {
            panic!()
        };
        assert_eq!(r.lines, ["Use a JSON object for advanced rules."]);
        let Checked::Applied(next, count) = advanced(editor, " 41 ", "{}") else {
            panic!()
        };
        assert_eq!(
            (next.draft.level_cap, next.draft.advanced.is_none()),
            (41, true)
        );
        assert!(count > 0);
    }

    #[test]
    fn advanced_rules_take_numbers_as_the_old_editor_did() {
        let editor = edit(&Draft::default());
        for (level, cap) in [
            ("0x28", 40),
            ("4e1", 40),
            ("40.0", 40),
            ("+40", 40),
            ("0b101000", 40),
        ] {
            let Checked::Applied(next, _) = advanced(editor.clone(), level, "") else {
                panic!("{level}")
            };
            assert_eq!(next.draft.level_cap, cap, "{level}");
        }
        let json = r#"{"roster":{"limits":[{"filter":{"type":"dark"},"max":2.0}]}}"#;
        let Checked::Applied(next, count) = advanced(editor.clone(), "50", json) else {
            panic!()
        };
        assert!(next.draft.advanced.is_some());
        assert!(count > 0);
        // A number with a fraction still fails where the rule needs a whole number.
        let json = r#"{"roster":{"limits":[{"filter":{"type":"dark"},"max":2.5}]}}"#;
        assert!(matches!(advanced(editor, "50", json), Checked::Result(r) if !r.ok));
    }
}
