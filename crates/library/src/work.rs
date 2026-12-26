//! The unsaved work. A file of its own keeps the revision database readable for older builds.

use super::{Library, folder, replace_file};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};
use studio_formats::Draft;

const FILE: &str = "unsaved.json";

/// A saved revision and its rules.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub id: String,
    pub draft: Draft,
}

/// The rules of an open format, and the revision that they started from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    pub draft: Draft,
    pub saved: Option<Saved>,
}

/// Replaces the kept work. An empty list removes it.
pub fn keep_work(work: &[Work]) -> Result<(), String> {
    keep(&folder()?, work)
}

/// The work that the last session kept, with the open format last. Studio moves a file that it
/// cannot read to `unsaved.json.bad`. The work of a deleted revision comes back as a new format.
pub fn kept_work() -> Result<Vec<Work>, String> {
    let mut work = kept(&folder()?)?;
    // Without the library, the work still comes back. A save compares the revision again.
    if work.iter().any(|w| w.saved.is_some())
        && let Ok(library) = Library::open()
    {
        forget_deleted(&library, &mut work);
    }
    Ok(work)
}

/// The CLI can delete a revision while Studio is closed.
fn forget_deleted(library: &Library, work: &mut [Work]) {
    for item in work {
        item.saved
            .take_if(|saved| matches!(library.has(saved), Ok(false)));
    }
}

fn keep(folder: &Path, work: &[Work]) -> Result<(), String> {
    let path = folder.join(FILE);
    let write = || {
        if work.is_empty() {
            return match fs::remove_file(&path) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        replace_file(folder, FILE, &serde_json::to_vec(work)?)
    };
    write().map_err(|e| format!("Cannot keep the unsaved changes on this device. {e}"))
}

fn kept(folder: &Path) -> Result<Vec<Work>, String> {
    let path = folder.join(FILE);
    let text = match fs::read(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        text => text.map_err(|e| format!("Cannot read the unsaved changes. {e}"))?,
    };
    serde_json::from_slice(&text).map_err(|_| {
        let bad = path.with_extension("json.bad");
        match fs::rename(&path, &bad) {
            Ok(()) => {
                "Cannot read the unsaved changes. The data folder keeps them as unsaved.json.bad."
                    .into()
            }
            Err(e) => format!("Cannot read the unsaved changes. {e}"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_comes_back_until_nothing_is_unsaved() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(kept(folder.path()), Ok(vec![]));
        let draft = Draft::default();
        let edited = Draft {
            shadows: false,
            ..draft.clone()
        };
        let saved = Some(Saved {
            id: "1".into(),
            draft: draft.clone(),
        });
        let work = [
            Work { draft, saved: None },
            Work {
                draft: edited,
                saved,
            },
        ];
        for list in [&work[..1], &work[..]] {
            keep(folder.path(), list).unwrap();
            assert_eq!(kept(folder.path()).unwrap(), list);
        }
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        keep(folder.path(), &[]).unwrap();
        keep(folder.path(), &[]).unwrap();
        assert_eq!(kept(folder.path()), Ok(vec![]));
    }

    #[test]
    fn the_work_of_a_deleted_revision_is_a_new_format() {
        let library = Library::prepare(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let save = |name: &str| {
            let draft = Draft {
                name: name.into(),
                ..Draft::default()
            };
            let id = library.save(&draft, None).unwrap();
            Saved { id, draft }
        };
        let edit = |saved: &Saved| Work {
            draft: Draft {
                shields: 0,
                ..saved.draft.clone()
            },
            saved: Some(saved.clone()),
        };
        let (kept, deleted) = (save("Kept"), save("Deleted"));
        let mut work = [edit(&kept), edit(&deleted)];
        library.delete_project(&deleted.id).unwrap();
        assert_eq!(save("Another cup").id, deleted.id);
        forget_deleted(&library, &mut work);
        assert_eq!(work[0], edit(&kept));
        assert_eq!(
            (&work[1].draft, &work[1].saved),
            (&edit(&deleted).draft, &None)
        );
    }

    #[test]
    fn a_damaged_file_moves_away_and_the_next_work_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(FILE), "[{\"draft\":").unwrap();
        assert!(
            kept(folder.path())
                .unwrap_err()
                .contains("unsaved.json.bad")
        );
        assert_eq!(kept(folder.path()), Ok(vec![]));
        let bad = fs::read_to_string(folder.path().join("unsaved.json.bad")).unwrap();
        assert_eq!(bad, "[{\"draft\":");
        let work = [Work {
            draft: Draft::default(),
            saved: None,
        }];
        keep(folder.path(), &work).unwrap();
        assert_eq!(kept(folder.path()).unwrap(), work);
    }
}
