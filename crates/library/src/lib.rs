mod kept;
mod project;
mod work;
pub use kept::{keep_data, use_kept_data};

use directories::ProjectDirs;
pub use project::MAX_PROJECT_BYTES;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use studio_analysis::{ENGINE, METHOD};
use studio_formats::{Data, Draft, built_in, data, setup};
pub use work::{Saved, Work, keep_work, kept_work};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Revision {
    pub id: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub parent: Option<String>,
    pub draft: Draft,
    pub created: String,
    pub data_sha256: String,
    pub engine: String,
    pub method: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    pub format_id: String,
    pub slug: String,
    pub version: u32,
    pub set_id: String,
    pub snapshot: String,
}

pub struct Library(Connection);

const SCHEMA: i64 = 4;

/// The source of the only game data that Studio had before schema 4. It is a literal because a
/// later Studio build can contain other data.
const FIRST_SOURCE: &str = concat!(
    r#"{"repository":"pvpoke/pvpoke","commit":"e19c05632673bfa9b5f4ea6e4516fb76e1c5297e","#,
    r#""blob":"44ac91a859bf300cbabef8d23b71058adca07ffb"}"#,
    "\n"
);

fn error(e: impl std::fmt::Display) -> String {
    format!("Cannot access local revisions. {e}")
}

/// The folder of the local data, which `PVPRANK_STUDIO_HOME` can replace.
fn folder() -> Result<PathBuf, String> {
    let dir = match env::var_os("PVPRANK_STUDIO_HOME") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => ProjectDirs::from("win", "PvPRank", "Studio")
            .ok_or("No application data directory.")?
            .data_local_dir()
            .to_owned(),
    };
    fs::create_dir_all(&dir).map_err(error)?;
    Ok(dir)
}

/// Replaces a file in one step, so that a stop of Studio cannot leave a part of it.
fn replace_file(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(folder.join(name))?;
    Ok(())
}

fn schema(db: &Connection) -> Result<i64, String> {
    let schema = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(error)?;
    if !(0..=SCHEMA).contains(&schema) {
        return Err(format!(
            "Library version {schema} is unsupported. Open it with a newer Studio build."
        ));
    }
    Ok(schema)
}

/// Starts a change of the library. It waits for the change of another process before it reads.
fn write(db: &Connection) -> Result<Transaction<'_>, String> {
    Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(error)
}

/// Copies the library to `studio.v3.sqlite3` before a migration from schema 3, because an older
/// build refuses the new schema.
fn back_up(db: &Connection, schema: i64) -> Result<(), String> {
    // A library in memory has no path.
    let Some(path) = db.path().filter(|path| !path.is_empty()).map(Path::new) else {
        return Ok(());
    };
    let folder = path.parent().unwrap_or(Path::new("."));
    let copy = tempfile::NamedTempFile::new_in(folder).map_err(error)?;
    // SQLite cannot copy a library in the transaction that locks it, so another connection reads it.
    Connection::open(path)
        .and_then(|db| db.execute("VACUUM INTO ?1", [copy.path().to_string_lossy()]))
        .map_err(error)?;
    copy.persist(path.with_extension(format!("v{schema}.sqlite3")))
        .map_err(error)?;
    Ok(())
}

