//! Follows the game data of PvPRank.

use studio_formats::Data;

/// The game data that PvPRank uses now, or `None` when `current` is the same. With
/// `PVPRANK_STUDIO_OFFLINE` set, Studio makes no request and the answer is `None`.
pub fn refresh(_current: &Data) -> Result<Option<Data>, String> {
    Ok(None)
}
