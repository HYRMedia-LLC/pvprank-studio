//! The unsaved work. A file of its own keeps the revision database readable for older builds.

use super::{Library, folder, replace_file};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, TryLockError},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};
use studio_formats::Draft;

/// The largest number of Studio processes that can keep work at the same time.
const SLOTS: usize = 32;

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

/// A work file that only this process writes. The system releases the lock when the process ends.
struct Slot {
    path: PathBuf,
    _lock: File,
}

/// The first file has the name that older builds read.
fn slot_path(folder: &Path, n: usize) -> PathBuf {
    folder.join(match n {
        1 => "unsaved.json".into(),
        n => format!("unsaved-{n}.json"),
    })
}

/// Locks work file `n`, or gives `None` when another process has it.
fn lock(folder: &Path, n: usize) -> io::Result<Option<Slot>> {
    let path = slot_path(folder, n);
    let lock = File::options()
        .create(true)
        .truncate(false)
        // Windows locks a file only with read or write access. Append is not sufficient.
        .read(true)
        .write(true)
        .open(path.with_extension("lock"))?;
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(None),
        // Without locks in the file system, all processes use the first file.
        Err(TryLockError::Error(e)) if e.kind() != ErrorKind::Unsupported => return Err(e),
        _ => (),
    }
    Ok(Some(Slot { path, _lock: lock }))
}

fn claim(folder: &Path) -> Result<Slot, String> {
    for n in 1..=SLOTS {
        if let Some(slot) = lock(folder, n).map_err(not_kept)? {
            return Ok(slot);
        }
    }
    Err("Cannot keep the unsaved changes. Close the other Studio windows.".into())
}

/// Runs `work` with the file of this process.
fn with_slot<T>(work: impl FnOnce(&Path, &Slot) -> Result<T, String>) -> Result<T, String> {
    static OWN: Mutex<Option<Slot>> = Mutex::new(None);
    let folder = folder()?;
    let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = match own.take() {
        Some(slot) => slot,
        None => claim(&folder)?,
    };
    work(&folder, own.insert(slot))
}

/// Replaces the kept work of this process. An empty list removes it.
pub fn keep_work(work: &[Work]) -> Result<(), String> {
    with_slot(|_, slot| keep(&slot.path, work))
}

/// The work that closed sessions kept, with the open format last. Studio moves a file that it
/// cannot read to `unsaved.json.bad`. The work of a deleted revision comes back as a new format.
pub fn kept_work() -> Result<Vec<Work>, String> {
    let mut work = with_slot(collect)?;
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

/// The work in the file `own`, after the work of the other processes that ended.
fn collect(folder: &Path, own: &Slot) -> Result<Vec<Work>, String> {
    let work = kept(&own.path)?;
    let mut all = vec![];
    let mut ended = vec![];
    for n in 1..=SLOTS {
        let path = slot_path(folder, n);
        if path == own.path || !path.exists() {
            continue;
        }
        let Ok(Some(slot)) = lock(folder, n) else {
            continue;
        };
        // An unreadable file stays until it is the file of a process.
        let text = fs::read(&path).unwrap_or_default();
        if let Ok(left) = serde_json::from_slice::<Vec<Work>>(&text) {
            all.extend(left);
            ended.push(slot);
        }
    }
    if ended.is_empty() {
        return Ok(work);
    }
    all.extend(work.iter().cloned());
    // The other files go only after this file has their work.
    if keep(&own.path, &all).is_err() {
        return Ok(work);
    }
    for slot in ended {
        let _ = fs::remove_file(&slot.path);
    }
    Ok(all)
}

fn not_kept(e: io::Error) -> String {
    format!("Cannot keep the unsaved changes on this device. {e}")
}

fn keep(path: &Path, work: &[Work]) -> Result<(), String> {
    let write = || {
        if work.is_empty() {
            return match fs::remove_file(path) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let folder = path.parent().unwrap_or(Path::new("."));
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        replace_file(folder, &name, &serde_json::to_vec(work)?)
    };
    write().map_err(not_kept)
}

fn kept(path: &Path) -> Result<Vec<Work>, String> {
    let text = match fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        text => text.map_err(|e| format!("Cannot read the unsaved changes. {e}"))?,
    };
    serde_json::from_slice(&text).map_err(|_| {
        // An older damaged file stays, because it can hold other work.
        let bad = (1..)
            .map(|n| match n {
                1 => path.with_extension("json.bad"),
                n => path.with_extension(format!("json.bad{n}")),
            })
            .find(|bad| !bad.exists())
            .unwrap_or_default();
        let name = bad.file_name().unwrap_or_default().display();
        match fs::rename(path, &bad) {
            Ok(()) => {
                format!("Cannot read the unsaved changes. The data folder keeps them as {name}.")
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
        let path = slot_path(folder.path(), 1);
        assert_eq!(kept(&path), Ok(vec![]));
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
            keep(&path, list).unwrap();
            assert_eq!(kept(&path).unwrap(), list);
        }
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        keep(&path, &[]).unwrap();
        keep(&path, &[]).unwrap();
        assert_eq!(kept(&path), Ok(vec![]));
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
        let path = slot_path(folder.path(), 1);
        fs::write(&path, "[{\"draft\":").unwrap();
        assert!(kept(&path).unwrap_err().contains("unsaved.json.bad"));
        assert_eq!(kept(&path), Ok(vec![]));
        let bad = fs::read_to_string(folder.path().join("unsaved.json.bad")).unwrap();
        assert_eq!(bad, "[{\"draft\":");
        fs::write(&path, "second").unwrap();
        assert!(kept(&path).unwrap_err().contains("unsaved.json.bad2"));
        let read = |name| fs::read_to_string(folder.path().join(name)).unwrap();
        assert_eq!(read("unsaved.json.bad"), bad);
        assert_eq!(read("unsaved.json.bad2"), "second");
        let work = [Work {
            draft: Draft::default(),
            saved: None,
        }];
        keep(&path, &work).unwrap();
        assert_eq!(kept(&path).unwrap(), work);
    }
}