/// Changes an older library to the current schema, or leaves it as it was.
fn migrate(db: &Connection) -> Result<(), String> {
    // A second Studio can migrate the library at the same time. Read the schema under the lock.
    let tx = write(db)?;
    let schema = schema(&tx)?;
    if (1..SCHEMA).contains(&schema) {
        back_up(&tx, schema)?;
    }
    if schema < 2 {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS revision (
                id INTEGER PRIMARY KEY,
                parent INTEGER REFERENCES revision(id),
                draft TEXT NOT NULL,
                created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                digest TEXT NOT NULL, engine TEXT NOT NULL, method TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS revision_parent ON revision(parent);
            CREATE TABLE IF NOT EXISTS snapshot (digest TEXT PRIMARY KEY, data TEXT NOT NULL);",
        )
        .map_err(error)?;
    }
    if schema < 3 {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS publication (
                revision INTEGER NOT NULL REFERENCES revision(id),
                format_id TEXT NOT NULL, receipt TEXT NOT NULL,
                UNIQUE(revision, format_id)
            );",
        )
        .map_err(error)?;
    }
    if schema < 4 {
        tx.execute_batch(
            "ALTER TABLE snapshot RENAME TO old_snapshot;
            CREATE TABLE snapshot (
                digest TEXT PRIMARY KEY, data TEXT NOT NULL, source TEXT NOT NULL
            );",
        )
        .map_err(error)?;
        tx.execute(
            "INSERT INTO snapshot(digest,data,source) SELECT digest,data,?1 FROM old_snapshot",
            [FIRST_SOURCE],
        )
        .map_err(error)?;
        tx.execute_batch("DROP TABLE old_snapshot;")
            .map_err(error)?;
    }
    if schema < 2 {
        // Schema 1 has revisions, but not their game data.
        keep_snapshot(&tx, built_in())?;
    }
    tx.pragma_update(None, "user_version", SCHEMA)
        .map_err(error)?;
    tx.commit().map_err(error)
}

fn keep_snapshot(tx: &Transaction<'_>, data: &Data) -> Result<(), String> {
    // Even an ignored insert copies the full game master when SQLite binds the parameters.
    if tx
        .prepare("SELECT 1 FROM snapshot WHERE digest = ?1")
        .and_then(|mut stmt| stmt.exists([&data.sha256]))
        .map_err(error)?
    {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO snapshot(digest,data,source) VALUES (?1,?2,?3)",
        params![data.sha256, data.game_master, data.source],
    )
    .map_err(error)?;
    Ok(())
}

impl Library {
    pub fn open() -> Result<Self, String> {
        Self::prepare(Connection::open(folder()?.join("studio.sqlite3")).map_err(error)?)
    }

    fn prepare(db: Connection) -> Result<Self, String> {
        db.pragma_update(None, "foreign_keys", true)
            .map_err(error)?;
        if schema(&db)? < SCHEMA {
            migrate(&db)?;
        }
        Ok(Self(db))
    }

    /// Saves rules on the game data in use. The parent can use other game data.
    pub fn save(&self, draft: &Draft, parent: Option<&str>) -> Result<String, String> {
        let tx = write(&self.0)?;
        let id = Self::insert(&tx, draft, parent)?;
        tx.commit().map_err(error)?;
        Ok(id)
    }

    /// Saves the edits of the revision `from`. SQLite can give the ID of a deleted revision to
    /// another one, so the stored rules must also agree.
    pub fn save_edits(&self, draft: &Draft, from: &Saved) -> Result<String, String> {
        let tx = write(&self.0)?;
        self.require(from)?;
        let id = Self::insert(&tx, draft, Some(&from.id))?;
        tx.commit().map_err(error)?;
        Ok(id)
    }

    fn require(&self, saved: &Saved) -> Result<(), String> {
        if self.has(saved)? {
            return Ok(());
        }
        Err(format!(
            "Revision {} is no longer in the history. Save the edits as a new project.",
            saved.id
        ))
    }

    /// Whether the history has the revision `saved` with the same rules.
    pub fn has(&self, saved: &Saved) -> Result<bool, String> {
        Ok(self.find_draft(&saved.id)?.as_ref() == Some(&saved.draft))
    }

