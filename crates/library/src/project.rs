use super::{Library, Revision, error, parse_id, write};
use pvpoke_rust::gamemaster::{GameMaster, Rules};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use studio_analysis::{ENGINES, METHODS};
use studio_formats::{Data, PVPOKE_LICENSE as LICENSE, Source, custom_setup, data, setup, sha256};

const MAX_PROJECT_MIB: usize = 64;
/// A game master takes approximately 1 MiB, and a project can hold more than one.
pub const MAX_PROJECT_BYTES: usize = MAX_PROJECT_MIB * 1024 * 1024;
const MAX_REVISIONS: usize = 256;
const MAX_SNAPSHOTS: usize = 48;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u32,
    project: Project,
    sha256: String,
}

/// Version 1 has one snapshot for all revisions, and older Studio builds can read it. Version 2
/// adds the other snapshots that the revisions refer to.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Project {
    active: String,
    revisions: Vec<Revision>,
    snapshot: Snapshot,
    #[serde(
        rename = "otherSnapshots",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    others: Vec<Snapshot>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    source: String,
    license: String,
    data_sha256: String,
    game_master: String,
}

fn check_size(text: &str) -> Result<(), String> {
    if text.len() > MAX_PROJECT_BYTES {
        return Err(format!("The project exceeds {MAX_PROJECT_MIB} MiB."));
    }
    Ok(())
}

impl Snapshot {
    /// The game master, or none when it is the one in use.
    fn validate(&self, current: &Data) -> Result<Option<GameMaster>, String> {
        if sha256(self.game_master.as_bytes()) != self.data_sha256 {
            return Err("A game master of the project does not match its SHA-256.".into());
        }
        if self.license != LICENSE {
            return Err("The project does not contain the PvPoke license.".into());
        }
        let source: Source = serde_json::from_str(&self.source)
            .map_err(|e| format!("Invalid data source in the project. {e}"))?;
        let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if source.repository != "pvpoke/pvpoke"
            || source.commit.len() != 40
            || !source.commit.bytes().all(hex)
        {
            return Err("The game data of the project does not come from a PvPoke commit.".into());
        }
        if self.data_sha256 == current.sha256 {
            return Ok(None);
        }
        let gm = GameMaster::parse(self.game_master.as_bytes(), Rules::PvPRank)
            .map_err(|e| format!("Invalid game master in the project. {e}"))?;
        Ok(Some(gm))
    }
}

impl Project {
    fn checksum(&self) -> Result<String, String> {
        Ok(sha256(&serde_json::to_vec(self).map_err(error)?))
    }

    fn version(&self) -> u32 {
        if self.others.is_empty() { 1 } else { 2 }
    }

    fn snapshots(&self) -> impl Iterator<Item = &Snapshot> {
        std::iter::once(&self.snapshot).chain(&self.others)
    }

    fn validate(&self, db: &Library) -> Result<(), String> {
        let current = data();
        if !(1..=MAX_REVISIONS).contains(&self.revisions.len()) {
            return Err(format!(
                "A project must contain 1 to {MAX_REVISIONS} revisions."
            ));
        }
        if self.others.len() >= MAX_SNAPSHOTS {
            return Err(format!(
                "A project can contain {MAX_SNAPSHOTS} versions of the game data or less."
            ));
        }
        let mut masters = HashMap::new();
        for kept in self.snapshots() {
            let master = kept.validate(current)?;
            if masters.insert(kept.data_sha256.as_str(), master).is_some() {
                return Err("The project contains the same game data two times.".into());
            }
        }
        let mut used = HashSet::new();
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
            let Some(master) = masters.get(revision.data_sha256.as_str()) else {
                return Err(format!(
                    "The project does not contain the game data of revision {}.",
                    revision.id
                ));
            };
            used.insert(&revision.data_sha256);
            if !ENGINES.contains(&revision.engine.as_str())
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
            // The official lists of a cup belong to the data in use. Other data has none here.
            match master {
                None => setup(&current.gm, &revision.draft),
                Some(gm) => custom_setup(gm, &revision.draft),
            }
            .map_err(|e| format!("Revision {}. {e}", revision.id))?;
        }
        if used.len() != masters.len() {
            return Err("The project contains game data that no revision uses.".into());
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
    /// contains this revision, and the game data that no other revision
    /// uses. Return the number of deleted revisions.
    pub fn delete_project(&self, id: &str) -> Result<usize, String> {
        let id = parse_id(id)?;
        let tx = write(&self.0)?;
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
        tx.execute(
            "DELETE FROM snapshot WHERE digest NOT IN (SELECT digest FROM revision)",
            [],
        )
        .map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(deleted)
    }

    fn snapshot(&self, digest: &str) -> Result<Snapshot, String> {
        self.0
            .query_row(
                "SELECT data,source FROM snapshot WHERE digest = ?1",
                [digest],
                |row| {
                    Ok(Snapshot {
                        game_master: row.get(0)?,
                        source: row.get(1)?,
                        license: LICENSE.into(),
                        data_sha256: digest.to_owned(),
                    })
                },
            )
            .map_err(|e| format!("Cannot load the project snapshot. {e}"))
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
        if revisions.is_empty() {
            return Err("Project revision not found.".into());
        }
        let mut digests: Vec<&str> = vec![];
        for revision in &revisions {
            if !digests.contains(&revision.data_sha256.as_str()) {
                digests.push(&revision.data_sha256);
            }
        }
        // Do not load data that the archive cannot hold.
        if digests.len() > MAX_SNAPSHOTS {
            return Err(format!(
                "The project uses more than {MAX_SNAPSHOTS} versions of the game data."
            ));
        }
        let mut snapshots = digests.into_iter().map(|digest| self.snapshot(digest));
        let project = Project {
            active: id.to_owned(),
            snapshot: snapshots.next().ok_or("Project revision not found.")??,
            others: snapshots.collect::<Result<_, _>>()?,
            revisions,
        };
        project.validate(self)?;
        let archive = Archive {
            version: project.version(),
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
        if !(1..=2).contains(&archive.version) {
            return Err(format!("Unsupported project version {}.", archive.version));
        }
        let project = archive.project;
        if project.version() != archive.version {
            return Err("The project version does not match its game data.".into());
        }
        if project.checksum()? != archive.sha256 {
            return Err("The project checksum does not match its contents.".into());
        }
        project.validate(self)?;
        let tx = write(&self.0)?;
        for kept in project.snapshots() {
            tx.execute(
                "INSERT INTO snapshot(digest,data,source) VALUES (?1,?2,?3)
                 ON CONFLICT(digest) DO UPDATE SET data = excluded.data, source = excluded.source
                 WHERE data <> excluded.data",
                params![kept.data_sha256, kept.game_master, kept.source],
            )
            .map_err(error)?;
        }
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
