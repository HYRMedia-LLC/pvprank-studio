//! The window's view: shared text styles, controls and formats. Each screen has its own module.

mod alternates;
mod balance;
mod conditions;
pub mod inspector;
pub mod library;
mod matchups;
mod meta;
mod optimize;
pub mod publish;
mod pvprank;
mod quick_add;
mod rankings;
pub mod rules;
pub mod start;
mod team;
mod tools;
mod updates;
mod workspace;

pub use workspace::view;

use rune::{Color, El, PopupItem, PopupMenu, TextEdit, TextStyle, Tx, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Select, SelectAppearance, TextInput};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use studio_analysis::Entry;
use studio_formats::Draft;

use crate::studio::Studio;

/// What every view function reads: the state, the Kit, and the overlay layer that sheets and
/// select lists draw into.
pub struct V<'a> {
    pub app: &'a Studio,
    pub k: &'a Kit,
    pub layer: RefCell<Vec<El>>,
}

/// A press handler that a helper takes by value.
pub type Handler = Box<dyn Fn(&mut Studio, &mut Tx)>;

/// Where a text field's edit lives in the state.
pub type Access = fn(&mut Studio) -> &mut TextEdit;

/// Gives `el` the key `key`, unless the control keyed its own root.
pub fn keyed(el: El, key: impl Into<String>) -> El {
    if el.key_ref().is_some() {
        el
    } else {
        el.key(key.into())
    }
}

/// Children that keep their identity when an optional sibling comes or goes. Rune names an
/// unkeyed child by its index, so a new sibling before it would make it a new element (with
/// an exit and an entrance). Here each unkeyed child takes a key from the line that adds it,
/// and from its count there when a loop adds more than one.
#[derive(Default)]
pub struct Kids {
    els: Vec<El>,
    seen: HashMap<(u32, u32), usize>,
}

impl Kids {
    #[track_caller]
    pub fn push(&mut self, el: El) {
        let at = std::panic::Location::caller();
        let n = self.seen.entry((at.line(), at.column())).or_default();
        let key = format!("~{}.{}.{n}", at.line(), at.column());
        *n += 1;
        self.els.push(keyed(el, key));
    }
}

impl IntoIterator for Kids {
    type Item = El;
    type IntoIter = std::vec::IntoIter<El>;
    fn into_iter(self) -> Self::IntoIter {
        self.els.into_iter()
    }
}

/// `Kids` with these children, in order.
macro_rules! kids {
    ($($el:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut kids = $crate::ui::Kids::default();
        $(kids.push($el);)*
        kids
    }};
}
pub(crate) use kids;

// ---- Formats -----------------------------------------------------------------------------

