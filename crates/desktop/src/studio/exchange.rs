//! Formats and history: community and PvPRank formats, file import and export.

use rune::{FileDialogOptions, Tx};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use studio_exchange::Import;
use studio_formats::{Converted, Draft};
use studio_library::Library as Revisions;

use super::cup::compute;
use super::*;

/// The name of each export and the file name Studio suggests.
pub fn export_file(kind: ExportKind) -> (&'static str, &'static str) {
    match kind {
        ExportKind::Project => ("Studio project", "project.json"),
        ExportKind::Pvpoke => ("PvPoke JSON", "cup.json"),
        ExportKind::Rankings => ("Rankings CSV", "rankings.csv"),
        ExportKind::Matrix => ("Matrix CSV", "matrix.csv"),
        ExportKind::Rulesheet => ("Rulesheet", "rulesheet.md"),
        ExportKind::Report => ("Balance report", "report.md"),
        ExportKind::Search => ("GO search", "search.txt"),
        ExportKind::Licenses => ("Save licenses", "licenses.txt"),
    }
}

/// What an import or a format fetch gives.
enum Imported {
    /// A format to review before it opens.
    Preview(FormatPreview),
    /// A format to open: a saved revision, or a local draft.
    Open(Draft, Option<String>),
    /// A local draft to open, with what the conversion changed.
    Converted(Converted<Draft>),
    /// A message, such as a file that is too large.
    Message(String),
}

fn preview(draft: Draft) -> Result<Imported, String> {
    let count = studio_formats::eligible(&draft)?.len();
    Ok(Imported::Preview(FormatPreview { draft, count }))
}

