use super::{Library, Revision, error, parse_id};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use studio_analysis::{DATA_SHA256, ENGINES, METHODS};
use studio_formats::{PVPOKE_LICENSE as LICENSE, PVPOKE_SOURCE as SOURCE, setup, snapshot};

pub const MAX_PROJECT_BYTES: usize = 4 * 1024 * 1024;
const MAX_REVISIONS: usize = 256;
pub(super) use studio_formats::GAME_MASTER;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u32,
    project: Project,
    sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Project {
    active: String,
    revisions: Vec<Revision>,
    snapshot: Snapshot,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    source: String,
    license: String,
    data_sha256: String,
    game_master: String,
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn check_size(text: &str) -> Result<(), String> {
    if text.len() > MAX_PROJECT_BYTES {
        return Err("The project exceeds 4 MiB.".into());
    }
    Ok(())
}

impl Project {
    fn checksum(&self) -> Result<String, String> {
        Ok(digest(&serde_json::to_vec(self).map_err(error)?))
    }

    fn validate(&self, db: &Library) -> Result<(), String> {
        let data = &self.snapshot;
        if data.data_sha256 != DATA_SHA256
            || digest(data.game_master.as_bytes()) != DATA_SHA256
            || data.source != SOURCE
            || data.license != LICENSE
        {
            return Err("The project snapshot does not match this Studio build.".into());
        }
        if !(1..=MAX_REVISIONS).contains(&self.revisions.len()) {
            return Err(format!(
                "A project must contain 1 to {MAX_REVISIONS} revisions."
            ));
        }
        let mut seen = HashSet::new();
        let mut date =
            db.0.prepare("SELECT datetime(?1, '+0 seconds') IS ?1")
                .map_err(error)?;
        for (i, revision) in self.revisions.iter().enumerate() {
            parse_id(&revision.id)?;
            match &revision.parent {
                None if i == 0 => (),
                Some(parent) if seen.contains(parent) => (),
                _ => return Err(format!("Invalid parent for revision {}.", revision.id)),
            }
            if !seen.insert(&revision.id) {
                return Err(format!("Duplicate revision {}.", revision.id));
            }
            if revision.data_sha256 != DATA_SHA256
                || !ENGINES.contains(&revision.engine.as_str())
                || !METHODS.contains(&revision.method.as_str())
            {
                return Err(format!("Unsupported inputs for revision {}.", revision.id));
            }
            if revision.created.len() != 19
                || !date
                    .query_row([&revision.created], |r| r.get::<_, bool>(0))
                    .map_err(error)?
            {
                return Err(format!(
                    "Invalid creation time for revision {}.",
                    revision.id
                ));
            }
            setup(snapshot()?, &revision.draft)
                .map_err(|e| format!("Revision {}. {e}", revision.id))?;
        }
        if !seen.contains(&self.active) {
            return Err("The active revision is missing.".into());
        }
        Ok(())
    }
}

const PROJECT_TREE: &str = "WITH RECURSIVE
    ancestors(id,parent) AS (
        SELECT id,parent FROM revision WHERE id = ?1
        UNION SELECT r.id,r.parent FROM revision r JOIN ancestors a ON r.id = a.parent
    ),
    tree(id) AS (
        SELECT id FROM ancestors WHERE parent IS NULL
        UNION SELECT r.id FROM revision r JOIN tree t ON r.parent = t.id
    )";

pub(super) fn check_capacity(db: &rusqlite::Connection, parent: i64) -> Result<(), String> {
    let size: i64 = db
        .query_row(
            &format!("{PROJECT_TREE} SELECT count(*) FROM tree"),
            [parent],
            |row| row.get(0),
        )
        .map_err(error)?;
    if size >= MAX_REVISIONS as i64 {
        return Err(format!(
            "This project has reached the limit of {MAX_REVISIONS} revisions. Save the edits as a new project."
        ));
    }
    Ok(())
}

impl Library {
    /// Delete every revision and publication link in the project that
    /// contains this revision. Return the number of deleted revisions.
    pub fn delete_project(&self, id: &str) -> Result<usize, String> {
        let id = parse_id(id)?;
        let tx = self.0.unchecked_transaction().map_err(error)?;
        tx.execute(
            &format!("{PROJECT_TREE} DELETE FROM publication WHERE revision IN tree"),
            [id],
        )
        .map_err(error)?;
        let deleted = tx
            .execute(
                &format!("{PROJECT_TREE} DELETE FROM revision WHERE id IN tree"),
                [id],
            )
            .map_err(error)?;
        if deleted == 0 {
            return Err("Project revision not found.".into());
        }
        tx.commit().map_err(error)?;
        Ok(deleted)
    }

    pub fn export_project(&self, id: &str) -> Result<String, String> {
        let mut stmt = self
            .0
            .prepare(&format!(
                "{PROJECT_TREE}
            SELECT id,parent,draft,created,digest,engine,method FROM revision
            WHERE id IN tree ORDER BY id LIMIT ?2"
            ))
            .map_err(error)?;
        let revisions = Self::revisions(
            stmt.query(params![parse_id(id)?, MAX_REVISIONS as i64 + 1])
                .map_err(error)?,
        )?;
        let first = revisions.first().ok_or("Project revision not found.")?;
        let game_master = self
            .0
            .query_row(
                "SELECT data FROM snapshot WHERE digest = ?1",
                [&first.data_sha256],
                |row| row.get(0),
            )
            .map_err(|e| format!("Cannot load the project snapshot. {e}"))?;
        let project = Project {
            active: id.to_owned(),
            snapshot: Snapshot {
                source: SOURCE.into(),
                license: LICENSE.into(),
                data_sha256: first.data_sha256.clone(),
                game_master,
            },
            revisions,
        };
        project.validate(self)?;
        let archive = Archive {
            version: 1,
            sha256: project.checksum()?,
            project,
        };
        let text = serde_json::to_string(&archive).map_err(error)?;
        check_size(&text)?;
        Ok(text)
    }

    pub fn import_project(&self, text: &str) -> Result<Revision, String> {
        check_size(text)?;
        let archive: Archive =
            serde_json::from_str(text).map_err(|e| format!("Invalid Studio project. {e}"))?;
        if archive.version != 1 {
            return Err(format!("Unsupported project version {}.", archive.version));
        }
        let project = archive.project;
        if project.checksum()? != archive.sha256 {
            return Err("The project checksum does not match its contents.".into());
        }
        project.validate(self)?;
        let tx = self.0.unchecked_transaction().map_err(error)?;
        tx.execute(
            "INSERT INTO snapshot(digest,data) VALUES (?1,?2)
             ON CONFLICT(digest) DO UPDATE SET data = excluded.data WHERE data <> excluded.data",
            params![DATA_SHA256, project.snapshot.game_master],
        )
        .map_err(error)?;
        let mut ids = HashMap::<String, i64>::new();
        let mut active = None;
        for mut revision in project.revisions {
            let parent = revision.parent.as_ref().map(|old| ids[old]);
            tx.execute(
                "INSERT INTO revision(parent,draft,created,digest,engine,method)
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    parent,
                    serde_json::to_string(&revision.draft).map_err(error)?,
                    revision.created,
                    revision.data_sha256,
                    revision.engine,
                    revision.method
                ],
            )
            .map_err(error)?;
            let id = tx.last_insert_rowid();
            let selected = revision.id == project.active;
            ids.insert(revision.id, id);
            if selected {
                revision.id = id.to_string();
                revision.parent = parent.map(|p| p.to_string());
                active = Some(revision);
            }
        }
        let active = active.ok_or("The active revision is missing.")?;
        tx.commit().map_err(error)?;
        Ok(active)
    }
}

#[cfg(test)]
mod tests;
