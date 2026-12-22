//! The kind of rules in a file or in pasted text.

use serde_json::Value;
use studio_formats::{Converted, Draft, import_pvpoke, import_pvprank};

/// Rules that came from outside Studio.
pub enum Import {
    /// A Studio project. The library checks it and adds its revisions.
    Project,
    Pvpoke(Converted<Draft>),
    Pvprank(Draft),
}

pub fn read_import(text: &str) -> Result<Import, String> {
    let value: Value = serde_json::from_str(text).unwrap_or_default();
    let has = |key: &str| value.get(key).is_some();
    if has("project") && has("sha256") {
        Ok(Import::Project)
    } else if has("rules") || has("allowedTypes") {
        import_pvprank(text).map(Import::Pvprank)
    } else if has("include") || has("exclude") {
        import_pvpoke(text).map(Import::Pvpoke)
    } else {
        Err("Studio cannot read these rules. Use a Studio project, the settings of PvPoke Custom Rankings, or a PvPRank format.".into())
    }
}
