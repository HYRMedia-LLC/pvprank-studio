#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod controls;

use effect_rune_runner::Runner;
use std::sync::Mutex;
use studio_analysis::Report;
use studio_formats::{Draft, export_pvpoke, import_pvpoke};
use studio_library::Library;

fn compute<T>(run: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    static JOB: Mutex<()> = Mutex::new(());
    let _guard = JOB
        .lock()
        .map_err(|_| "The analysis worker stopped. Restart Studio.")?;
    run()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopReport {
    #[serde(flatten)]
    report: Report,
    base36_rows: Vec<String>,
}

fn pack_row(row: Vec<i32>) -> Result<String, String> {
    let mut encoded = String::with_capacity(row.len() * 2);
    for rating in row {
        if !(0..=1000).contains(&rating) {
            return Err(format!("Unexpected battle rating {rating}."));
        }
        let value = rating as u32;
        encoded.push(char::from_digit(value / 36, 36).unwrap());
        encoded.push(char::from_digit(value % 36, 36).unwrap());
    }
    Ok(encoded)
}

fn analyze(draft: &Draft) -> Result<DesktopReport, String> {
    let mut report = studio_analysis::analyze(draft)?;
    let base36_rows = std::mem::take(&mut report.matrix)
        .into_iter()
        .map(pack_row)
        .collect::<Result<_, _>>()?;
    Ok(DesktopReport {
        report,
        base36_rows,
    })
}

#[derive(serde::Deserialize)]
struct Save {
    draft: Draft,
    parent: Option<String>,
}

#[derive(serde::Deserialize)]
struct Explain {
    draft: Draft,
    id: String,
}

#[derive(serde::Deserialize)]
struct Roster {
    draft: Draft,
    roster: Vec<String>,
    selected: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Export {
    draft: Draft,
    kind: String,
    revision: Option<String>,
}

fn export(request: Export) -> Result<String, String> {
    if let Some(id) = &request.revision
        && !Library::open()?
            .history()?
            .iter()
            .any(|r| &r.id == id && r.draft == request.draft)
    {
        return Err("Save the current rules before exporting this revision.".into());
    }
    studio_exchange::export(&request.draft, &request.kind, request.revision.as_deref())
}

fn main() {
    Runner::from_args()
        .registry(controls::registry)
        .host_functions(|h| {
            h.add_blocking("analyze", |d: Draft| compute(|| analyze(&d)))
                .add_blocking("optimize", |d: Draft| {
                    compute(|| studio_optimizer::optimize(&d))
                })
                .add_blocking("save", |s: Save| {
                    Library::open()?.save(&s.draft, s.parent.as_deref())
                })
                .add_blocking("history", |(): ()| Library::open()?.history())
                .add_blocking("explain", |s: Explain| {
                    studio_formats::explain(&s.draft, &s.id)
                })
                .add_blocking("checkRoster", |s: Roster| {
                    studio_formats::check_roster(&s.draft, &s.roster, &s.selected)
                })
                .add_blocking("validate", |d: Draft| {
                    studio_formats::eligible(&d).map(|ids| ids.len())
                })
                .add_blocking("exportProject", |id: String| {
                    Library::open()?.export_project(&id)
                })
                .add_blocking("importProject", |s: String| {
                    Library::open()?.import_project(&s)
                })
                .add_blocking("published", |(): ()| studio_exchange::published())
                .add_blocking("importPublished", |link: String| {
                    studio_exchange::import_published(&link)
                })
                .add_blocking("importPvprank", |json: String| {
                    studio_formats::import_pvprank(&json)
                })
                .add_blocking("community", |(): ()| studio_exchange::community())
                .add_blocking("exportDocument", |request: Export| {
                    compute(|| export(request))
                })
                .add_blocking("importPvpoke", |settings: String| import_pvpoke(&settings))
                .add_blocking("exportPvpoke", |d: Draft| export_pvpoke(&d))
        })
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_characters_preserve_every_battle_rating() {
        let row = pack_row((0..=1000).collect()).unwrap();
        assert_eq!(row.len(), 2002);
        for i in 0..=1000 {
            assert_eq!(
                usize::from_str_radix(&row[2 * i..2 * i + 2], 36).unwrap(),
                i
            );
        }
        assert!(pack_row(vec![1001]).is_err());
    }
}