    fn insert(tx: &Transaction<'_>, draft: &Draft, parent: Option<&str>) -> Result<String, String> {
        let data = data();
        setup(&data.gm, draft)?;
        let json = serde_json::to_string(draft).map_err(error)?;
        let parent = parent.map(parse_id).transpose()?;
        if let Some(id) = parent {
            project::check_capacity(tx, id)?;
        }
        keep_snapshot(tx, data)?;
        let saved = tx
            .execute(
                "INSERT INTO revision(parent,draft,digest,engine,method)
                 SELECT ?1,?2,?3,?4,?5 WHERE ?1 IS NULL OR EXISTS (
                    SELECT 1 FROM revision WHERE id = ?1
                 )",
                params![parent, json, data.sha256, ENGINE, METHOD],
            )
            .map_err(error)?;
        if saved == 0 {
            return Err("Select an existing parent revision.".into());
        }
        Ok(tx.last_insert_rowid().to_string())
    }

    /// Records the link of `saved`. Another process can replace the revision during the publication,
    /// so the stored rules must still agree.
    pub fn record_publication(&self, saved: &Saved, receipt: &Publication) -> Result<(), String> {
        let tx = write(&self.0)?;
        self.require(saved)?;
        tx.execute(
            "INSERT INTO publication(revision, format_id, receipt) VALUES (?1, ?2, ?3)
            ON CONFLICT(revision, format_id) DO UPDATE SET receipt=excluded.receipt",
            params![
                parse_id(&saved.id)?,
                receipt.format_id,
                serde_json::to_string(receipt).map_err(error)?
            ],
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }

    pub fn last_publication(&self, id: &str) -> Result<Option<Publication>, String> {
        let record: Option<String> = self
            .0
            .query_row(
                "SELECT receipt FROM publication WHERE revision=?1 ORDER BY rowid DESC LIMIT 1",
                params![parse_id(id)?],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        record
            .map(|s| serde_json::from_str(&s).map_err(error))
            .transpose()
    }

    pub fn draft_by_id(&self, id: &str) -> Result<Draft, String> {
        self.find_draft(id)?
            .ok_or_else(|| format!("Unknown revision {id}."))
    }

    fn find_draft(&self, id: &str) -> Result<Option<Draft>, String> {
        let Ok(id) = parse_id(id) else {
            return Ok(None);
        };
        let json: Option<String> = self
            .0
            .query_row("SELECT draft FROM revision WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(error)?;
        json.map(|json| serde_json::from_str(&json).map_err(error))
            .transpose()
    }

    pub fn history(&self) -> Result<Vec<Revision>, String> {
        let mut stmt = self.0.prepare(
            "SELECT id,parent,draft,created,digest,engine,method FROM revision ORDER BY id DESC",
        ).map_err(error)?;
        Self::revisions(stmt.query([]).map_err(error)?)
    }

    fn revisions(mut rows: rusqlite::Rows<'_>) -> Result<Vec<Revision>, String> {
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(error)? {
            let json: String = row.get(2).map_err(error)?;
            result.push(Revision {
                id: row.get::<_, i64>(0).map_err(error)?.to_string(),
                parent: row
                    .get::<_, Option<i64>>(1)
                    .map_err(error)?
                    .map(|v| v.to_string()),
                draft: serde_json::from_str(&json).map_err(error)?,
                created: row.get(3).map_err(error)?,
                data_sha256: row.get(4).map_err(error)?,
                engine: row.get(5).map_err(error)?,
                method: row.get(6).map_err(error)?,
            });
        }
        Ok(result)
    }
}

fn parse_id(id: &str) -> Result<i64, String> {
    id.parse::<i64>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == id)
        .ok_or_else(|| "Invalid revision ID.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_lookup_decodes_only_the_requested_revision() {
        let db = Library::prepare(Connection::open_in_memory().unwrap()).unwrap();
        let draft = Draft::default();
        let parent = db.save(&draft, None).unwrap();
        let child = db.save(&draft, Some(&parent)).unwrap();
        db.0.execute("UPDATE revision SET draft = '{' WHERE id = ?1", [&child])
            .unwrap();

        assert_eq!(db.draft_by_id(&parent).unwrap(), draft);
        let error = db.draft_by_id(&child).unwrap_err();
        assert!(error.starts_with("Cannot access local revisions."));
        assert_eq!(error, db.history().unwrap_err());
    }

    #[test]
    fn a_branch_preserves_its_parent_and_rejects_invalid_edits() {
        let db = Library::prepare(Connection::open_in_memory().unwrap()).unwrap();
        let mut d = Draft::default();
        let parent = db.save(&d, None).unwrap();
        d.shields = 0;
        db.save(&d, Some(&parent)).unwrap();
        d.shields = 2;
        db.save(&d, Some(&parent)).unwrap();
        assert!(db.save(&d, Some("999")).is_err());
        d.shields = 3;
        assert!(db.save(&d, Some(&parent)).is_err());
        let rows = db.history().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].draft, Draft::default());
        assert_eq!(rows[1].parent.as_ref(), Some(&parent));
        assert_eq!(rows[0].parent.as_ref(), Some(&parent));
        assert_eq!(rows[0].draft.shields, 2);
    }
    #[test]
    fn edits_continue_only_the_revision_that_they_started_from() {
        let db = Library::prepare(Connection::open_in_memory().unwrap()).unwrap();
        let draft = Draft::default();
        let saved = Saved {
            id: db.save(&draft, None).unwrap(),
            draft: draft.clone(),
        };
        let edited = Draft {
            shields: 0,
            ..draft.clone()
        };
        let child = db.save_edits(&edited, &saved).unwrap();
        assert_eq!(db.history().unwrap()[0].parent.as_ref(), Some(&saved.id));

        // SQLite gives the ID of the deleted project to the next one.
        db.delete_project(&child).unwrap();
        assert!(db.save_edits(&edited, &saved).is_err());
        let other = Draft {
            name: "Another cup".into(),
            ..draft
        };
        assert_eq!(db.save(&other, None).unwrap(), saved.id);
        assert!(db.save_edits(&edited, &saved).is_err());
        assert_eq!(db.history().unwrap().len(), 1);
    }

