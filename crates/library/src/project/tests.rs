use super::*;
use rusqlite::Connection;
use studio_analysis::{ENGINE, METHOD};
use studio_formats::Draft;

fn library() -> Library {
    Library::prepare(Connection::open_in_memory().unwrap()).unwrap()
}

#[test]
fn a_project_copy_preserves_branches_and_active_revision_only_for_its_own_tree() {
    let db = library();
    let mut draft = Draft::default();
    let root = db.save(&draft, None).unwrap();
    draft.shields = 0;
    let active = db.save(&draft, Some(&root)).unwrap();
    draft.shields = 2;
    db.save(&draft, Some(&root)).unwrap();
    draft.name = "Unrelated project".into();
    db.save(&draft, None).unwrap();

    let text = db.export_project(&active).unwrap();
    assert!(!text.contains("Unrelated project"));
    let copy = db.import_project(&text).unwrap();
    assert_ne!(copy.id, active);
    assert_eq!(copy.draft.shields, 0);
    let rows = db.history().unwrap();
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[0].draft.shields, 2);
    assert_eq!(rows[0].parent.as_ref(), Some(&rows[2].id));
    assert_eq!(rows[1].id, copy.id);
    assert_eq!(copy.parent.as_ref(), Some(&rows[2].id));
    assert_eq!(rows[2].parent, None);
    assert_eq!(rows[2].draft, Draft::default());
    assert_eq!(rows[4].parent.as_ref(), Some(&root));
    assert_eq!(rows[5].id, active);
    assert_eq!(rows[5].created, copy.created);
    assert!(db.export_project("999").is_err());
}

#[test]
fn a_fresh_profile_can_reopen_a_project_and_retain_its_provenance() {
    let source = library();
    let draft = Draft {
        name: "L’équipe des étoiles ✨".into(),
        excluded_types: vec!["ice".into()],
        exceptions: vec!["pikachu".into()],
        ..Draft::default()
    };
    source
        .0
        .execute_batch(
            "CREATE TABLE local_state (credential TEXT, grant_name TEXT);
         INSERT INTO local_state VALUES ('fixture-account-key', 'fixture-file-permission');",
        )
        .unwrap();
    let id = source.save(&draft, None).unwrap();
    let text = source.export_project(&id).unwrap();
    assert!(!text.contains("fixture-account-key"));
    assert!(!text.contains("fixture-file-permission"));
    let archive: Archive = serde_json::from_str(&text).unwrap();
    assert_eq!(
        archive.project.snapshot.game_master,
        studio_formats::data().game_master
    );
    assert_eq!(archive.project.snapshot.license, LICENSE);
    assert_eq!(
        archive.project.snapshot.source,
        studio_formats::data().source
    );
    let destination = library();
    let saved = destination.import_project(&text).unwrap();
    assert_eq!(saved.draft, draft);
    assert_eq!(saved.data_sha256, studio_formats::data().sha256);
    assert_eq!(saved.engine, ENGINE);
    assert_eq!(saved.method, METHOD);
    assert_eq!(destination.export_project(&saved.id).unwrap(), text);
}

#[test]
fn a_revision_from_the_previous_engine_pin_can_branch_and_travel() {
    let previous = "f61b7a786a82c71b96d68f84e7e2e6ab20864159";
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    db.0.execute("UPDATE revision SET engine = ?1", [previous])
        .unwrap();
    let child = db.save(&Draft::default(), Some(&root)).unwrap();
    let copy = library();
    copy.import_project(&db.export_project(&child).unwrap())
        .unwrap();
    let engines: Vec<_> = copy
        .history()
        .unwrap()
        .into_iter()
        .map(|r| r.engine)
        .collect();
    assert_eq!(engines, [ENGINE, previous]);
}

#[test]
fn a_revision_from_the_previous_method_can_branch_and_travel() {
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    db.0.execute("UPDATE revision SET method = 'quick-v1'", [])
        .unwrap();
    let child = db.save(&Draft::default(), Some(&root)).unwrap();
    let copy = library();
    copy.import_project(&db.export_project(&child).unwrap())
        .unwrap();
    let methods: Vec<_> = copy
        .history()
        .unwrap()
        .into_iter()
        .map(|r| r.method)
        .collect();
    assert_eq!(methods, [METHOD, "quick-v1"]);
}