pub fn title(word: &str) -> String {
    word.to_lowercase()
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn count(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn ratio(part: f64, total: f64) -> String {
    if total > 0.0 {
        format!("{}%", fixed(100.0 * part / total, 1))
    } else {
        "N/A".into()
    }
}

pub fn cap(cp: i32) -> String {
    if cp == 10000 {
        "Master".into()
    } else {
        format!("{} CP", count(cp.max(0) as usize))
    }
}

/// The battle settings of a draft. The level shows when it is not the default 50, or always
/// with `level`.
pub fn scenario(draft: &Draft) -> String {
    scenario_level(draft, false)
}

pub fn scenario_level(draft: &Draft, level: bool) -> String {
    let level = if level || draft.level_cap != 50 {
        format!("  ·  Level {}", draft.level_cap)
    } else {
        String::new()
    };
    format!(
        "{}{level}  ·  {}-shield matchups",
        cap(draft.cp),
        draft.shields
    )
}

/// Why an entry matches a search.
#[derive(Clone, Debug, PartialEq)]
pub enum Match {
    /// Its name, ID and types have every word, in any order.
    Form,
    /// It uses this attack.
    Attack(String),
}

/// Finds the search text in an entry. A type, or "shadow", finds only the forms that have it, not
/// the users of an attack such as Ice Punch or Shadow Ball.
pub fn search(text: &str) -> impl Fn(&Entry) -> Option<Match> {
    let query = text.to_lowercase().replace('_', " ");
    let words: Vec<String> = query.split_whitespace().map(String::from).collect();
    let phrase = words.join(" ");
    let form_only = phrase == "shadow" || type_color(&phrase).is_some();
    move |row: &Entry| {
        let form = format!("{} {}", row.name, row.id.replace('_', " ")).to_lowercase();
        let has = |word: &String| {
            form.contains(word.as_str()) || row.types.iter().any(|t| t.starts_with(word.as_str()))
        };
        if words.iter().all(has) {
            return Some(Match::Form);
        }
        let attack = row.moves.iter().find(|id| {
            let name = id.to_lowercase().replace('_', " ");
            format!(" {name}").contains(&format!(" {phrase}"))
        });
        attack
            .filter(|_| !form_only)
            .map(|id| Match::Attack(title(id)))
    }
}

/// The change between two ranks from 0. A rank of -1 is no rank. `was` and `is` tell whether the
/// form could enter the cup.
pub fn rank_change(before: i64, now: i64, was: bool, is: bool) -> String {
    if before < 0 {
        return if was { "Ranked" } else { "New" }.into();
    }
    if now < 0 {
        return if is { "Unranked" } else { "Left" }.into();
    }
    if before == now {
        return "·".into();
    }
    format!(
        "{} {}",
        if before > now { "↑" } else { "↓" },
        (before - now).abs()
    )
}

/// The color of each Pokémon type. The site reads the same file.
pub fn types() -> &'static [(String, Color)] {
    static TYPES: OnceLock<Vec<(String, Color)>> = OnceLock::new();
    TYPES.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct T {
            r#type: String,
            color: String,
        }
        let list: Vec<T> =
            serde_json::from_str(include_str!("../../types.json")).expect("types.json");
        list.into_iter()
            .map(|t| (t.r#type, rune::color::hex(&t.color).expect("type color")))
            .collect()
    })
}

pub fn type_color(name: &str) -> Option<Color> {
    types().iter().find(|(t, _)| t == name).map(|(_, c)| *c)
}

// ---- Text ---------------------------------------------------------------------------------

pub const MEDIUM: f32 = 500.0;
pub const SEMIBOLD: f32 = 600.0;

/// `base` at `size` points, with the leading in proportion, and at `weight` when given.
pub fn sized(mut f: TextStyle, size: f32, weight: Option<f32>) -> TextStyle {
    if f.size > 0.0 && f.line_height > 0.0 {
        f.line_height *= size / f.size;
    }
    f.size = size;
    if let Some(w) = weight {
        f.weight = w;
    }
    f
}

/// Body text at `size` points and `weight`.
pub fn ts(k: &Kit, s: impl Into<String>, size: f32, weight: Option<f32>) -> El {
    text(s)
        .font(sized(k.ty.ui, size, weight))
        .color(k.c.text_base)
        .wrap()
}

/// Muted small text.
pub fn note(k: &Kit, s: impl Into<String>) -> El {
    text(s)
        .font(sized(k.ty.small, 12.0, None))
        .color(k.c.text_muted)
        .wrap()
}

/// Muted text at `size` points.
pub fn note_at(k: &Kit, s: impl Into<String>, size: f32) -> El {
    text(s)
        .font(sized(k.ty.small, size, None))
        .color(k.c.text_muted)
        .wrap()
}

/// A medium-weight label.
pub fn label(k: &Kit, s: impl Into<String>) -> El {
    text(s).font(label_font(k)).color(k.c.text_base).wrap()
}

pub fn label_font(k: &Kit) -> TextStyle {
    sized(k.ty.small_medium, 12.0, Some(MEDIUM))
}

pub fn heading(k: &Kit, s: impl Into<String>) -> El {
    heading_at(k, s, 17.0)
}

pub fn heading_at(k: &Kit, s: impl Into<String>, size: f32) -> El {
    text(s)
        .font(sized(k.ty.body_medium, size, Some(SEMIBOLD)))
        .color(k.c.text_base)
        .wrap()
        .role("heading")
}

/// The row most of the window uses: centered, full width, 8 points apart.
pub fn center() -> El {
    row().items_center().w_full().gap(8.0)
}

pub fn line(k: &Kit) -> El {
    el().h(1.0).w_full().fill(k.c.border_muted)
}

pub fn type_name(k: &Kit, ty: &str) -> El {
    row().gap(5.0).items_center().children([
        el().radius(4.0)
            .h(8.0)
            .w(8.0)
            .fill(type_color(ty).unwrap_or(k.c.text_muted)),
        label(k, title(ty)).color(k.c.text_muted),
    ])
}

/// Text that takes the focus when the control that made it goes away. Tab and a click skip it, and
/// Space does nothing on it.
pub fn result_text(k: &Kit, el: El) -> El {
    el.focusable(true)
        .keyboard_focus_only()
        .tab_index(-1)
        .focus_ring(2.0, 1.0, k.c.border_focus)
}

/// Moves the focus to the element `key`, with a ring if the keyboard has the focus.
pub fn focus_on(tx: &mut Tx, key: &str) {
    tx.focus(key, tx.focus_visible());
}

// ---- Controls -----------------------------------------------------------------------------

pub fn button<'a>(k: &'a Kit, key: &str, label: impl Into<String>) -> Btn<'a> {
    Btn {
        key: key.to_owned(),
        b: Button::new(label),
        k,
    }
}

