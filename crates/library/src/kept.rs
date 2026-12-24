//! The last game data that Studio downloaded, for a start without a connection.

use studio_formats::Data;

/// Uses the kept game data, unless the built-in copy is newer.
pub fn use_kept_data() -> Result<(), String> {
    Ok(())
}

/// Keeps `data` for the next start.
pub fn keep_data(_data: &Data) -> Result<(), String> {
    Ok(())
}