    #[test]
    fn publication_links_stay_local_and_do_not_follow_a_copy() {
        let db = Library::prepare(Connection::open_in_memory().unwrap()).unwrap();
        let id = db.save(&Draft::default(), None).unwrap();
        let receipt = Publication {
            format_id: "fmt_local".into(),
            slug: "fixture-name".into(),
            version: 1,
            set_id: "set_example".into(),
            snapshot: "fixture-data".into(),
        };
        let saved = |draft: Draft| Saved {
            id: id.clone(),
            draft,
        };
        db.record_publication(&saved(Draft::default()), &receipt)
            .unwrap();
        // Another process can give the ID to other rules during the publication.
        let other = saved(Draft {
            name: "Another cup".into(),
            ..Draft::default()
        });
        assert!(db.record_publication(&other, &receipt).is_err());
        assert_eq!(db.last_publication(&id).unwrap(), Some(receipt));
        let archive = db.export_project(&id).unwrap();
        assert!(!archive.contains("fixture-name"));
        let imported = db.import_project(&archive).unwrap();
        assert!(db.last_publication(&imported.id).unwrap().is_none());
    }

    #[test]
    fn a_save_waits_for_the_change_of_another_process() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("studio.sqlite3");
        let open = || Library::prepare(Connection::open(&path).unwrap()).unwrap();
        let other = open();
        let root = other.save(&Draft::default(), None).unwrap();
        let change = Transaction::new_unchecked(&other.0, TransactionBehavior::Immediate).unwrap();
        std::thread::scope(|scope| {
            let save = scope.spawn(|| open().save(&Draft::default(), Some(&root)));
            // The save starts during the change. If it reads first, neither of the two can end.
            std::thread::sleep(std::time::Duration::from_millis(300));
            Library::insert(&change, &Draft::default(), Some(&root)).unwrap();
            change.commit().unwrap();
            save.join().unwrap().unwrap();
        });
        assert_eq!(other.history().unwrap().len(), 3);
    }

    #[test]
    fn a_migration_keeps_a_copy_that_the_older_build_can_open() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("studio.sqlite3");
        let version = |db: &Connection| -> i64 {
            db.pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap()
        };
        let old = Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE snapshot (digest TEXT PRIMARY KEY, data TEXT NOT NULL);
            INSERT INTO snapshot VALUES ('d','old data');
            PRAGMA user_version = 3;",
        )
        .unwrap();
        drop(old);
        let new = Library::prepare(Connection::open(&path).unwrap()).unwrap();
        assert_eq!(version(&new.0), SCHEMA);
        let copy = Connection::open(folder.path().join("studio.v3.sqlite3")).unwrap();
        assert_eq!(version(&copy), 3);
        let data: String = copy
            .query_row("SELECT data FROM snapshot", [], |r| r.get(0))
            .unwrap();
        assert_eq!(data, "old data");
        drop((new, copy));

        // A new library and a library with the current schema have nothing to copy.
        Library::prepare(Connection::open(&path).unwrap()).unwrap();
        Library::prepare(Connection::open(folder.path().join("new.sqlite3")).unwrap()).unwrap();
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3);
    }

    #[test]
    fn unknown_schemas_are_read_protected() {
        let db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "user_version", 5).unwrap();
        assert!(Library::prepare(db).is_err());
    }

    #[test]
    fn a_schema_three_library_keeps_its_rows_and_names_the_source_of_its_data() {
        let old = Connection::open_in_memory().unwrap();
        old.execute_batch(
            "CREATE TABLE revision (
                id INTEGER PRIMARY KEY, parent INTEGER REFERENCES revision(id),
                draft TEXT NOT NULL, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                digest TEXT NOT NULL, engine TEXT NOT NULL, method TEXT NOT NULL
            );
            CREATE INDEX revision_parent ON revision(parent);
            CREATE TABLE snapshot (digest TEXT PRIMARY KEY, data TEXT NOT NULL);
            CREATE TABLE publication (
                revision INTEGER NOT NULL REFERENCES revision(id),
                format_id TEXT NOT NULL, receipt TEXT NOT NULL, UNIQUE(revision, format_id)
            );
            PRAGMA user_version = 3;",
        )
        .unwrap();
        let draft = serde_json::to_string(&Draft::default()).unwrap();
        for parent in [None, Some(1)] {
            old.execute(
                "INSERT INTO revision(parent,draft,created,digest,engine,method)
                 VALUES (?1,?2,'2026-01-02 03:04:05',?3,?4,?5)",
                params![parent, draft, built_in().sha256, ENGINE, METHOD],
            )
            .unwrap();
        }
        old.execute(
            "INSERT INTO snapshot VALUES (?1,?2)",
            params![built_in().sha256, built_in().game_master],
        )
        .unwrap();
        let receipt = r#"{"formatId":"f","slug":"s","version":1,"setId":"t","snapshot":"d"}"#;
        old.execute("INSERT INTO publication VALUES (2,'f',?1)", [receipt])
            .unwrap();

        let db = Library::prepare(old).unwrap();
        let rows = db.history().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].parent.as_deref(), Some("1"));
        assert_eq!(rows[1].created, "2026-01-02 03:04:05");
        assert_eq!(db.last_publication("2").unwrap().unwrap().slug, "s");
        let (text, source): (String, String) =
            db.0.query_row("SELECT data,source FROM snapshot", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(text, built_in().game_master);
        assert_eq!(source, FIRST_SOURCE);
        assert!(source.contains("e19c05632673bfa9b5f4ea6e4516fb76e1c5297e"));
        let project = db.export_project("2").unwrap();
        let reopened = Library::prepare(db.0).unwrap();
        assert_eq!(reopened.export_project("2").unwrap(), project);
    }
}