/// A Kit button with its key.
pub struct Btn<'a> {
    key: String,
    b: Button,
    k: &'a Kit,
}

impl Btn<'_> {
    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }
    pub fn variant(mut self, v: ButtonVariant) -> Self {
        self.b = self.b.variant(v);
        self
    }
    pub fn size(mut self, s: ControlSize) -> Self {
        self.b = self.b.control_size(s);
        self
    }
    pub fn disabled(mut self, d: bool) -> Self {
        self.b = self.b.disabled(d);
        self
    }
    /// The button, which runs `press`.
    pub fn on(self, press: impl Fn(&mut Studio, &mut Tx) + 'static) -> El {
        let key = self.key;
        keyed(self.b.on_press_tx(press).build(self.k), key)
    }
}

/// A handler that makes `next` the rules.
pub fn edit(next: crate::draft::Editor) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    move |s, _| s.edit_rules(next.clone())
}

/// A text field on `edit`. `changed` runs after each edit.
pub fn input(
    edit: &TextEdit,
    access: Access,
    changed: impl Fn(&mut Studio) + 'static,
) -> TextInput {
    TextInput::new(edit)
        .width(None)
        .on_edit(access)
        .on_change(move |s: &mut Studio, _| changed(s))
}

/// A text field with a clear button while it holds text.
pub fn clearable(
    edit: &TextEdit,
    access: Access,
    changed: impl Fn(&mut Studio) + Clone + 'static,
) -> TextInput {
    let input = input(edit, access, changed.clone());
    if edit.text.is_empty() {
        return input;
    }
    input.clear_button().on_action(move |s: &mut Studio, _| {
        access(s).replace_text("");
        changed(s);
    })
}

/// A select that runs `choose` with the chosen label. The state keeps which list is open.
pub fn select(
    v: &V,
    key: &'static str,
    labels: &[&str],
    current: Option<&str>,
    choose: impl Fn(&mut Studio, &str, &mut Tx) + Clone + 'static,
) -> Select {
    Select::new(key, labels)
        .current(current)
        .open(v.app.open_select == Some(key))
        .appearance(SelectAppearance::Inline)
        .on_toggle(move |s: &mut Studio| {
            s.open_select = if s.open_select == Some(key) {
                None
            } else {
                Some(key)
            };
        })
        .on_close(move |s: &mut Studio| {
            if s.open_select == Some(key) {
                s.open_select = None;
            }
        })
        .on_choose(move |s: &mut Studio, chosen: &str, tx: &mut Tx| {
            s.open_select = None;
            choose(s, chosen, tx);
        })
}

pub fn build_select(v: &V, s: Select) -> El {
    s.build(v.k, &mut v.layer.borrow_mut())
}

/// A row that runs `open`. It draws its focus ring inside its edge, so that a list cannot cut it.
fn press_row(
    k: &Kit,
    selected: bool,
    open: impl Fn(&mut Studio, &mut Tx) + 'static,
    children: Vec<El>,
) -> El {
    let r = row()
        .children(children)
        .focusable(true)
        .press_on_return()
        .focus_selected(selected)
        .focus_ring(2.0, -2.0, k.c.border_focus)
        .cursor(rune::Cursor::Pointer)
        .on_press_tx(open);
    k.interactive(if selected {
        r.fill(k.c.pressed).border(1.0, k.c.border_strong)
    } else {
        r
    })
}

/// A row of a `rankings::row_list`.
pub fn list_row(
    k: &Kit,
    selected: bool,
    open: impl Fn(&mut Studio, &mut Tx) + 'static,
    children: Vec<El>,
) -> El {
    press_row(k, selected, open, children)
        .role("option")
        .items_center()
        .w_full()
        .radius(7.0)
}

