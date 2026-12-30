//! The last game data that Studio downloaded, for a start without a connection.

use super::{folder, replace_file};
use std::{env, fs, path::Path};
use studio_formats::{Bundle, Data, built_in_timestamp, install};

const FILE: &str = "game-data.json";
/// When it is set and not empty, Studio uses only the built-in game data.
const OFFLINE: &str = "PVPRANK_STUDIO_OFFLINE";

/// Uses the kept game data, unless the built-in copy is newer. Studio ignores a file that it
/// cannot use, because the next download replaces it. Call this before the first analysis.
pub fn use_kept_data() -> Result<(), String> {
    if env::var_os(OFFLINE).is_some_and(|value| !value.is_empty()) {
        return Ok(());
    }
    if let Some(data) = kept(&folder()?) {
        install(data);
    }
    Ok(())
}

/// Keeps `data` for the next start.
pub fn keep_data(data: &Data) -> Result<(), String> {
    keep(&folder()?, &data.bundle())
}

fn keep(folder: &Path, bundle: &Bundle) -> Result<(), String> {
    serde_json::to_vec(bundle)
        .map_err(Into::into)
        .and_then(|bytes| replace_file(folder, FILE, &bytes))
        .map_err(|e| format!("Cannot keep the game data on this device. {e}"))
}

/// The valid data in the folder that is not older than the built-in copy.
fn kept(folder: &Path) -> Option<Data> {
    let bytes = fs::read(folder.join(FILE)).ok()?;
    let data = Data::new(serde_json::from_slice(&bytes).ok()?).ok()?;
    (data.timestamp.as_str() >= built_in_timestamp()).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_formats::built_in;

    fn made(timestamp: &str) -> Bundle {
        let mut bundle = built_in().bundle();
        bundle.game_master = bundle
            .game_master
            .replacen(&built_in().timestamp, timestamp, 1);
        bundle
    }

    #[test]
    fn only_valid_data_that_is_not_older_than_the_built_in_copy_comes_back() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let timestamp = || kept(folder).map(|data| data.timestamp);
        assert_eq!(timestamp(), None);
        for (time, used) in [
            ("2999-01-02 03:04:05", true),
            (built_in().timestamp.as_str(), true),
            ("2001-01-02 03:04:05", false),
        ] {
            keep(folder, &made(time)).unwrap();
            assert_eq!(timestamp(), used.then(|| time.to_owned()));
        }
        assert_eq!(fs::read_dir(folder).unwrap().count(), 1);

        let newer = made("2999-01-02 03:04:05");
        let text = serde_json::to_string(&newer).unwrap();
        let mut incomplete = newer.clone();
        incomplete.leagues.clear();
        for damaged in [
            String::new(),
            text[..text.len() / 2].to_owned(),
            serde_json::to_string(&incomplete).unwrap(),
        ] {
            fs::write(folder.join(FILE), damaged).unwrap();
            assert_eq!(timestamp(), None);
        }
        keep(folder, &newer).unwrap();
        assert_eq!(timestamp().as_deref(), Some("2999-01-02 03:04:05"));
    }
}
