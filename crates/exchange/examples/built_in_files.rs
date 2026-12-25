//! Writes the files for the built-in copy of the game data to stdout, as the JSON of a `Bundle`.
//! `scripts/update-official.mjs` runs it. `--latest` uses the data commit that PvPRank has now.

fn main() -> Result<(), String> {
    let latest = std::env::args().any(|arg| arg == "--latest");
    let bundle = studio_exchange::built_in_files(studio_formats::built_in(), latest)?;
    serde_json::to_writer(std::io::stdout().lock(), &bundle).map_err(|e| e.to_string())
}
