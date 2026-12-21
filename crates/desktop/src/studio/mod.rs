//! The app state. `Studio` holds the open format, its results, the window's text fields and
//! panes, and a handle that worker threads use to send their results back. Handlers call its
//! methods directly; each feature module adds the methods for its part of the window.

mod cup;
mod exchange;
mod menus;
mod publish;
mod results;
mod software;

pub use cup::advanced_json;
pub use exchange::{export_file, import_title};
pub use publish::compared;

use rune::{AppHandle, Image, KeyEvent, TextEdit, Tx};
use rune_kit::PaneState;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use studio_analysis::Report;
use studio_exchange::publication::State as Remote;
use studio_exchange::{Community, Published};
use studio_formats::{Draft, MoveOverride};
use studio_library::Revision;
use studio_optimizer::{Progress, Search};

use crate::draft::{Editor, blank, edit, inputs};
use crate::updates::Offer;

/// The id of Studio's folders and preferences.
pub const APP_ID: &str = "win.pvprank.studio";

macro_rules! choices {
    ($name:ident { $($variant:ident => $label:literal),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),* }
        // Not every list uses every helper.
        #[allow(dead_code)]
        impl $name {
            pub const ALL: &[$name] = &[$($name::$variant),*];
            pub fn label(self) -> &'static str {
                match self { $($name::$variant => $label),* }
            }
            pub fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.label() == value)
            }
        }
    };
}

choices!(Appearance { System => "System", Light => "Light", Dark => "Dark", Catppuccin => "Catppuccin" });
choices!(Tab { Rankings => "Rankings", Balance => "Balance", Optimize => "Optimize", Compare => "Compare", Meta => "Meta", Publish => "Publish" });
choices!(MatchFilter { All => "All", Losses => "Losses", Wins => "Wins", Flips => "Flips" });
choices!(Library { Local => "Local", Community => "Community", PvPRank => "PvPRank", Export => "Export", Import => "Import" });
choices!(ToolTab { Eligibility => "Eligibility", Roster => "Roster", Advanced => "Advanced" });
choices!(ImportKind { Project => "project", Pvpoke => "pvpoke", Pvprank => "pvprank" });
choices!(ExportKind {
    Rankings => "rankings", Matrix => "matrix", Rulesheet => "rulesheet", Report => "report",
    Search => "search", Licenses => "licenses", Project => "project", Pvpoke => "pvpoke",
});