#[test]
fn invalid_parents_cannot_create_a_self_link_or_a_new_project() {
    let db = library();
    for id in ["1", "0", "01", "-1", "1e0", "1.0", "../1"] {
        assert!(db.save(&Draft::default(), Some(id)).is_err(), "{id}");
    }
    assert!(db.history().unwrap().is_empty());
}

#[test]
fn a_version_one_profile_keeps_its_original_rows() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE revision (
        id INTEGER PRIMARY KEY, parent INTEGER REFERENCES revision(id), draft TEXT NOT NULL,
        created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, digest TEXT NOT NULL,
        engine TEXT NOT NULL, method TEXT NOT NULL
    ); PRAGMA user_version = 1;",
    )
    .unwrap();
    let old = r#"{"name":"Legacy","cp":1500,"shields":1,"types":[],"excludedTypes":[],"bans":[],"exceptions":[],"shadows":true,"megas":false,"moves":[]}"#;
    db.execute(
        "INSERT INTO revision(id,draft,digest,engine,method) VALUES (7,?1,?2,?3,?4)",
        params![old, studio_formats::data().sha256, ENGINE, METHOD],
    )
    .unwrap();
    let db = Library::prepare(db).unwrap();
    let copy = library()
        .import_project(&db.export_project("7").unwrap())
        .unwrap();
    assert_eq!(copy.draft.name, "Legacy");
    assert_eq!(db.history().unwrap()[0].id, "7");
    assert!(db.save(&copy.draft, Some("7")).is_ok());
}

#[test]
fn interrupted_saves_and_imports_retain_the_last_complete_branch() {
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    let child = db.save(&Draft::default(), Some(&root)).unwrap();
    let text = db.export_project(&child).unwrap();
    db.0.execute_batch(
        "CREATE TRIGGER fail_child BEFORE INSERT ON revision
         WHEN NEW.parent IS NOT NULL BEGIN SELECT RAISE(ABORT, 'Interrupted'); END;",
    )
    .unwrap();
    assert!(
        db.save(&Draft::default(), Some(&child))
            .unwrap_err()
            .contains("Interrupted")
    );
    assert!(
        db.import_project(&text)
            .unwrap_err()
            .contains("Interrupted")
    );
    let reopened = Library::prepare(db.0).unwrap();
    assert_eq!(reopened.history().unwrap().len(), 2);
    assert_eq!(reopened.export_project(&child).unwrap(), text);
}