/// A pressable row (a format, a league, a species) that runs `open`. The row of a saved format
/// offers "Delete format…" on a secondary press (right-click or Shift+F10).
pub fn table_row(
    k: &Kit,
    selected: bool,
    enabled: bool,
    open: impl Fn(&mut Studio, &mut Tx) + 'static,
    delete: Option<String>,
    children: Vec<El>,
) -> El {
    if !enabled {
        return row().children(children);
    }
    let mut r = press_row(k, selected, open, children).role("button");
    if selected {
        // A button has no selected state for a screen reader. It has a pressed state.
        r = r.checked(true);
    }
    if let Some(id) = delete {
        r = r.on_secondary_press(move |s: &mut Studio, at, tx| {
            // Linux has no native pop-up menu. The confirmation sheet still asks.
            if !rune::popup_menu_supported() {
                return s.ask_delete(&id);
            }
            let id = id.clone();
            let menu = PopupMenu::new().item(PopupItem::new("delete", "Delete format…"));
            tx.popup_menu(menu, at, move |s: &mut Studio, picked, _| {
                if picked == Some("delete") {
                    s.ask_delete(&id);
                }
            });
        });
    }
    r
}

/// An SVG drawn at `w`×`h` points. It holds its box while it decodes.
pub fn svg(k: &Kit, images: &HashMap<String, rune::Image>, svg: &str, w: f32, h: f32) -> El {
    match images
        .get(svg)
        .filter(|i| i.is_ready() && i.error().is_none())
    {
        Some(image) => el()
            .role("image")
            .label("Image")
            .size(w, h)
            .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
        None => el()
            .size(w, h)
            .role("image")
            .label("Loading image")
            .radius(k.radius.md)
            .fill(k.c.layer_01),
    }
}

/// A text field under its label, as Kit's `Field` draws it.
pub fn labelled(k: &Kit, key: &str, input: TextInput, label: &str) -> El {
    let input = input.label(label).build(k);
    keyed(
        rune_kit::Field::new().label(label).control(input).build(k),
        key.to_owned(),
    )
}

/// Whether `ev` is the key chord `spec` ("down", "mod+n").
pub fn keys(spec: &str, ev: &rune::KeyEvent, tx: &Tx) -> bool {
    rune::Keybind::new(spec).matches_tx(ev, tx)
}

/// A segmented control that runs `pick` with the picked index.
pub fn segmented(
    labels: &[&str],
    selected: Option<usize>,
    label: &str,
    pick: impl Fn(&mut Studio, usize, &mut Tx) + Clone + 'static,
) -> rune_kit::SegmentedControl {
    rune_kit::SegmentedControl::new(labels, selected)
        .label(label)
        .on_pick(pick)
}

/// `x` with `digits` decimals. An exact tie rounds away from zero, so 0.125 shows as 0.13. A
/// value that is not a number shows as N/A.
pub fn fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return "N/A".into();
    }
    let long = format!("{:.*}", digits + 30, x.abs());
    let tail = &long[long.len() - 30..];
    if tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0') {
        let step = 10f64.powi(-(digits as i32));
        let up = (x.abs() + step / 2.0).copysign(x);
        return format!("{:.*}", digits, up);
    }
    format!("{:.*}", digits, x)
}

/// A multi-line field on `edit`. Return types a newline. A read-only area has no `changed`.
pub fn area(
    edit: &TextEdit,
    access: Access,
    rows: usize,
    max_rows: usize,
    changed: Option<fn(&mut Studio)>,
) -> rune_kit::TextArea {
    rune_kit::TextArea::new(edit)
        .width(None)
        .invalid(false)
        .disabled(false)
        .read_only(changed.is_none())
        .rows(rows)
        .on_edit(access)
        .on_change(move |s: &mut Studio, _| changed.into_iter().for_each(|f| f(s)))
        .auto_grow(rows, max_rows.max(rows))
        // Rune submits a text area on Return, so the submit breaks the line.
        .on_key(|_: &mut Studio, ev: &rune::KeyEvent, _| shortcut_return(ev))
        .on_submit(move |s: &mut Studio, _| {
            access(s).insert("\n");
            changed.into_iter().for_each(|f| f(s));
        })
}

/// True for the one Return that adds no line, as in the old editor: Cmd+Return on macOS and
/// Ctrl+Return elsewhere. Return with any other modifiers breaks the line.
fn shortcut_return(ev: &rune::KeyEvent) -> bool {
    let m = &ev.mods;
    ev.key == rune::Key::Enter && m.cmd && !m.shift && !m.alt && m.ctrl != cfg!(target_os = "macos")
}