impl Library {
    /// The tabs of the Formats and history sheet. Import has its own sheet.
    pub const TABS: &[Library] = &[
        Library::Local,
        Library::Community,
        Library::PvPRank,
        Library::Export,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    League,
    Setup,
    Workspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSection {
    Types,
    Name,
    Gardevoir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeFilter {
    Types,
    ExcludedTypes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Analyze,
    Optimize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeciesKind {
    Bans,
    Exceptions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishAction {
    Status,
    Stage,
    Publish,
    Disconnect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStage {
    Idle,
    Checking,
    Current,
    Available,
    Installing,
    Installed,
    RestartFailed,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub id: String,
    pub draft: Draft,
}

#[derive(Clone)]
pub struct UndoStep {
    pub editor: Editor,
    /// Present when the step crosses to another project.
    pub project: Option<Option<Saved>>,
}

/// A completed analysis and the rules it ran.
#[derive(Clone)]
pub struct Run {
    pub draft: Draft,
    pub report: Arc<Report>,
    pub time: String,
}

pub struct Deletion {
    pub id: String,
    pub name: String,
    /// Every revision of the format.
    pub ids: Vec<String>,
    pub busy: bool,
    pub error: String,
}

pub struct Updates {
    pub open: bool,
    pub previews: bool,
    pub offer: Option<Offer>,
    pub percent: u64,
    pub message: String,
    pub stage: UpdateStage,
}

impl Default for Updates {
    fn default() -> Self {
        Updates {
            open: false,
            previews: true,
            offer: None,
            percent: 0,
            message: String::new(),
            stage: UpdateStage::Idle,
        }
    }
}

/// What PvPRank accepts for the current rules.
#[derive(Clone)]
pub struct Proposal {
    /// PvPRank needs roster changes first.
    pub changes: bool,
    pub draft: Draft,
    /// The public slug of the last publication of the revision.
    pub slug: Option<String>,
}

pub struct Publication {
    pub code: String,
    pub busy: bool,
    pub error: String,
    pub confirming: bool,
    pub remote: Remote,
    pub staged: Option<String>,
    pub proposal: Option<Proposal>,
}

impl Default for Publication {
    fn default() -> Self {
        Publication {
            code: String::new(),
            busy: false,
            error: String::new(),
            confirming: false,
            remote: Remote::Disconnected,
            staged: None,
            proposal: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct AppliedTrial {
    pub edits: usize,
    pub retained_species: usize,
    pub original_species: usize,
    pub species: usize,
}

pub struct CheckResult {
    pub title: String,
    pub lines: Vec<String>,
    pub ok: bool,
}

pub struct FormatPreview {
    pub draft: Draft,
    pub count: usize,
}

pub struct Pokemon {
    pub id: String,
    pub name: String,
    pub types: Vec<String>,
}

/// What the designer asked of a pane: its width, and whether it is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub width: f32,
    pub open: bool,
}

/// A split-view pane as Rune draws it. Rune's grip and toggle change `state`; `poll` reports
/// a settled change back to the designer's `Pane`.
pub struct PaneSlot {
    pub state: PaneState,
    seen: (Pane, f32, f32),
    reported: Cell<(f32, bool)>,
}

impl PaneSlot {
    fn new(pane: Pane, min: f32, max: f32) -> Self {
        let mut state = PaneState::new(pane.width).range(min, max);
        if !pane.open {
            state = state.collapsed();
        }
        PaneSlot {
            reported: Cell::new((state.width(), state.is_open())),
            state,
            seen: (pane, min, max),
        }
    }

    /// Takes what the designer's side changed since it last set the pane.
    fn follow(&mut self, pane: Pane, min: f32, max: f32) {
        let (seen, ..) = self.seen;
        if self.seen == (pane, min, max) {
            return;
        }
        self.state = self.state.range(min, max);
        if pane.width != seen.width {
            self.state.set_width(pane.width);
        }
        if pane.open != seen.open {
            self.state.set_open(pane.open);
        }
        self.seen = (pane, min, max);
        self.reported
            .set((self.state.width(), self.state.is_open()));
    }

    /// A change of the user's, once its drag settled.
    fn unreported(&self) -> Option<Pane> {
        let now = (self.state.width(), self.state.is_open());
        (!self.state.is_resizing() && now != self.reported.get()).then(|| {
            self.reported.set(now);
            Pane {
                width: now.0,
                open: now.1,
            }
        })
    }
}

/// Puts `value` in a field the program changed. The selection stays where it was, clamped
/// into the new text, and a caret at the end stays at the end. While an input method
/// composes, the text stays its.
pub fn set_text(edit: &mut TextEdit, value: &str) {
    if edit.text == value || edit.is_composing() {
        return;
    }
    let (anchor, focus) = (edit.anchor, edit.focus);
    let at_end = anchor == focus && focus == edit.text.len();
    edit.replace_text(value);
    if !at_end {
        edit.set_selection(anchor, focus);
    }
}

pub struct Studio {
    pub handle: AppHandle<Studio>,
    pub mac: bool,
    pub width: f32,
    pub theme: Appearance,
    pub theme_error: String,
    pub screen: Screen,
    pub has_cup: bool,

    // The new-format screens.
    pub setup: Draft,
    pub setup_name: TextEdit,
    /// Counts eligibility checks, so that a late answer for older rules is dropped.
    pub setup_id: u64,
    pub eligible: Option<usize>,
    pub setup_error: String,

    // The rules of the open format.
    pub editor: Editor,
    pub name: TextEdit,
    pub past: Vec<UndoStep>,
    pub future: Vec<UndoStep>,
    pub saved: Option<Saved>,
    pub saving: bool,
    pub save_error: String,
    pub rule_section: Option<RuleSection>,
    pub type_filter: TypeFilter,
    pub pokemon: Vec<Pokemon>,
    pub species_search: TextEdit,
    pub species_kind: SpeciesKind,
    pub species_index: usize,
    pub editing_moves: Option<MoveOverride>,

    // Runs and their results. `version` counts rule changes and runs; a result for an older
    // version is dropped.
    pub version: u64,
    pub job: Option<Job>,
    pub error: String,
    pub run: Option<Run>,
    pub previous: Option<Run>,
    pub pinned: Option<Run>,
    pub tab: Tab,
    pub page: usize,
    pub search: TextEdit,
    pub round: usize,
    pub suggestions: Option<Arc<Search>>,
    pub progress: Option<Progress>,
    pub stopping: bool,
    /// The selected alternative; `None` shows the targets.
    pub trial_index: Option<usize>,
    pub show_targets: bool,
    pub applied_trial: Option<AppliedTrial>,

    // The inspector.
    pub details: bool,
    pub selected: String,
    pub opponent: String,
    pub opponent_search: TextEdit,
    pub match_filter: MatchFilter,
    pub match_page: usize,

    // Formats and history, import and export.
    pub library: Option<Library>,
    pub revisions: Option<Vec<Revision>>,
    pub library_error: String,
    pub sidebar_search: TextEdit,
    pub project_search: TextEdit,
    pub community: Option<Vec<Community>>,
    pub community_error: String,
    pub published: Option<Vec<Published>>,
    pub link: TextEdit,
    pub format_preview: Option<FormatPreview>,
    pub exchanging: bool,
    pub exchange: String,
    pub search_preview: TextEdit,
    pub deletion: Option<Deletion>,

    // Rule tools.
    pub tool: Option<ToolTab>,
    pub form_id: TextEdit,
    pub roster_ids: TextEdit,
    pub selected_ids: TextEdit,
    pub level_cap: TextEdit,
    pub advanced_json: TextEdit,
    pub checking: bool,
    pub result: Option<CheckResult>,

    // Publication.
    pub publication: Publication,
    pub slug: TextEdit,
    pub omitted: TextEdit,
    pub rank_diff: TextEdit,

    pub updates: Updates,

    // The window.
    pub sidebar: Pane,
    pub inspector: Pane,
    pub sidebar_pane: Option<PaneSlot>,
    pub inspector_pane: Option<PaneSlot>,
    /// The appearance the panes were made for: the split view is keyed by appearance.
    panes_theme: Option<Appearance>,
    /// The select whose list is open.
    pub open_select: Option<&'static str>,
    /// The decoded SVGs, by source.
    pub images: HashMap<String, Image>,
    images_ready: usize,
    menu_signature: String,
    /// The version whose optimizer search runs.
    search_running: Option<u64>,
    /// Counts update installations.
    installs: u64,
    installing: bool,
}

impl Studio {
    pub fn new(handle: AppHandle<Studio>) -> Self {
        let mut s = Studio {
            handle,
            mac: cfg!(target_os = "macos"),
            width: 1360.0,
            theme: Appearance::System,
            theme_error: String::new(),
            screen: Screen::League,
            has_cup: false,
            setup: blank(),
            setup_name: TextEdit::default(),
            setup_id: 0,
            eligible: None,
            setup_error: String::new(),
            editor: edit(&blank()),
            name: TextEdit::default(),
            past: vec![],
            future: vec![],
            saved: None,
            saving: false,
            save_error: String::new(),
            rule_section: None,
            type_filter: TypeFilter::Types,
            pokemon: vec![],
            species_search: TextEdit::default(),
            species_kind: SpeciesKind::Bans,
            species_index: 0,
            editing_moves: None,
            version: 0,
            job: None,
            error: String::new(),
            run: None,
            previous: None,
            pinned: None,
            tab: Tab::Rankings,
            page: 0,
            search: TextEdit::default(),
            round: 1,
            suggestions: None,
            progress: None,
            stopping: false,
            trial_index: Some(0),
            show_targets: false,
            applied_trial: None,
            details: false,
            selected: String::new(),
            opponent: String::new(),
            opponent_search: TextEdit::default(),
            match_filter: MatchFilter::All,
            match_page: 0,
            library: None,
            revisions: None,
            library_error: String::new(),
            sidebar_search: TextEdit::default(),
            project_search: TextEdit::default(),
            community: None,
            community_error: String::new(),
            published: None,
            link: TextEdit::default(),
            format_preview: None,
            exchanging: false,
            exchange: String::new(),
            search_preview: TextEdit::default(),
            deletion: None,
            tool: None,
            form_id: TextEdit::new("gardevoir"),
            roster_ids: TextEdit::default(),
            selected_ids: TextEdit::default(),
            level_cap: TextEdit::new("50"),
            advanced_json: TextEdit::default(),
            checking: false,
            result: None,
            publication: Publication::default(),
            slug: TextEdit::default(),
            omitted: TextEdit::default(),
            rank_diff: TextEdit::default(),
            updates: Updates::default(),
            sidebar: Pane {
                width: 232.0,
                open: true,
            },
            inspector: Pane {
                width: 308.0,
                open: false,
            },
            sidebar_pane: None,
            inspector_pane: None,
            panes_theme: None,
            open_select: None,
            images: HashMap::new(),
            images_ready: 0,
            menu_signature: String::new(),
            search_running: None,
            installs: 0,
            installing: false,
        };
        s.place_panes();
        s.list_revisions();
        s.browse_community();
        s.load_pokemon();
        s.load_theme();
        s
    }

    /// Runs `work` on a worker thread, then `done` with its result on the window's thread.
    pub fn spawn<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Studio, T, &mut Tx) + Send + 'static,
    ) {
        let handle = self.handle.clone();
        std::thread::spawn(move || {
            let result = work();
            handle.update(move |s: &mut Studio, tx| done(s, result, tx));
        });
    }

    pub fn baseline(&self) -> Option<&Run> {
        self.pinned.as_ref().or(self.previous.as_ref())
    }

    pub fn fits_both_panes(&self) -> bool {
        self.width
            >= self.sidebar.width + self.inspector.width + if self.details { 580.0 } else { 530.0 }
    }

    pub fn sidebar_visible(&self) -> bool {
        self.sidebar.open
            && (self.screen != Screen::Workspace || !self.inspector.open || self.fits_both_panes())
    }

    /// The rules as they stand now.
    pub fn draft(&self) -> Draft {
        inputs(&self.editor)
    }

    /// The saved revision, when the rules have not changed since.
    pub fn current_revision(&self) -> Option<String> {
        self.saved
            .as_ref()
            .filter(|s| s.draft == self.draft())
            .map(|s| s.id.clone())
    }

    /// The selected alternative of a completed search.
    pub fn trial(&self) -> Option<&studio_optimizer::Trial> {
        self.suggestions.as_ref()?.trials.get(self.trial_index?)
    }

    /// The window's width changed.
    pub fn resized(&mut self, width: f32) {
        if self.width != width {
            self.width = width;
            self.place_panes();
        }
    }

    /// Makes the split view's panes show the designer's panes.
    fn place_panes(&mut self) {
        if self.panes_theme != Some(self.theme) {
            self.panes_theme = Some(self.theme);
            self.sidebar_pane = None;
            self.inspector_pane = None;
        }
        let sidebar = Pane {
            open: self.sidebar_visible(),
            ..self.sidebar
        };
        match &mut self.sidebar_pane {
            Some(slot) => slot.follow(sidebar, 210.0, 310.0),
            None => self.sidebar_pane = Some(PaneSlot::new(sidebar, 210.0, 310.0)),
        }
        if self.screen != Screen::Workspace {
            self.inspector_pane = None;
        } else {
            match &mut self.inspector_pane {
                Some(slot) => slot.follow(self.inspector, 304.0, 420.0),
                None => self.inspector_pane = Some(PaneSlot::new(self.inspector, 304.0, 420.0)),
            }
        }
    }

    /// The user dragged or toggled a pane.
    fn pane_changed(&mut self, sidebar: bool, pane: Pane) {
        let inspector = self.inspector;
        if sidebar {
            self.sidebar = pane;
        } else {
            self.inspector = pane;
            self.details = self.details && pane.open;
        }
        if sidebar && pane.open && !self.fits_both_panes() {
            self.details = false;
            self.inspector = Pane {
                open: false,
                ..inspector
            };
        }
    }

    /// Closes the cup rules pane.
    pub fn hide_inspector(&mut self) {
        self.pane_changed(
            false,
            Pane {
                open: false,
                ..self.inspector
            },
        );
    }

    /// Runs at the start of each frame and after handlers. True when the state changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(pane) = self.sidebar_pane.as_ref().and_then(PaneSlot::unreported) {
            self.pane_changed(true, pane);
            changed = true;
        }
        if let Some(pane) = self.inspector_pane.as_ref().and_then(PaneSlot::unreported) {
            self.pane_changed(false, pane);
            changed = true;
        }
        self.place_panes();
        // The optimizer search and the update installation run while the state asks for them.
        let search = (self.job == Some(Job::Optimize)).then_some(self.version);
        if self.search_running != search {
            self.search_running = search;
            self.start_search(search);
        }
        let installing =
            self.updates.stage == UpdateStage::Installing && self.updates.offer.is_some();
        if installing != self.installing {
            self.installing = installing;
            self.installs += 1;
            let offer = self.updates.offer.clone().filter(|_| installing);
            self.start_install(self.installs, offer);
        }
        let ready = self.images.values().filter(|i| i.is_ready()).count();
        if ready != self.images_ready {
            self.images_ready = ready;
            changed = true;
        }
        menus::refresh(self);
        changed
    }

    /// Keys that no control took: the menu shortcuts, then Escape.
    pub fn on_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if menus::shortcut(self, ev, tx) {
            return true;
        }
        if !tx.key_repeat() && rune::Keybind::new("escape").matches_tx(ev, tx) {
            return self.escape(tx);
        }
        false
    }

    /// Escape closes the open rule section, then the opponent, then the Pokémon details.
    fn escape(&mut self, tx: &mut Tx) -> bool {
        let sheet = self.library.is_some() || self.tool.is_some() || self.editing_moves.is_some();
        if sheet || !self.inspector.open {
            return false;
        }
        if self.rule_section.is_some() && !self.details && !self.updates.open {
            self.open_rule_section(None, tx);
            return true;
        }
        let shown = self
            .run
            .as_ref()
            .is_some_and(|run| run.report.rows.iter().any(|r| r.id == self.selected));
        if !self.details || !shown {
            return false;
        }
        if self.opponent.is_empty() {
            self.details = false;
        } else {
            self.show_match(self.selected.clone(), String::new());
        }
        true
    }
}
