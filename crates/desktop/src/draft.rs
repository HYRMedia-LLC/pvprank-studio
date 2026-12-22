//! The draft rules: the bundled example, the editor's form of a draft, and the helpers that
//! read and change it.

use std::collections::HashMap;
use studio_formats::quick_add::Applied;
use studio_formats::{Draft, MoveOverride};
use studio_library::Revision;

/// The rules as the editor holds them: bans and exceptions are the text the designer typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    /// Every rule except `bans` and `exceptions`, which stay empty here.
    pub draft: Draft,
    pub bans: String,
    pub exceptions: String,
    /// The quick filters on each list. Undo restores them with the rules.
    pub ban_groups: Applied,
    pub exception_groups: Applied,
}

/// The rules of a new format: the example's settings without its name, types or bans.
pub fn blank() -> Draft {
    Draft {
        name: String::new(),
        types: vec![],
        bans: vec![],
        ..Draft::default()
    }
}

pub fn gardevoir_example(types: &[String]) -> bool {
    let theme = Draft::default().types;
    types.len() == theme.len() && theme.iter().all(|t| types.contains(t))
}

pub fn edit(draft: &Draft) -> Editor {
    Editor {
        bans: draft.bans.join(", "),
        exceptions: draft.exceptions.join(", "),
        ban_groups: Applied::default(),
        exception_groups: Applied::default(),
        draft: Draft {
            bans: vec![],
            exceptions: vec![],
            ..draft.clone()
        },
    }
}

pub fn ids(text: &str) -> Vec<String> {
    text.split(',')
        .map(|id| id.trim().to_lowercase())
        .filter(|id| !id.is_empty())
        .collect()
}

pub fn inputs(editor: &Editor) -> Draft {
    Draft {
        name: editor.draft.name.trim().to_owned(),
        bans: ids(&editor.bans),
        exceptions: ids(&editor.exceptions),
        ..editor.draft.clone()
    }
}

pub fn named(draft: &Draft) -> Draft {
    let name = draft.name.trim();
    Draft {
        name: if name.is_empty() {
            "Untitled cup".into()
        } else {
            name.into()
        },
        ..draft.clone()
    }
}

const GARDEVOIR: [&str; 2] = ["gardevoir", "gardevoir_shadow"];

/// The Gardevoir form bans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GardevoirForms {
    /// The species ban covers Gardevoir and Shadow Gardevoir.
    Banned,
    /// Shadow Gardevoir is banned. Regular Gardevoir can enter.
    Regular,
    /// No Gardevoir ban.
    Both,
}

impl GardevoirForms {
    pub const ALL: [Self; 3] = [Self::Banned, Self::Regular, Self::Both];

    /// The bans of `draft`.
    pub fn of(draft: &Draft) -> Self {
        if draft.bans.iter().any(|b| b == "gardevoir") {
            Self::Banned
        } else if draft.bans.iter().any(|b| b == "gardevoir_shadow") {
            Self::Regular
        } else {
            Self::Both
        }
    }
}

/// The fast move of both Gardevoir forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GardevoirFast {
    /// The engine chooses the moves.
    Auto,
    Confusion,
    Charm,
    /// Other move overrides that no choice gives.
    Custom,
}

impl GardevoirFast {
    /// The choices that the editor shows.
    pub const CHOICES: [Self; 3] = [Self::Auto, Self::Confusion, Self::Charm];

    fn move_id(self) -> Option<&'static str> {
        match self {
            Self::Confusion => Some("CONFUSION"),
            Self::Charm => Some("CHARM"),
            Self::Auto | Self::Custom => None,
        }
    }

    /// The Gardevoir move overrides of `draft`.
    pub fn of(draft: &Draft) -> Self {
        let moves: Vec<_> = draft
            .moves
            .iter()
            .filter(|o| GARDEVOIR.contains(&o.id.as_str()))
            .collect();
        let Some(first) = moves.first() else {
            return Self::Auto;
        };
        let preset = moves.len() == 2
            && moves.iter().all(|o| {
                o.fast == first.fast
                    && o.charged.iter().any(|c| c == "SYNCHRONOISE")
                    && o.charged.iter().any(|c| c == "TRIPLE_AXEL")
            });
        Self::CHOICES
            .into_iter()
            .find(|c| preset && c.move_id() == Some(first.fast.as_str()))
            .unwrap_or(Self::Custom)
    }
}