fn import_file(path: PathBuf) -> Result<Imported, String> {
    let file = std::fs::metadata(&path).ok();
    if !file.is_some_and(|f| f.is_file() && f.len() <= studio_library::MAX_PROJECT_BYTES as u64) {
        return Ok(Imported::Message(
            "Import failed. Select a file of 64 MiB or less.".into(),
        ));
    }
    import_text(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
}

fn import_text(text: &str) -> Result<Imported, String> {
    match studio_exchange::read_import(text)? {
        Import::Pvprank(draft) => preview(draft),
        Import::Pvpoke(converted) => Ok(Imported::Converted(converted)),
        Import::Project => {
            let revision = Revisions::open()?.import_project(text)?;
            Ok(Imported::Open(revision.draft, Some(revision.id)))
        }
    }
}

/// The text of export `kind`. `revision` is the saved revision of the rules, if any.
fn export_text(
    draft: &Draft,
    kind: ExportKind,
    revision: Option<String>,
    run: Option<&Run>,
) -> Result<Converted<String>, String> {
    let failed = |e: String| format!("Export failed. {e}");
    let text = match kind {
        ExportKind::Pvpoke => return studio_formats::export_pvpoke(draft).map_err(failed),
        ExportKind::Project => match revision {
            None => Err("Save a revision before you export a project.".into()),
            Some(id) => Revisions::open()
                .and_then(|db| db.export_project(&id))
                .map_err(failed),
        },
        _ => compute(|| {
            if let Some(id) = &revision
                && !Revisions::open()?.has(&Saved {
                    id: id.clone(),
                    draft: draft.clone(),
                })?
            {
                return Err("Save the current rules before exporting this revision.".into());
            }
            studio_exchange::export_with_run(
                draft,
                kind.label(),
                revision.as_deref(),
                run.map(|r| (&r.draft, r.report.as_ref())),
            )
        })
        .map_err(failed),
    };
    text.map(|value| Converted {
        value,
        notes: vec![],
    })
}

/// Writes a new `path` through a temporary file in its folder. The old file stays when
/// `write` or the rename fails.
fn replace_file(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let folder = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let builder = tempfile::Builder::new();
    // A temporary file is private. A new file gets 0666 less the umask, as `fs::write` gives,
    // and an old file keeps its permissions.
    #[cfg(unix)]
    let (builder, old) = {
        use std::os::unix::fs::PermissionsExt;
        let mut builder = builder;
        builder.permissions(std::fs::Permissions::from_mode(0o666));
        (
            builder,
            std::fs::metadata(path).ok().map(|m| m.permissions()),
        )
    };
    let mut temp = builder.tempfile_in(folder)?;
    #[cfg(unix)]
    if let Some(permissions) = old {
        temp.as_file().set_permissions(permissions)?;
    }
    write(temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

impl Studio {
    /// Reads the community formats.
    pub(super) fn browse_community(&mut self) {
        self.spawn(studio_exchange::community, |s, cups, _| match cups {
            Ok(cups) => s.community = Some(cups),
            Err(e) => s.community_error = e,
        });
    }

    pub fn library_tab(&mut self, tab: Library) {
        if self.exchanging {
            return;
        }
        self.library = Some(tab);
        self.exchange.clear();
        self.community_error.clear();
        if tab == Library::Community && self.community.is_none() {
            self.browse_community();
        }
    }

    /// Opens the import sheet.
    pub fn import_rules(&mut self) {
        self.library = Some(Library::Import);
        self.exchange.clear();
        self.format_preview = None;
        set_text(&mut self.import_text, "");
    }

    /// Imports the text in the import sheet.
    pub fn import_pasted(&mut self) {
        if self.exchanging {
            return;
        }
        self.exchanging = true;
        self.exchange = "Reading the rules…".into();
        let text = self.import_text.text.clone();
        self.spawn(
            move || import_text(&text),
            |s, imported, _| s.imported(imported, "Import failed. "),
        );
    }

    /// The end of an exchange: `message` shows, if any.
    fn exchanged(&mut self, message: String) {
        self.exchange = message;
        self.exchanging = false;
    }

    fn imported(&mut self, imported: Result<Imported, String>, failure: &str) {
        match imported {
            Ok(Imported::Preview(preview)) => {
                self.library = Some(Library::PvPRank);
                self.format_preview = Some(preview);
                self.exchanged(String::new());
            }
            Ok(Imported::Open(draft, id)) => self.open_format(draft, id),
            Ok(Imported::Converted(Converted { value, notes })) => {
                self.open_format(value, None);
                // An unsaved format that closed keeps its notice.
                let left = std::mem::take(&mut self.notice);
                self.notice = [notes, vec![left]].concat().join(" ").trim().into();
            }
            Ok(Imported::Message(message)) => self.exchanged(message),
            Err(e) => self.exchanged(format!("{failure}{e}")),
        }
    }

    /// Asks for a file and imports it.
    pub fn import(&mut self, tx: &mut Tx) {
        if self.exchanging {
            return;
        }
        self.exchanging = true;
        self.exchange = "Select a file.".into();
        let options = FileDialogOptions {
            title: "Import rules".into(),
            ..Default::default()
        }
        .filter("JSON", &["json"]);
        tx.open_file(options, move |s: &mut Studio, picked, _| match picked {
            Ok(None) => s.exchanged(String::new()),
            Err(e) => s.exchanged(format!("Import failed. {e}")),
            Ok(Some(path)) => s.spawn(
                move || import_file(path),
                |s, imported, _| s.imported(imported, "Import failed. "),
            ),
        });
    }

    /// Lists the formats published on PvPRank.
    pub fn browse_published(&mut self) {
        if self.exchanging {
            return;
        }
        self.exchanging = true;
        self.exchange = "Loading public formats…".into();
        self.spawn(studio_exchange::published, |s, entries, _| match entries {
            Ok(entries) => {
                s.published = Some(entries);
                s.exchanged(String::new());
            }
            Err(e) => s.exchanged(e),
        });
    }

    /// The designer typed a PvPRank link.
    pub fn link_edited(&mut self) {
        self.exchange.clear();
    }

    /// Reads the PvPRank format at `link` and previews it.
    pub fn fetch_format(&mut self, link: String) {
        if self.exchanging {
            return;
        }
        self.exchanging = true;
        self.exchange = "Loading format…".into();
        self.spawn(
            move || studio_exchange::import_published(&link).and_then(preview),
            |s, imported, _| s.imported(imported, ""),
        );
    }

    /// Counts the eligible forms of the previewed format again, after new game data.
    pub(super) fn count_preview(&mut self) {
        let Some(shown) = self.format_preview.as_ref().map(|p| p.draft.clone()) else {
            return;
        };
        let draft = shown.clone();
        self.spawn(
            move || Ok(studio_formats::eligible(&draft)?.len()),
            move |s, count, _| {
                if !s.format_preview.as_ref().is_some_and(|p| p.draft == shown) {
                    return;
                }
                match count {
                    Ok(count) => {
                        s.format_preview = Some(FormatPreview {
                            draft: shown,
                            count,
                        })
                    }
                    Err(e) => {
                        s.format_preview = None;
                        s.exchange = e;
                    }
                }
            },
        );
    }

    pub fn back_to_formats(&mut self) {
        self.format_preview = None;
        self.exchange.clear();
    }

    /// Shows the GO search of the rules, to copy or to save.
    pub fn show_search(&mut self) {
        if self.exchanging {
            return;
        }
        let draft = self.draft();
        self.exchanging = true;
        self.exchange = "Preparing the search…".into();
        self.go_search = None;
        self.spawn(
            move || compute(|| studio_exchange::search(&draft)),
            |s, search, _| match search {
                Ok(search) => {
                    set_text(&mut s.search_query, &search.query);
                    s.go_search = Some(search);
                    s.exchanged(String::new());
                }
                Err(e) => s.exchanged(format!("Export failed. {e}")),
            },
        );
    }

    /// Exports the rules as `kind`, and asks where to save.
    pub fn export(&mut self, kind: ExportKind) {
        if self.exchanging {
            return;
        }
        self.exchanging = true;
        self.exchange = "Preparing export…".into();
        self.go_search = None;
        let (draft, revision) = (self.draft(), self.current_revision());
        let run = self.run.clone();
        self.spawn(
            move || export_text(&draft, kind, revision, run.as_ref()),
            move |s, text, tx| match text {
                Ok(text) => s.write(kind, text, tx),
                Err(e) => s.exchanged(e),
            },
        );
    }

    pub fn copy_search(&mut self, tx: &mut Tx) {
        if let Some(search) = &self.go_search {
            tx.copy(search.query.clone());
            self.exchange = "Copied the search. Paste it in the search field of Pokémon GO.".into();
        }
    }

    /// Asks where to save `text`, then writes it on a worker thread.
    fn write(&mut self, kind: ExportKind, text: Converted<String>, tx: &mut Tx) {
        let (title, name) = export_file(kind);
        let extension = name.split('.').nth(1).unwrap_or_default();
        let options = FileDialogOptions {
            title: if kind == ExportKind::Licenses {
                title.into()
            } else {
                format!("Export {title}")
            },
            file_name: Some(name.into()),
            ..Default::default()
        }
        .filter(title, &[extension]);
        tx.save_file(options, move |s: &mut Studio, picked, _| match picked {
            Ok(None) => s.exchanged(String::new()),
            Err(e) => s.exchanged(format!("Export failed. {e}")),
            Ok(Some(path)) => s.spawn(
                move || {
                    replace_file(&path, |file| file.write_all(text.value.as_bytes()))
                        .map_err(|e| e.to_string())
                },
                move |s, written, _| {
                    let notes: String = text.notes.iter().map(|n| format!(" {n}")).collect();
                    s.exchanged(match written {
                        Ok(()) if kind == ExportKind::Licenses => "Saved licenses.".into(),
                        Ok(()) => format!("Saved {title}.{notes}"),
                        Err(e) => format!("Export failed. {e}"),
                    })
                },
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESULTS: [ExportKind; 3] = [ExportKind::Rankings, ExportKind::Matrix, ExportKind::Report];

    fn completed(draft: &Draft) -> Run {
        Run {
            draft: draft.clone(),
            report: Arc::new(studio_analysis::analyze(draft).unwrap()),
            time: String::new(),
        }
    }

    #[test]
    fn a_matching_run_gives_the_same_files_as_a_new_analysis() {
        let draft = Draft::default();
        let mut run = completed(&draft);
        for kind in RESULTS {
            let fresh = export_text(&draft, kind, None, None).unwrap();
            let ready = export_text(&draft, kind, None, Some(&run)).unwrap();
            assert_eq!(ready.value, fresh.value);
        }
        // Mark one move so that a second analysis cannot pass as reuse.
        Arc::get_mut(&mut run.report).unwrap().rows[0].moves[0] = "TEST_MOVE".into();
        for kind in RESULTS {
            let text = export_text(&draft, kind, None, Some(&run)).unwrap();
            assert!(text.value.contains("TEST_MOVE"), "{kind:?}");
        }
        // A name change keeps the same scores but the draft no longer matches.
        run.draft.name.push_str(" (old)");
        let text = export_text(&draft, ExportKind::Report, None, Some(&run)).unwrap();
        assert!(!text.value.contains("TEST_MOVE"));
    }

    #[test]
    fn an_edit_after_a_run_uses_a_new_analysis() {
        let draft = Draft::default();
        let run = completed(&draft);
        let changed = Draft {
            shields: 0,
            ..draft
        };
        for kind in RESULTS {
            let text = export_text(&changed, kind, None, Some(&run)).unwrap();
            assert_eq!(
                text.value,
                studio_exchange::export(&changed, kind.label(), None).unwrap()
            );
        }
    }

    #[test]
    fn an_invalid_edit_during_a_run_stops_the_export() {
        let draft = Draft::default();
        let report = completed(&draft).report;
        let mut unnamed = draft.clone();
        unnamed.name.clear();
        let mut team = draft.clone();
        team.advanced
            .get_or_insert_default()
            .roster
            .get_or_insert_default()
            .factions
            .push(vec![]);
        for invalid in [unnamed, team] {
            let mut s = super::super::tests::studio();
            s.editor = edit(&draft);
            let version = s.version;
            s.change(edit(&invalid), false);
            s.ranked(version, report.clone(), None);
            let run = s.run.as_ref().unwrap();
            assert_eq!(run.draft, invalid);
            let error = studio_analysis::analyze(&invalid).unwrap_err();
            for kind in RESULTS {
                let result = export_text(&invalid, kind, None, Some(run));
                assert_eq!(result.unwrap_err(), format!("Export failed. {error}"));
            }
        }
    }

    #[test]
    fn a_failed_export_keeps_the_old_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("rankings.csv");
        std::fs::write(&path, "old").unwrap();
        let failed = replace_file(&path, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("disk full"))
        });
        assert_eq!(failed.unwrap_err().to_string(), "disk full");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
        replace_file(&path, |file| file.write_all(b"new")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn an_export_keeps_the_mode_of_the_old_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("project.json");
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        std::fs::write(&path, "old").unwrap();
        for restricted in [0o600, 0o640, 0o400] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(restricted)).unwrap();
            replace_file(&path, |file| file.write_all(b"new")).unwrap();
            assert_eq!(mode(&path), restricted);
        }
        // A new file gets the same mode as `fs::write` gives under this umask.
        let usual = folder.path().join("usual.txt");
        std::fs::write(&usual, "").unwrap();
        let new = folder.path().join("new.csv");
        replace_file(&new, |file| file.write_all(b"new")).unwrap();
        assert_eq!(mode(&new), mode(&usual));
    }
}
