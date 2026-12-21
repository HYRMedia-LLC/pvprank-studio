//! The open format: new formats, rule edits, undo, saved revisions, deletion and rule tools.

use rune::Tx;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};
use studio_formats::{Draft, MoveOverride};
use studio_library::Library as Revisions;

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

    pub(super) fn previous_run(&self, draft: &Draft) -> Option<Run> {
        match &self.run {
            Some(run) if run.draft != *draft => Some(run.clone()),
            _ => self.previous.clone(),
        }
    }

    fn undo_step(&self, cross_project: bool) -> UndoStep {
        UndoStep {
            editor: self.editor.clone(),
            project: cross_project.then(|| self.saved.clone()),
        }
    }

    /// Takes `editor` as the rules. Results, proposals and messages of the old rules go.
    fn invalidate(&mut self, editor: Editor) {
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
        p.confirming = false;
        p.error.clear();
        set_text(&mut self.name, &editor.draft.name);
        self.editor = editor;
        self.applied_trial = None;
        self.editing_moves = None;
        self.exchange.clear();
        self.next_version();
        self.job = None;
        self.suggestions = None;
        self.progress = None;
        self.stopping = false;
        self.error.clear();
        self.save_error.clear();
    }

    /// Takes `editor` as the rules, as a step that Undo reverses.
    pub fn change(&mut self, editor: Editor, cross_project: bool) {
        let step = self.undo_step(cross_project);
        self.invalidate(editor);
        if self.past.len() > 99 {
            self.past.drain(..self.past.len() - 99);
        }
        self.past.push(step);
        self.future.clear();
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
        self.edit_rules(editor);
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
        self.setup = blank();
        set_text(&mut self.setup_name, "");
        self.setup_error.clear();
        self.eligible = None;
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
                let mut pokemon: Vec<Pokemon> = gm
                    .pokemon
                    .iter()
                    .map(|p| Pokemon {
                        id: p.species_id.clone(),
                        name: p.species_name.clone(),
                        types: p
                            .types
                            .iter()
                            .filter(|t| t.as_str() != "none")
                            .map(|t| t.as_str().to_owned())
                            .collect(),
                    })
                    .collect();
                let mut counts = HashMap::<String, usize>::new();
                for p in &pokemon {
                    *counts.entry(p.name.clone()).or_default() += 1;
                }
                for p in &mut pokemon {
                    if counts[&p.name] > 1 {
                        p.name = format!("{} ({})", p.name, p.id);
                    }
                }
                Ok::<_, String>(pokemon)
            },
            |s, pokemon, _| s.pokemon = pokemon.unwrap_or_default(),
        );
    }

    pub fn species_kind_picked(&mut self, kind: SpeciesKind) {
        self.species_kind = kind;
        set_text(&mut self.species_search, "");
        self.species_index = 0;
    }

    /// Bans the species `id`, or lifts its ban (an exception, on the Exceptions tab).
    pub fn toggle_species(&mut self, id: &str) {
        let mut editor = self.editor.clone();
        let field = match self.species_kind {
            SpeciesKind::Bans => &mut editor.bans,
            SpeciesKind::Exceptions => &mut editor.exceptions,
        };
        let mut list = ids(field);
        if list.iter().any(|item| item == id) {
            list.retain(|item| item != id);
        } else {
            list.push(id.to_owned());
        }
        *field = list.join(", ");
        self.change(editor, false);
        set_text(&mut self.species_search, "");
        self.species_index = 0;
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
        }
        self.past.pop();
        self.future.insert(0, back);
    }

    pub fn redo(&mut self) {
        let Some(target) = self.future.first().cloned() else {
            return;
        };
        if self.saving || self.sheet_open() {
            return;
        }
        let rest = self.future[1..].to_vec();
        self.change(target.editor, target.project.is_some());
        if let Some(project) = target.project {
            self.saved = project;
        }
        self.future = rest;
    }

    /// Saves the rules as a revision of the open format, or as a new format.
    pub fn save(&mut self, as_new: bool) {
        if self.saving || self.sheet_open() {
            return;
        }
        self.saving = true;
        self.save_error.clear();
        let draft = self.draft();
        let parent = if as_new {
            None
        } else {
            self.saved.as_ref().map(|s| s.id.clone())
        };
        self.spawn(
            {
                let draft = draft.clone();
                move || Revisions::open()?.save(&draft, parent.as_deref())
            },
            move |s, id, _| {
                s.saving = false;
                match id {
                    Ok(id) => {
                        s.saved = Some(Saved { id, draft });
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
        set_text(&mut self.search_preview, "");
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

    /// The format is gone. When it was open, Studio returns to the league list.
    fn deleted(&mut self) {
        let ids = self.deletion.take().map(|d| d.ids).unwrap_or_default();
        if self.saved.as_ref().is_some_and(|s| ids.contains(&s.id)) {
            self.invalidate(edit(&blank()));
            self.screen = Screen::League;
            self.has_cup = false;
            self.saved = None;
            self.past.clear();
            self.future.clear();
            self.run = None;
            self.previous = None;
            self.pinned = None;
            self.setup = blank();
            set_text(&mut self.setup_name, "");
            self.sidebar.open = true;
            self.review_changed();
        }
        if let Some(revisions) = &mut self.revisions {
            revisions.retain(|r| !ids.contains(&r.id));
        }
        self.list_revisions();
    }

    /// True while a format cannot replace the open one.
    pub fn cannot_open_format(&self) -> bool {
        self.saving || self.job == Some(Job::Optimize) || self.publication.busy
    }

    /// Opens `draft` in the workspace and ranks it: a saved revision `id`, or a new local draft.
    pub fn open_format(&mut self, draft: Draft, id: Option<String>) {
        if self.cannot_open_format() {
            return;
        }
        let had_cup = self.has_cup;
        let previous = if id.is_some() {
            self.previous_run(&draft)
        } else {
            None
        };
        self.change(edit(&draft), true);
        self.screen = Screen::Workspace;
        self.has_cup = true;
        if !had_cup {
            self.past.clear();
        }
        self.library = None;
        self.exchanging = false;
        self.tab = Tab::Rankings;
        set_text(&mut self.search, "");
        self.page = 0;
        self.selected.clear();
        self.run = None;
        self.previous = previous;
        if id.is_none() {
            self.pinned = None;
        }
        self.details = false;
        self.inspector.open = true;
        self.species_kind = SpeciesKind::Bans;
        set_text(&mut self.species_search, "");
        self.species_index = 0;
        self.type_filter = TypeFilter::Types;
        self.rule_section = None;
        self.saved = id.clone().map(|id| Saved {
            id,
            draft: draft.clone(),
        });
        self.review_changed();
        self.rank(draft);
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
                Ok(r) => Checked::Result(CheckResult {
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
                    lines: r.violations,
                }),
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
