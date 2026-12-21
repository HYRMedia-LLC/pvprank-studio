//! The draft rules: the bundled example, the editor's form of a draft, and the helpers that
//! read and change it.

use std::collections::HashMap;
use studio_formats::{Draft, MoveOverride};
use studio_library::Revision;

/// The rules as the editor holds them: bans and exceptions are the text the designer typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    /// Every rule except `bans` and `exceptions`, which stay empty here.
    pub draft: Draft,
    pub bans: String,
    pub exceptions: String,
}

pub fn willpower() -> Draft {
    Draft {
        name: "Willpower Cup".into(),
        cp: 1500,
        level_cap: 50,
        advanced: None,
        shields: 1,
        types: vec!["dark".into(), "psychic".into(), "fighting".into()],
        excluded_types: vec![],
        bans: vec!["gardevoir".into(), "zorua".into(), "zoroark".into()],
        exceptions: vec![],
        shadows: true,
        megas: false,
        moves: vec![],
    }
}

pub fn blank() -> Draft {
    Draft {
        name: String::new(),
        types: vec![],
        bans: vec![],
        ..willpower()
    }
}

pub fn gardevoir_example(types: &[String]) -> bool {
    let theme = willpower().types;
    types.len() == theme.len() && theme.iter().all(|t| types.contains(t))
}

pub fn edit(draft: &Draft) -> Editor {
    Editor {
        bans: draft.bans.join(", "),
        exceptions: draft.exceptions.join(", "),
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

pub fn gardevoir_ban(editor: &Editor, choice: &str) -> Editor {
    let mut bans: Vec<String> = ids(&editor.bans)
        .into_iter()
        .filter(|id| id != "gardevoir" && id != "gardevoir_shadow")
        .collect();
    match choice {
        "ban" => bans.insert(0, "gardevoir".into()),
        "regular" => bans.insert(0, "gardevoir_shadow".into()),
        _ => {}
    }
    Editor {
        bans: bans.join(", "),
        ..editor.clone()
    }
}

pub fn gardevoir_move(editor: &Editor, fast: &str) -> Editor {
    let forms = ["gardevoir", "gardevoir_shadow"];
    let mut next = editor.clone();
    next.draft.moves.retain(|m| !forms.contains(&m.id.as_str()));
    if fast != "auto" {
        for id in forms {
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
            draft: willpower(),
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
        let editor = edit(&willpower());
        assert_eq!(
            gardevoir_ban(&editor, "regular").bans,
            "gardevoir_shadow, zorua, zoroark"
        );
        assert_eq!(gardevoir_ban(&editor, "both").bans, "zorua, zoroark");
        let charm = gardevoir_move(&editor, "CHARM");
        assert_eq!(charm.draft.moves.len(), 2);
        assert!(gardevoir_move(&charm, "auto").draft.moves.is_empty());
    }
}
