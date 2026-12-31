//! The app state. `Studio` holds the open format, its results, the window's text fields and
//! panes, and a handle that worker threads use to send their results back. Handlers call its
//! methods directly; each feature module adds the methods for its part of the window.

mod alternates;
mod board;
mod conditions;
mod cup;
mod exchange;
mod live;
mod menus;
mod publish;
mod quick_add;
mod results;
mod software;
mod team;

pub use alternates::Alternates;
pub use board::{Board, CORE, Matrix, Pick, Side, Sort};
pub use conditions::Counts;
pub use cup::advanced_json;
use cup::caught;
pub use exchange::export_file;
pub use live::{Live, day, rank_warning};
pub use publish::{Comparison, compared};
pub use quick_add::{ListedName, TOP_RANKS, is_list};
pub use studio_formats::quick_add::SpeciesList;
pub use team::{Amount, Range, TeamEditor, TeamItem, by_id};

use rune::{AppHandle, Image, KeyEvent, TextEdit, Tx};
use rune_kit::PaneState;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use studio_analysis::{Balance, Report, Role};
use studio_exchange::publication::State as Remote;
use studio_exchange::{Community, Published};
use studio_formats::{Draft, MoveOverride};
pub use studio_library::Saved;
use studio_library::{Revision, Work};
use studio_optimizer::{Options, Progress, Search};

use crate::draft::{Editor, blank, edit, inputs};
use crate::updates::Offer;

/// The id of Studio's folders and preferences.
pub const APP_ID: &str = "win.pvprank.studio";

/// An enum with a label for each variant. With `all`, it also lists its variants in order.
macro_rules! choices {
    ($name:ident { $($variant:ident => $label:literal),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),* }
        impl $name {
            pub fn label(self) -> &'static str {
                match self { $($name::$variant => $label),* }
            }
        }
    };
    (all $name:ident { $($variant:ident => $label:literal),* $(,)? }) => {
        choices!($name { $($variant => $label),* });
        impl $name {
            pub const ALL: &[$name] = &[$($name::$variant),*];
        }
    };
}

choices!(all Appearance { System => "System", Light => "Light", Dark => "Dark", Catppuccin => "Catppuccin" });
choices!(all Tab { Rankings => "Rankings", Matchups => "Matchups", Balance => "Balance", Optimize => "Optimize", Compare => "Compare", Meta => "Meta", Publish => "Publish" });
choices!(all MatchFilter { All => "All", Losses => "Losses", Wins => "Wins", Flips => "Flips" });
choices!(all MatchSort { Rank => "By rank", Rating => "By rating" });
choices!(Library { Local => "Local", Community => "Community", PvPRank => "PvPRank", Export => "Export", Import => "Import" });
choices!(all ToolTab { Eligibility => "Eligibility", Roster => "Roster", Advanced => "Advanced" });
choices!(ExportKind {
    Rankings => "rankings", Matrix => "matrix", Rulesheet => "rulesheet", Report => "report",
    Search => "search", Licenses => "licenses", Project => "project", Pvpoke => "pvpoke",
});

impl Appearance {
    /// The appearance that `label` names.
    pub fn parse(label: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.label() == label)
    }
}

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
    QuickAdd,
    Name,
    Gardevoir,
    Conditions,
    Team,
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

/// The name that the designer types.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Naming {
    Cup,
    Rule(TeamItem),
}

/// What PvPRank accepts for the current rules.
#[derive(Clone)]
pub struct Proposal {
    /// PvPRank needs other team rules first.
    pub changes: bool,
    /// The team rules that PvPRank adds.
    pub added: Vec<String>,
    pub draft: Draft,
    /// What PvPRank holds in another way.
    pub notes: Vec<String>,
    /// The public slug of the last publication of the revision.
    pub slug: Option<String>,
}

pub struct Publication {
    pub code: String,
    pub busy: bool,
    /// The version whose proposal request holds `busy`.
    pub asking: Option<u64>,
    pub error: String,
    pub confirming: bool,
    pub remote: Remote,
    pub staged: Option<Saved>,
    pub proposal: Option<Proposal>,
    /// Why PvPRank cannot hold the rules, when it cannot.
    pub blocked: Option<String>,
}

