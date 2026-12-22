//! The unsaved work. A file of its own keeps the revision database readable for older builds.

use super::folder;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
};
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
/// cannot read to `unsaved.json.bad`.
pub fn kept_work() -> Result<Vec<Work>, String> {
    kept(&folder()?)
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
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(&serde_json::to_vec(work)?)?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
        Ok(())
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