/// A text area under its label, as Kit's `Field` draws it.
pub fn labelled_area(k: &Kit, key: &str, area: rune_kit::TextArea, label: &str) -> El {
    let area = area.label(label).build(k);
    keyed(
        rune_kit::Field::new().label(label).control(area).build(k),
        key.to_owned(),
    )
}

pub fn shield_words(n: i32) -> String {
    format!("{n} shield{}", if n == 1 { "" } else { "s" })
}

/// A whole number without a decimal point, and any other number in its shortest form.
pub fn plain_number(n: f64) -> String {
    if n == 0.0 {
        // Also -0.
        "0".into()
    } else if n.fract() == 0.0 && n.abs() < 1e21 {
        format!("{n:.0}")
    } else {
        format!("{n}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_show_as_the_guides_print_them() {
        assert_eq!(fixed(0.125, 2), "0.13");
        assert_eq!(fixed(-0.125, 2), "-0.13");
        assert_eq!(fixed(59.084, 2), "59.08");
        assert_eq!(count(55611), "55,611");
        assert_eq!(count(334), "334");
        assert_eq!(plain_number(2.0), "2");
        assert_eq!(plain_number(2.5), "2.5");
        assert_eq!(plain_number(-0.0), "0");
        assert_eq!(plain_number(1e20), "100000000000000000000");
        assert_eq!(plain_number(-12e18), "-12000000000000000000");
        assert_eq!(fixed(f64::NAN, 2), "N/A");
        assert_eq!(fixed(f64::INFINITY, 1), "N/A");
        assert_eq!(fixed(f64::NEG_INFINITY, 0), "N/A");
        assert_eq!(ratio(1.0, 0.0), "N/A");
        assert_eq!(rank_change(-1, 3, false, true), "New");
        assert_eq!(rank_change(-1, 3, true, true), "Ranked");
        assert_eq!(rank_change(106, 131, true, true), "↓ 25");
        assert_eq!(rank_change(199, 180, true, true), "↑ 19");
        assert_eq!(rank_change(131, -1, true, true), "Unranked");
        assert_eq!(rank_change(131, -1, true, false), "Left");
    }

    #[test]
    fn a_search_takes_words_in_any_order_and_names_the_attack_that_matches() {
        let entry = |id: &str, name: &str, types: &[&str], moves: &[&str]| Entry {
            id: id.into(),
            name: name.into(),
            types: types.iter().map(|t| (*t).into()).collect(),
            moves: moves.iter().map(|m| (*m).into()).collect(),
            fast_options: vec![],
            charged_options: vec![],
            elite_moves: vec![],
            legacy_moves: vec![],
            score: None,
            wins: 0,
            hard_wins: 0,
            hard_losses: 0,
        };
        let marowak = entry(
            "marowak_alolan",
            "Marowak (Alolan)",
            &["fire", "ghost"],
            &["FIRE_SPIN", "SHADOW_BALL", "BONE_CLUB"],
        );
        for text in [
            "",
            "alolan ghost",
            "marowak alolan",
            "Ghost  maro",
            "marowak_alolan",
        ] {
            assert_eq!(search(text)(&marowak), Some(Match::Form), "{text}");
        }
        for text in ["shadow", "ground", "alolan water", "lub", "alolan bone"] {
            assert_eq!(search(text)(&marowak), None, "{text}");
        }
        for (text, attack) in [("bone", "Bone Club"), ("shadow ball", "Shadow Ball")] {
            assert_eq!(search(text)(&marowak), Some(Match::Attack(attack.into())));
        }
    }

    #[test]
    fn the_focus_ring_has_a_contrast_of_3_to_1_in_each_theme() {
        use crate::studio::Appearance;
        let over = |top: Color, base: Color| {
            let mix = |t: f32, b: f32| {
                let blend = rune::color::srgb_encode(t) * top.a
                    + rune::color::srgb_encode(b) * (1.0 - top.a);
                rune::color::srgb_decode(blend)
            };
            Color {
                r: mix(top.r, base.r),
                g: mix(top.g, base.g),
                b: mix(top.b, base.b),
                a: 1.0,
            }
        };
        let light = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b + 0.05;
        for theme in [Appearance::Light, Appearance::Dark, Appearance::Catppuccin] {
            let c = crate::appearance::kit(theme, false).c;
            for base in [c.bg_base, c.page] {
                for fill in [base, over(c.pressed, base)] {
                    let (a, b) = (light(c.border_focus), light(fill));
                    assert!(
                        a.max(b) / a.min(b) >= 3.0,
                        "{theme:?}: {}",
                        a.max(b) / a.min(b)
                    );
                }
            }
        }
    }
}