impl Default for Publication {
    fn default() -> Self {
        Publication {
            code: String::new(),
            busy: false,
            asking: None,
            error: String::new(),
            confirming: false,
            remote: Remote::Disconnected,
            staged: None,
            proposal: None,
            blocked: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct AppliedTrial {
    pub edits: usize,
    pub forms: usize,
    pub original_forms: usize,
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
    seen: (Pane, (f32, f32)),
    reported: Cell<(f32, bool)>,
}

/// The narrowest and widest sidebar.
const SIDEBAR_WIDTHS: (f32, f32) = (210.0, 310.0);
/// The narrowest and widest inspector.
const INSPECTOR_WIDTHS: (f32, f32) = (304.0, 420.0);

impl PaneSlot {
    fn new(pane: Pane, (min, max): (f32, f32)) -> Self {
        let mut state = PaneState::new(pane.width).range(min, max);
        if !pane.open {
            state = state.collapsed();
        }
        PaneSlot {
            reported: Cell::new((state.width(), state.is_open())),
            state,
            seen: (pane, (min, max)),
        }
    }

    /// Takes what the designer's side changed since it last set the pane.
    fn follow(&mut self, pane: Pane, widths: (f32, f32)) {
        let (seen, _) = self.seen;
        if self.seen == (pane, widths) {
            return;
        }
        self.state = self.state.range(widths.0, widths.1);
        if pane.width != seen.width {
            self.state.set_width(pane.width);
        }
        if pane.open != seen.open {
            self.state.set_open(pane.open);
        }
        self.seen = (pane, widths);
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

/// The versions that worker threads read to learn if their work is still wanted.
#[derive(Default)]
pub struct Versions {
    /// The current version of the rules. A ranking that waits for the compute worker does not
    /// run once its version is old.
    rules: AtomicU64,
    /// The version whose search runs, or 0.
    search: AtomicU64,
    /// The version whose search must stop.
    stop_search: AtomicU64,
    /// The installation that runs, or 0.
    install: AtomicU64,
    /// The count of appearance picks.
    theme_saves: AtomicU64,
    /// The count of requests to keep the unsaved work.
    works: AtomicU64,
}

pub struct Studio {
    pub handle: AppHandle<Studio>,
    versions: Arc<Versions>,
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
    /// The designer types a name. All its letters are one undo step.
    renaming: Option<Naming>,
    /// The rules or the saved revision changed since Studio last kept the unsaved work.
    unkept: bool,
    pub rule_section: Option<RuleSection>,
    pub type_filter: TypeFilter,
    pub pokemon: Vec<Pokemon>,
    pub species_search: TextEdit,
    pub species_kind: SpeciesList,
    pub species_index: usize,
    /// The names in the species search, with the choice for each.
    pub listed: Vec<ListedName>,
    /// Shows every ban or exception of a long list.
    pub all_species: bool,
    pub team: TeamEditor,
    pub board: Board,
    /// The open group of conditions.
    pub condition_group: Option<usize>,
    pub condition_search: TextEdit,
    pub condition_counts: Option<Counts>,
    /// The request of the last count.
    counting: Option<conditions::Key>,
    pub editing_moves: Option<MoveOverride>,

    // Runs and their results. `version` counts rule changes and runs; a result for an older
    // version is dropped.
    pub version: u64,
    pub job: Option<Job>,
    pub error: String,
    /// What the designer must know about the open rules, until the next rule change.
    pub notice: String,
    /// The notice tells that a format with unsaved changes closed. It offers Undo.
    pub notice_undo: bool,
    pub run: Option<Run>,
    pub previous: Option<Run>,
    pub pinned: Option<Run>,
    pub tab: Tab,
    /// The official list on the Rankings tab.
    pub role: Role,
    pub page: usize,
    pub search: TextEdit,
    /// The type that the ranking list shows. `None` shows all types.
    pub list_type: Option<String>,
    pub round: usize,
    pub suggestions: Option<Arc<Search>>,
    pub progress: Option<Progress>,
    pub stopping: bool,
    /// The selected alternative; `None` shows the targets.
    pub trial_index: Option<usize>,
    pub show_targets: bool,
    pub applied_trial: Option<AppliedTrial>,
    /// What the next search can do.
    pub search_options: Options,
    pub never_ban: TextEdit,
    pub never_ban_error: String,
    /// The balance of the current run at 0, 1 and 2 shields.
    pub shield_balances: Option<[Balance; 3]>,
    pub comparing_shields: bool,

    // The inspector.
    pub details: bool,
    pub selected: String,
    /// The details show the baseline run, for a form that left the cup.
    pub before: bool,
    pub opponent: String,
    pub opponent_search: TextEdit,
    pub alternates: Option<Alternates>,
    playing_alternates: bool,
    pub match_filter: MatchFilter,
    pub match_sort: MatchSort,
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
    /// The text in the import sheet.
    pub import_text: TextEdit,
    /// The GO search on the Export tab, and its text in the read-only field.
    pub go_search: Option<studio_exchange::Search>,
    pub search_query: TextEdit,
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
    pub live: Live,

    // The window.
    pub sidebar: Pane,
    pub inspector: Pane,
    pub sidebar_pane: PaneSlot,
    /// Made again while the window shows no workspace.
    pub inspector_pane: PaneSlot,
    /// The appearance the panes were made for: the split view is keyed by appearance.
    panes_theme: Appearance,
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
        let mut s = Self::blank(handle);
        s.list_revisions();
        s.browse_community();
        s.load_pokemon();
        s.load_theme();
        match studio_library::kept_work() {
            Ok(work) => s.restore(work),
            Err(e) => s.library_error = e,
        }
        s.follow_pvprank();
        s
    }

    /// The state before Studio reads its saved data.
    fn blank(handle: AppHandle<Studio>) -> Self {
        let sidebar = Pane {
            width: 232.0,
            open: true,
        };
        let inspector = Pane {
            width: 308.0,
            open: false,
        };
        let mut s = Studio {
            handle,
            versions: Arc::default(),
            mac: cfg!(target_os = "macos"),
            width: crate::window_size().size.0,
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
            renaming: None,
            unkept: false,
            rule_section: None,
            type_filter: TypeFilter::Types,
            pokemon: vec![],
            species_search: TextEdit::default(),
            species_kind: SpeciesList::Bans,
            species_index: 0,
            listed: vec![],
            all_species: false,
            team: TeamEditor::default(),
            board: Board::default(),
            condition_group: Some(0),
            condition_search: TextEdit::default(),
            condition_counts: None,
            counting: None,
            editing_moves: None,
            version: 0,
            job: None,
            error: String::new(),
            notice: String::new(),
            notice_undo: false,
            run: None,
            previous: None,
            pinned: None,
            tab: Tab::Rankings,
            page: 0,
            search: TextEdit::default(),
            list_type: None,
            role: Role::Overall,
            round: 1,
            suggestions: None,
            progress: None,
            stopping: false,
            trial_index: Some(0),
            show_targets: false,
            applied_trial: None,
            search_options: Options::default(),
            never_ban: TextEdit::default(),
            never_ban_error: String::new(),
            shield_balances: None,
            comparing_shields: false,
            details: false,
            selected: String::new(),
            before: false,
            opponent: String::new(),
            opponent_search: TextEdit::default(),
            alternates: None,
            playing_alternates: false,
            match_filter: MatchFilter::All,
            match_sort: MatchSort::Rank,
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
            import_text: TextEdit::default(),
            go_search: None,
            search_query: TextEdit::default(),
            deletion: None,
            tool: None,
            form_id: TextEdit::default(),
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
            live: Live::default(),
            sidebar,
            inspector,
            sidebar_pane: PaneSlot::new(sidebar, SIDEBAR_WIDTHS),
            inspector_pane: PaneSlot::new(inspector, INSPECTOR_WIDTHS),
            panes_theme: Appearance::System,
            open_select: None,
            images: HashMap::new(),
            images_ready: 0,
            menu_signature: String::new(),
            search_running: None,
            installs: 0,
            installing: false,
        };
        s.place_panes();
        s
    }

    /// Runs `work` on a worker thread, then `done` with its result on the window's thread. New
    /// game data waits until `done` has the result.
    pub fn spawn<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Studio, Result<T, String>, &mut Tx) + Send + 'static,
    ) {
        let handle = self.handle.clone();
        self.live.worker_started();
        std::thread::spawn(move || {
            let result = caught(work);
            handle.update(move |s: &mut Studio, tx| {
                s.live.worker_ended();
                done(s, result, tx);
            });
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
        let fresh = self.panes_theme != self.theme;
        self.panes_theme = self.theme;
        let sidebar = Pane {
            open: self.sidebar_visible(),
            ..self.sidebar
        };
        if fresh {
            self.sidebar_pane = PaneSlot::new(sidebar, SIDEBAR_WIDTHS);
        } else {
            self.sidebar_pane.follow(sidebar, SIDEBAR_WIDTHS);
        }
        if fresh || self.screen != Screen::Workspace {
            self.inspector_pane = PaneSlot::new(self.inspector, INSPECTOR_WIDTHS);
        } else {
            self.inspector_pane.follow(self.inspector, INSPECTOR_WIDTHS);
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
        if let Some(pane) = self.sidebar_pane.unreported() {
            self.pane_changed(true, pane);
            changed = true;
        }
        if self.screen == Screen::Workspace
            && let Some(pane) = self.inspector_pane.unreported()
        {
            self.pane_changed(false, pane);
            changed = true;
        }
        self.place_panes();
        // Before the work below, so that it reads the new data.
        changed |= self.follow_data();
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
        self.follow_conditions();
        self.follow_team();
        self.follow_board();
        self.follow_alternates();
        let ready = self.images.values().filter(|i| i.is_ready()).count();
        if ready != self.images_ready {
            self.images_ready = ready;
            changed = true;
        }
        if std::mem::take(&mut self.unkept) {
            self.keep_work();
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

    /// A sheet is in front of the window. Rune still sends keys to `on_key` while a dialog is
    /// open, so each shortcut and menu item checks this.
    pub fn sheet_open(&self) -> bool {
        self.library.is_some()
            || self.tool.is_some()
            || self.editing_moves.is_some()
            || self.updates.open
            || self.deletion.is_some()
    }

    /// Escape closes the open rule section, then the scenarios, then the opponent, then the Pokémon details. A
    /// sheet in front of the workspace takes Escape itself.
    fn escape(&mut self, tx: &mut Tx) -> bool {
        if self.sheet_open() || self.screen != Screen::Workspace || !self.inspector.open {
            return false;
        }
        if self.rule_section.is_some() && !self.details {
            self.open_rule_section(None, tx);
            return true;
        }
        if !self.details {
            return false;
        }
        if self.alternates.is_some() {
            self.hide_alternates(tx);
        } else if self.opponent.is_empty() {
            self.details = false;
        } else {
            self.opponent.clear();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Studio without a window, saved data or worker results.
    pub fn studio() -> Studio {
        fn never() -> Studio {
            unreachable!()
        }
        let app = rune::App::new(rune::AppSpec::new(
            "test",
            (1360.0, 880.0),
            never,
            crate::ui::view,
        ));
        Studio::blank(app.handle())
    }

    #[test]
    fn escape_acts_on_the_workspace_panes_only() {
        let mut s = studio();
        let mut tx = Tx::default();
        s.inspector.open = true;
        s.rule_section = Some(RuleSection::Types);
        for screen in [Screen::League, Screen::Setup] {
            s.screen = screen;
            assert!(!s.escape(&mut tx));
        }
        s.screen = Screen::Workspace;
        s.updates.open = true;
        assert!(!s.escape(&mut tx));
        s.updates.open = false;
        s.deletion = Some(Deletion {
            id: "1".into(),
            name: "Cup".into(),
            ids: vec!["1".into()],
            busy: false,
            error: String::new(),
        });
        assert!(!s.escape(&mut tx));
        assert_eq!(s.rule_section, Some(RuleSection::Types));
        s.deletion = None;
        assert!(s.escape(&mut tx));
        assert_eq!(s.rule_section, None);
    }

    #[test]
    fn a_delete_sheet_blocks_the_menu_commands() {
        let mut s = studio();
        s.deletion = Some(Deletion {
            id: "1".into(),
            name: "Cup".into(),
            ids: vec!["1".into()],
            busy: false,
            error: String::new(),
        });
        for menu in menus::menus(&s) {
            for entry in menu.entries {
                if let menus::MenuEntry::Item { label, enabled, .. } = entry {
                    assert!(!enabled, "{label}");
                }
            }
        }
        s.new_format();
        s.open_history();
        s.open_tools();
        assert_eq!((s.library, s.tool), (None, None));
    }

    #[test]
    fn a_pvprank_request_disables_the_menu_items_that_it_blocks() {
        let mut s = studio();
        s.screen = Screen::Workspace;
        let open = s.draft();
        s.saved = Some(Saved {
            id: "1".into(),
            draft: open.clone(),
        });
        s.revisions = Some(vec![studio_library::Revision {
            id: "1".into(),
            parent: None,
            draft: open.clone(),
            created: String::new(),
            data_sha256: String::new(),
            engine: String::new(),
            method: String::new(),
        }]);
        let enabled = |s: &Studio, item: &str| {
            menus::menus(s).into_iter().flat_map(|m| m.entries).any(|entry| {
                matches!(entry, menus::MenuEntry::Item { label, enabled: true, .. } if label == item)
            })
        };
        let items = ["New format", "Formats and history", "Delete format…"];
        for item in items {
            assert!(enabled(&s, item), "{item}");
        }
        s.publication.busy = true;
        for item in items {
            assert!(!enabled(&s, item), "{item}");
        }
        // The commands refuse too, and another format does not replace the open one.
        s.new_format();
        s.open_history();
        s.ask_delete("1");
        s.open_format(Draft::default(), None);
        assert!(s.screen == Screen::Workspace);
        assert!(s.library.is_none() && s.deletion.is_none());
        assert!(s.draft() == open);
    }

    /// The primary modifier and `c`, as Rune reports it on this platform.
    fn chord(c: char, shift: bool) -> KeyEvent {
        KeyEvent {
            key: rune::Key::Command(c),
            mods: rune::Mods {
                shift,
                cmd: true,
                ctrl: !cfg!(target_os = "macos"),
                ..rune::Mods::default()
            },
        }
    }

    /// Opens sheet `i` of the five sheets that can be in front of the workspace.
    fn open_sheet(s: &mut Studio, i: usize) {
        match i {
            0 => s.library = Some(Library::Local),
            1 => s.tool = Some(ToolTab::Eligibility),
            2 => {
                s.editing_moves = Some(MoveOverride {
                    id: "gardevoir".into(),
                    fast: "CHARM".into(),
                    charged: vec![],
                })
            }
            3 => s.updates.open = true,
            _ => {
                s.deletion = Some(Deletion {
                    id: "1".into(),
                    name: "Cup".into(),
                    ids: vec!["1".into()],
                    busy: false,
                    error: String::new(),
                })
            }
        }
    }

    #[test]
    fn shortcuts_do_nothing_behind_a_sheet() {
        let mut tx = Tx::default();
        for i in 0..5 {
            let mut s = studio();
            s.screen = Screen::Workspace;
            s.tab = Tab::Balance;
            let mut renamed = s.editor.clone();
            renamed.draft.name = "Renamed".into();
            s.change(renamed.clone(), false);
            renamed.draft.name = "Renamed again".into();
            s.change(renamed, false);
            // One undo step and one redo step wait.
            s.undo();
            assert_eq!((s.past.len(), s.future.len()), (1, 1));
            open_sheet(&mut s, i);
            assert!(s.sheet_open(), "sheet {i}");
            let version = s.version;
            for (c, shift) in [
                ('f', false),
                ('z', false),
                ('z', true),
                ('s', false),
                ('r', false),
            ] {
                assert!(!s.on_key(&chord(c, shift), &mut tx), "sheet {i}: {c}");
            }
            // The commands also refuse when a control calls them.
            s.find(&mut tx);
            s.undo();
            s.redo();
            s.save(false);
            s.run_rankings();
            assert_eq!(s.tab, Tab::Balance, "sheet {i}");
            assert_eq!((s.past.len(), s.future.len()), (1, 1), "sheet {i}");
            assert_eq!(s.editor.draft.name, "Renamed", "sheet {i}");
            assert!(!s.saving, "sheet {i}");
            assert_eq!((s.version, s.job), (version, None), "sheet {i}");
            assert!(s.sheet_open(), "sheet {i}");
            for menu in menus::menus(&s) {
                for entry in menu.entries {
                    if let menus::MenuEntry::Item { label, enabled, .. } = entry {
                        assert!(!enabled, "sheet {i}: {label}");
                    }
                }
            }
        }
        // With no sheet, Find and Undo act.
        let mut s = studio();
        s.screen = Screen::Workspace;
        s.tab = Tab::Balance;
        s.change(s.editor.clone(), false);
        assert!(s.on_key(&chord('z', false), &mut tx));
        assert!(s.past.is_empty());
        s.find(&mut tx);
        assert_eq!(s.tab, Tab::Rankings);
    }

    #[test]
    fn a_late_proposal_for_old_rules_is_ignored() {
        let mut s = studio();
        let proposal = |name: &str| Proposal {
            added: vec![],
            changes: false,
            draft: Draft {
                name: name.into(),
                ..Draft::default()
            },
            notes: vec![],
            slug: None,
        };
        let asked = s.version;
        s.publication.busy = true;
        s.publication.asking = Some(asked);
        // The designer changes the rules, then starts a PvPRank request.
        s.change(edit(&Draft::default()), false);
        assert!(!s.publication.busy);
        s.publication.busy = true;
        s.proposed(asked, Err("old rules".into()));
        s.proposed(asked, Ok(Ok(proposal("old"))));
        assert!(s.publication.busy);
        assert!(s.publication.error.is_empty());
        assert!(s.publication.proposal.is_none());
        // The answer for the current rules applies.
        s.publication.busy = false;
        s.prepare();
        let current = s.version;
        s.proposed(current, Ok(Ok(proposal("new"))));
        assert!(!s.publication.busy);
        assert_eq!(s.publication.proposal.unwrap().draft.name, "new");
    }
}
