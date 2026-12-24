//! Studio changes to downloaded game data. `install` and the environment are global, so this file
//! has one test and a process of its own.

use std::env;
use studio_formats::{Data, Draft, built_in, data, install};
use studio_library::{Library, keep_data, use_kept_data};

fn data_from(timestamp: &str) -> Data {
    let mut bundle = built_in().bundle();
    bundle.game_master = bundle
        .game_master
        .replacen(&built_in().timestamp, timestamp, 1);
    bundle.source = bundle.source.replace(&built_in().commit, &"b".repeat(40));
    Data::new(bundle).unwrap()
}

/// Uses a new, empty profile.
fn profile() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    // SAFETY: this process has one test, and no other thread reads the environment.
    unsafe { env::set_var("PVPRANK_STUDIO_HOME", folder.path()) };
    folder
}

fn offline(value: &str) {
    // SAFETY: as in `profile`.
    unsafe { env::set_var("PVPRANK_STUDIO_OFFLINE", value) };
}

#[test]
fn a_project_continues_on_new_data_and_travels() {
    let first = profile();
    offline("");
    use_kept_data().unwrap();
    assert_eq!(data().sha256, built_in().sha256);

    let library = Library::open().unwrap();
    let root = library.save(&Draft::default(), None).unwrap();
    let old_project = library.export_project(&root).unwrap();

    keep_data(&data_from("2001-01-02 03:04:05")).unwrap();
    use_kept_data().unwrap();
    assert_eq!(data().sha256, built_in().sha256);
    keep_data(&data_from("2999-01-02 03:04:05")).unwrap();
    offline("1");
    use_kept_data().unwrap();
    assert_eq!(data().sha256, built_in().sha256);
    offline("");
    use_kept_data().unwrap();
    assert_eq!(data().timestamp, "2999-01-02 03:04:05");
    assert_eq!(data().commit, "b".repeat(40));

    let child = library.save(&Draft::default(), Some(&root)).unwrap();
    let error = library.save(&Draft::default(), Some("999")).unwrap_err();
    assert!(error.contains("existing parent revision"), "{error}");
    let rows = library.history().unwrap();
    assert_eq!(rows[0].parent.as_ref(), Some(&root));
    assert_eq!(rows[0].data_sha256, data().sha256);
    assert_eq!(rows[1].data_sha256, built_in().sha256);
    let mixed = library.export_project(&child).unwrap();
    assert!(mixed.starts_with(r#"{"version":2,"#));
    assert!(mixed.contains(&built_in().commit) && mixed.contains(&data().commit));

    // A project from before the new data opens in a new profile, and it stays the same.
    let second = profile();
    let other = Library::open().unwrap();
    let copy = other.import_project(&old_project).unwrap();
    assert_eq!(copy.data_sha256, built_in().sha256);
    assert_eq!(other.export_project(&copy.id).unwrap(), old_project);
    drop(other);
    std::fs::remove_file(second.path().join("studio.sqlite3")).unwrap();
    let other = Library::open().unwrap();
    let copy = other.import_project(&mixed).unwrap();
    assert_eq!(copy.data_sha256, data().sha256);
    assert_eq!(other.export_project(&copy.id).unwrap(), mixed);

    // A Studio that has only the built-in data also reads the project.
    install(Data::new(built_in().bundle()).unwrap());
    let third = profile();
    let copy = Library::open().unwrap().import_project(&mixed).unwrap();
    assert_ne!(copy.data_sha256, data().sha256);
    drop((first, third));
}