#[test]
fn import_rejects_damaged_or_unknown_content_without_writing() {
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    let text = db.export_project(&root).unwrap();
    for invalid in [
        "{".to_owned(),
        " ".repeat(MAX_PROJECT_BYTES + 1),
        text.replace("Willpower Cup", "New Cup"),
        text.replacen(r#""version":1"#, r#""version":2"#, 1),
        text.replacen(r#""version":1"#, r#""version":1,"version":1"#, 1),
        text.replacen(r#""active":"1""#, r#""active":"1","path":"../outside""#, 1),
        text.replacen(r#""shields":1"#, r#""shields":1,"grant":"files""#, 1),
        text.replacen(r#""parent":null,"#, "", 1),
        text.replacen(r#""snapshot":"#, r#""missing":"#, 1),
    ] {
        assert!(db.import_project(&invalid).is_err());
    }
    assert_eq!(db.history().unwrap().len(), 1);
}

#[test]
fn the_checksum_cannot_authorize_bad_rules_lineage_or_snapshots() {
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    let child = db.save(&Draft::default(), Some(&root)).unwrap();
    let text = db.export_project(&child).unwrap();
    let mutations: &[fn(&mut Project)] = &[
        |p| p.active = "404".into(),
        |p| p.revisions[1].id = "1".into(),
        |p| p.revisions[1].parent = None,
        |p| p.revisions[0].parent = Some("2".into()),
        |p| p.revisions[1].parent = Some("2".into()),
        |p| p.revisions[1].id = "../outside".into(),
        |p| p.revisions[1].draft.shields = 5,
        |p| p.revisions[1].created = "2023-02-29 04:15:00".into(),
        |p| p.revisions[1].engine.clear(),
        |p| p.revisions[1].method.clear(),
        |p| p.revisions[1].data_sha256.clear(),
        |p| p.snapshot.game_master.push(' '),
        |p| p.snapshot.data_sha256.clear(),
        |p| p.snapshot.license.clear(),
        |p| p.snapshot.source.clear(),
    ];
    for mutate in mutations {
        let mut archive: Archive = serde_json::from_str(&text).unwrap();
        mutate(&mut archive.project);
        archive.sha256 = archive.project.checksum().unwrap();
        let invalid = serde_json::to_string(&archive).unwrap();
        assert!(db.import_project(&invalid).is_err());
    }
    assert_eq!(db.history().unwrap().len(), 2);
}

#[test]
fn oversized_histories_and_damaged_local_data_cannot_be_exported_as_complete() {
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    let other = db.save(&Draft::default(), None).unwrap();
    for _ in 1..MAX_REVISIONS {
        db.save(&Draft::default(), Some(&root)).unwrap();
    }
    let largest = db.export_project(&root).unwrap();
    assert!(library().import_project(&largest).is_ok());
    let error = db.save(&Draft::default(), Some(&root)).unwrap_err();
    assert!(error.contains("256"), "{error}");
    assert_eq!(db.export_project(&root).unwrap(), largest);
    // A database from a previous build may already exceed the archive limit.
    db.0.execute(
        "INSERT INTO revision (parent, draft, digest, engine, method)
        SELECT id, draft, digest, engine, method FROM revision WHERE id = ?1",
        [&root],
    )
    .unwrap();
    assert!(db.export_project(&root).is_err());
    let text = db.export_project(&other).unwrap();
    db.0.execute("UPDATE snapshot SET data = 'invalid'", [])
        .unwrap();
    assert!(db.export_project(&other).is_err());
    let copy = db.import_project(&text).unwrap();
    assert!(db.export_project(&copy.id).is_ok());
}

#[test]
fn deleting_a_format_removes_its_whole_tree_and_keeps_other_formats() {
    let db = library();
    let mut draft = Draft::default();
    let root = db.save(&draft, None).unwrap();
    draft.shields = 0;
    let branch = db.save(&draft, Some(&root)).unwrap();
    draft.shields = 2;
    let leaf = db.save(&draft, Some(&branch)).unwrap();
    draft.name = "Other format".into();
    let other = db.save(&draft, None).unwrap();
    let receipt = crate::Publication {
        format_id: "fmt_local".into(),
        slug: "fixture".into(),
        version: 1,
        set_id: "set_local".into(),
        snapshot: "fixture-data".into(),
    };
    for id in [&leaf, &other] {
        let (id, draft) = (id.clone(), db.draft_by_id(id).unwrap());
        db.record_publication(&crate::Saved { id, draft }, &receipt)
            .unwrap();
    }

    assert_eq!(db.delete_project(&branch).unwrap(), 3);
    let rows = db.history().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, other);
    assert_eq!(db.last_publication(&other).unwrap(), Some(receipt));
    assert!(db.last_publication(&leaf).unwrap().is_none());
    assert!(db.delete_project(&root).is_err());
    assert!(db.delete_project("x").is_err());
}

/// Game data with another timestamp, in which Pikachu has the ID `oldchu`.
fn other_data(timestamp: &str) -> Snapshot {
    let text = &studio_formats::built_in().game_master;
    let mut game_master: serde_json::Value = serde_json::from_str(text).unwrap();
    game_master["timestamp"] = timestamp.into();
    let forms = game_master["pokemon"].as_array_mut().unwrap();
    let pikachu = forms.iter_mut().find(|form| form["speciesId"] == "pikachu");
    pikachu.unwrap()["speciesId"] = "oldchu".into();
    let game_master = game_master.to_string();
    Snapshot {
        source: format!(
            r#"{{"repository":"pvpoke/pvpoke","commit":"{}"}}"#,
            "a".repeat(40)
        ),
        license: LICENSE.into(),
        data_sha256: sha256(game_master.as_bytes()),
        game_master,
    }
}

fn sealed(mut archive: Archive) -> String {
    archive.sha256 = archive.project.checksum().unwrap();
    serde_json::to_string(&archive).unwrap()
}

/// A project whose root uses other data than its child.
fn mixed_project() -> Archive {
    let db = library();
    let root = db.save(&Draft::default(), None).unwrap();
    let child = db.save(&Draft::default(), Some(&root)).unwrap();
    let mut archive: Archive = serde_json::from_str(&db.export_project(&child).unwrap()).unwrap();
    let project = &mut archive.project;
    let current = std::mem::replace(&mut project.snapshot, other_data("2020-01-02 03:04:05"));
    project.others.push(current);
    project.revisions[0].data_sha256 = project.snapshot.data_sha256.clone();
    project.revisions[0].draft.exceptions = vec!["oldchu".into()];
    archive.version = 2;
    archive
}

fn count(db: &Library, table: &str) -> i64 {
    db.0.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_save_reuses_the_snapshot_and_its_original_source() {
    let db = library();
    let draft = Draft::default();
    let root = db.save(&draft, None).unwrap();
    db.0.execute_batch(
        "UPDATE snapshot SET source = 'original';
         CREATE TEMP TRIGGER reject_duplicate BEFORE INSERT ON snapshot
         BEGIN SELECT RAISE(ABORT, 'duplicate snapshot insert'); END;",
    )
    .unwrap();

    db.save(&draft, Some(&root)).unwrap();
    let kept = db.snapshot(&data().sha256).unwrap();
    assert_eq!(kept.game_master, data().game_master);
    assert_eq!(kept.source, "original");
}

#[test]
fn a_missing_snapshot_is_saved_only_with_a_complete_revision() {
    let db = library();
    let draft = Draft::default();
    let root = db.save(&draft, None).unwrap();
    db.delete_project(&root).unwrap();
    assert_eq!(count(&db, "snapshot"), 0);

    assert_eq!(
        db.save(&draft, Some(&root)).unwrap_err(),
        "Select an existing parent revision."
    );
    assert_eq!(count(&db, "snapshot"), 0);
    assert!(db.history().unwrap().is_empty());

    db.save(&draft, None).unwrap();
    let kept = db.snapshot(&data().sha256).unwrap();
    assert_eq!(kept.game_master, data().game_master);
    assert_eq!(kept.source, data().source);
}

#[test]
fn a_version_one_project_from_older_data_keeps_its_data_and_its_rules() {
    let mut archive = mixed_project();
    archive.version = 1;
    let project = &mut archive.project;
    project.others.clear();
    project.revisions.truncate(1);
    project.active.clone_from(&project.revisions[0].id);
    let source = project.snapshot.source.clone();
    let text = sealed(archive);
    assert!(!text.contains("otherSnapshots"));

    let db = library();
    let copy = db.import_project(&text).unwrap();
    assert_eq!(copy.draft.exceptions, ["oldchu"]);
    assert_ne!(copy.data_sha256, data().sha256);
    assert_eq!(db.export_project(&copy.id).unwrap(), text);
    assert_eq!(db.snapshot(&copy.data_sha256).unwrap().source, source);
    // The next revision uses the data in use, which does not have the old form.
    assert!(db.save(&copy.draft, Some(&copy.id)).is_err());
    let child = db.save(&Draft::default(), Some(&copy.id)).unwrap();
    assert_eq!(db.history().unwrap()[0].data_sha256, data().sha256);
    assert!(
        db.export_project(&child)
            .unwrap()
            .starts_with(r#"{"version":2,"#)
    );
}

#[test]
fn a_project_on_two_versions_of_the_data_can_travel() {
    let text = sealed(mixed_project());
    let db = library();
    let copy = db.import_project(&text).unwrap();
    assert_eq!(copy.data_sha256, data().sha256);
    assert_eq!(db.export_project(&copy.id).unwrap(), text);
    assert_eq!(count(&db, "snapshot"), 2);
}

#[test]
fn a_deleted_project_takes_only_the_game_data_that_no_other_project_uses() {
    let db = library();
    let mixed = db.import_project(&sealed(mixed_project())).unwrap();
    let kept = db.save(&Draft::default(), None).unwrap();
    db.delete_project(&mixed.id).unwrap();
    assert_eq!(count(&db, "snapshot"), 1);
    db.export_project(&kept).unwrap();
}

#[test]
fn a_project_with_many_versions_of_the_data_has_a_clear_limit() {
    let mut archive = mixed_project();
    for day in 1..=8 {
        let kept = other_data(&format!("2021-01-0{day} 03:04:05"));
        let last = archive.project.revisions.last().unwrap();
        let next = Revision {
            id: (day + 2).to_string(),
            parent: Some(last.id.clone()),
            data_sha256: kept.data_sha256.clone(),
            ..last.clone()
        };
        archive.project.others.push(kept);
        archive.project.revisions.push(next);
    }
    let text = sealed(archive);
    assert!(text.len() > 8 * 1024 * 1024, "{}", text.len());
    assert!(library().import_project(&text).is_ok());

    let mut archive = mixed_project();
    for _ in 0..MAX_SNAPSHOTS {
        archive.project.others.push(Snapshot {
            source: String::new(),
            license: String::new(),
            data_sha256: String::new(),
            game_master: String::new(),
        });
    }
    let error = library().import_project(&sealed(archive)).unwrap_err();
    assert!(error.contains("48 versions"), "{error}");
    let error = library()
        .import_project(&" ".repeat(MAX_PROJECT_BYTES + 1))
        .unwrap_err();
    assert!(error.contains("64 MiB"), "{error}");
}

#[test]
fn a_checksum_cannot_authorize_bad_game_data_and_nothing_is_written() {
    let mutations: &[fn(&mut Archive)] = &[
        |a| a.version = 1,
        |a| a.version = 3,
        |a| a.project.others.clear(),
        // No revision uses this data.
        |a| a.project.others.push(other_data("2022-01-02 03:04:05")),
        // The same data two times.
        |a| a.project.others.push(other_data("2020-01-02 03:04:05")),
        |a| a.project.others[0].game_master.push(' '),
        |a| a.project.others[0].license.push(' '),
        |a| {
            let source = &mut a.project.others[0].source;
            *source = source.replace("pvpoke/pvpoke", "other/pvpoke");
        },
        |a| {
            let source = &mut a.project.snapshot.source;
            *source = source.replace(&"a".repeat(40), "main");
        },
        |a| {
            let kept = &mut a.project.snapshot;
            kept.game_master = "{}".into();
            kept.data_sha256 = sha256(b"{}");
            a.project.revisions[0].data_sha256 = sha256(b"{}");
        },
        // The rules must agree with the data of their own revision.
        |a| a.project.revisions[0].draft.exceptions = vec!["pikachu".into()],
        |a| a.project.revisions[1].draft.exceptions = vec!["oldchu".into()],
    ];
    let db = library();
    let before = count(&db, "snapshot");
    for (i, mutate) in mutations.iter().enumerate() {
        let mut archive = mixed_project();
        mutate(&mut archive);
        assert!(db.import_project(&sealed(archive)).is_err(), "{i}");
    }
    db.0.execute_batch(
        "CREATE TRIGGER fail_child BEFORE INSERT ON revision
         WHEN NEW.parent IS NOT NULL BEGIN SELECT RAISE(ABORT, 'Interrupted'); END;",
    )
    .unwrap();
    assert!(db.import_project(&sealed(mixed_project())).is_err());
    assert_eq!(count(&db, "revision"), 0);
    assert_eq!(count(&db, "snapshot"), before);
}

#[test]
fn a_hostile_game_master_cannot_stop_studio() {
    let stats = r#""baseStats":{"atk":"#;
    for (from, to, refusal) in [
        (stats, r#""baseStats":{"atk":-1,"x":"#, None),
        (stats, r#""baseStats":{"atk":0,"x":"#, None),
        (stats, r#""baseStats":{"atk":2147483647,"x":"#, None),
        (r#""fastMoves":["#, r#""fastMoves":[],"x":["#, None),
        (r#""chargedMoves":["#, r#""chargedMoves":[],"x":["#, None),
        (r#""energyGain":"#, r#""energyGain":-2147483648,"x":"#, None),
        (
            r#""cooldown":"#,
            r#""cooldown":0,"x":"#,
            Some("a fast move needs a positive cooldown"),
        ),
    ] {
        let mut archive = mixed_project();
        let project = &mut archive.project;
        let changed = project.snapshot.game_master.replace(from, to);
        assert_ne!(changed, project.snapshot.game_master, "{from}");
        project.snapshot.data_sha256 = sha256(changed.as_bytes());
        project.snapshot.game_master = changed;
        project.revisions[0].data_sha256 = project.snapshot.data_sha256.clone();
        project.revisions[0].draft.advanced =
            serde_json::from_str(r#"{"eligibility":{"or":[{"xl":true},{"type":"ice"}]}}"#).unwrap();
        let error = library().import_project(&sealed(archive)).err();
        assert_eq!(error.is_some(), refusal.is_some(), "{to}: {error:?}");
        assert!(
            error
                .unwrap_or_default()
                .contains(refusal.unwrap_or_default()),
            "{to}"
        );
    }
}
