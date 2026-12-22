//! The Cup, Edit and Help menus: in the macOS menu bar, and as window shortcuts on every
//! platform.

use rune::{KeyEvent, Keybind, MenuItem, Shortcut, Tx};

use super::*;

pub struct Menu {
    pub title: &'static str,
    pub entries: Vec<MenuEntry>,
}

pub enum MenuEntry {
    Item {
        label: &'static str,
        keys: Option<&'static str>,
        enabled: bool,
        run: fn(&mut Studio, &mut Tx),
    },
    Separator,
}

/// The menus, with each item's state now.
pub fn menus(s: &Studio) -> Vec<Menu> {
    let workspace = s.screen == Screen::Workspace;
    let open = s.sheet_open();
    let item = |label, keys, enabled, run| MenuEntry::Item {
        label,
        keys,
        enabled,
        run,
    };
    let delete = workspace
        && !open
        && s.saved.is_some()
        && s.revisions.is_some()
        && s.job.is_none()
        && !s.cannot_switch();
    vec![
        Menu {
            title: "Cup",
            entries: vec![
                item(
                    "New format",
                    Some("mod+n"),
                    !open && !s.cannot_switch(),
                    |s, tx| {
                        s.new_format();
                        tx.focus("league-500", true);
                    },
                ),
                item(
                    "Formats and history",
                    Some("mod+o"),
                    !open && !s.cannot_switch(),
                    |s, tx| {
                        s.open_history();
                        tx.focus("project-search", true);
                    },
                ),
                item("Rule tools", None, workspace && !open, |s, _| {
                    s.open_tools()
                }),
                item("Delete format…", None, delete, |s, _| {
                    if let Some(id) = s.saved.as_ref().map(|saved| saved.id.clone()) {
                        s.ask_delete(&id);
                    }
                }),
                item(
                    "Save revision",
                    Some("mod+s"),
                    workspace && !open && !s.saving,
                    |s, _| s.save(false),
                ),
                MenuEntry::Separator,
                item(
                    "Run rankings",
                    Some("mod+r"),
                    workspace && !open && s.job.is_none(),
                    |s, _| s.run_rankings(),
                ),
                item(
                    "Find Pokémon",
                    Some("mod+f"),
                    workspace && !open && s.run.is_some(),
                    Studio::find,
                ),
            ],
        },
        Menu {
            title: "Edit",
            entries: vec![
                item(
                    "Undo rule edit",
                    Some("mod+z"),
                    workspace && !open && !s.past.is_empty(),
                    |s, _| s.undo(),
                ),
                item(
                    "Redo rule edit",
                    Some("mod+shift+z"),
                    workspace && !open && !s.future.is_empty(),
                    |s, _| s.redo(),
                ),
                // Cut, Copy, Paste and Select All come from the standard macOS Edit menu.
            ],
        },
        Menu {
            title: "Help",
            entries: vec![item("Software updates…", None, !open, |s, _| {
                s.show_updates(true)
            })],
        },
    ]
}

/// Runs the enabled item whose shortcut `ev` is.
pub(super) fn shortcut(s: &mut Studio, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.key_repeat() {
        return false;
    }
    for menu in menus(s) {
        for entry in menu.entries {
            if let MenuEntry::Item {
                keys: Some(keys),
                enabled: true,
                run,
                ..
            } = entry
                && Keybind::new(keys).matches_tx(ev, tx)
            {
                run(s, tx);
                return true;
            }
        }
    }
    false
}

/// Shows the menus in the macOS menu bar when an item changed.
pub(super) fn refresh(s: &mut Studio) {
    if !s.mac {
        return;
    }
    let menus = menus(s);
    let mut signature = String::new();
    for menu in &menus {
        for entry in &menu.entries {
            if let MenuEntry::Item { label, enabled, .. } = entry {
                signature.push_str(&format!("{label}{enabled};"));
            }
        }
    }
    if signature == s.menu_signature {
        return;
    }
    s.menu_signature = signature;
    let mut items = Vec::new();
    for menu in menus {
        for (i, entry) in menu.entries.into_iter().enumerate() {
            let item = match entry {
                MenuEntry::Separator => MenuItem::separator(),
                MenuEntry::Item {
                    label,
                    keys,
                    enabled,
                    run,
                } => {
                    let mut item = MenuItem::new(label, run)
                        .id(format!("{}:{i}", menu.title))
                        .enabled(enabled);
                    if let Some(keys) = keys.and_then(|k| k.parse::<Shortcut>().ok()) {
                        // The window hears the keys first: a field may take them.
                        item = item.key_equivalent(keys).keys_first();
                    }
                    item
                }
            };
            items.push(item.menu(menu.title));
        }
    }
    if let Err(e) = s.handle.set_menu(items) {
        eprintln!("studio: menu: {e}");
    }
}