pub fn gardevoir_ban(editor: &Editor, choice: GardevoirForms) -> Editor {
    let mut bans: Vec<String> = ids(&editor.bans)
        .into_iter()
        .filter(|id| !GARDEVOIR.contains(&id.as_str()))
        .collect();
    match choice {
        GardevoirForms::Banned => bans.insert(0, "gardevoir".into()),
        GardevoirForms::Regular => bans.insert(0, "gardevoir_shadow".into()),
        GardevoirForms::Both => {}
    }
    Editor {
        bans: bans.join(", "),
        ..editor.clone()
    }
}

/// Sets the fast move of both Gardevoir forms. Auto and Custom remove the overrides.
pub fn gardevoir_move(editor: &Editor, fast: GardevoirFast) -> Editor {
    let mut next = editor.clone();
    next.draft
        .moves
        .retain(|m| !GARDEVOIR.contains(&m.id.as_str()));
    if let Some(fast) = fast.move_id() {
        for id in GARDEVOIR {
            next.draft.moves.push(MoveOverride {
                id: id.into(),
                fast: fast.into(),
                charged: vec!["SYNCHRONOISE".into(), "TRIPLE_AXEL".into()],
            });
        }
    }
    next
}

/// Maps each revision ID to the ID of the first revision in its format.
pub fn project_roots(revisions: &[Revision]) -> HashMap<String, String> {
    // History is newest first. Resolve parents before children, including branches.
    let mut roots = HashMap::new();
    for r in revisions.iter().rev() {
        let root = match &r.parent {
            Some(parent) => roots.get(parent).cloned().unwrap_or_else(|| parent.clone()),
            None => r.id.clone(),
        };
        roots.insert(r.id.clone(), root);
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn revision(id: &str, parent: Option<&str>) -> Revision {
        Revision {
            id: id.into(),
            parent: parent.map(Into::into),
            draft: Draft::default(),
            created: String::new(),
            data_sha256: String::new(),
            engine: String::new(),
            method: String::new(),
        }
    }

    #[test]
    fn branches_share_the_first_revision_of_their_format() {
        // Newest first, as the library lists them.
        let history = [
            revision("4", Some("2")),
            revision("3", None),
            revision("2", Some("1")),
            revision("1", None),
        ];
        let roots = project_roots(&history);
        assert_eq!(roots["4"], "1");
        assert_eq!(roots["2"], "1");
        assert_eq!(roots["3"], "3");
    }

    #[test]
    fn the_gardevoir_choices_replace_only_gardevoir_rules() {
        let editor = edit(&Draft::default());
        let regular = gardevoir_ban(&editor, GardevoirForms::Regular);
        assert_eq!(regular.bans, "gardevoir_shadow, zorua, zoroark");
        assert_eq!(
            GardevoirForms::of(&inputs(&regular)),
            GardevoirForms::Regular
        );
        let both = gardevoir_ban(&editor, GardevoirForms::Both);
        assert_eq!(both.bans, "zorua, zoroark");
        assert_eq!(GardevoirForms::of(&inputs(&both)), GardevoirForms::Both);
        let charm = gardevoir_move(&editor, GardevoirFast::Charm);
        assert_eq!(charm.draft.moves.len(), 2);
        assert_eq!(GardevoirFast::of(&charm.draft), GardevoirFast::Charm);
        let auto = gardevoir_move(&charm, GardevoirFast::Auto);
        assert!(auto.draft.moves.is_empty());
        assert_eq!(GardevoirFast::of(&auto.draft), GardevoirFast::Auto);
        let mut custom = charm.draft.clone();
        custom.moves[0].fast = "CONFUSION".into();
        assert_eq!(GardevoirFast::of(&custom), GardevoirFast::Custom);
    }
}
