#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
compile_error!("Studio supports macOS on Apple Silicon only.");

mod appearance;
mod controls;
mod publication;
mod updates;

use effect_rune_runner::Runner;
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
use studio_analysis::Report;
use studio_formats::{Draft, export_pvpoke, import_pvpoke};
use studio_library::Library;
use studio_optimizer::{Progress, Search};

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

fn pack(mut report: Report) -> Result<DesktopReport, String> {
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

#[derive(serde::Deserialize)]
struct Optimize {
    draft: Draft,
    version: u64,
}

#[derive(serde::Serialize)]
#[serde(untagged)]
enum Optimization {
    Progress(Progress),
    Done(Box<(DesktopReport, Search)>),
}

fn main() {
    #[cfg(target_os = "linux")]
    updates::remember_appimage();
    static STOP_SEARCH: AtomicU64 = AtomicU64::new(0);
    let runner = Runner::from_args()
        .registry(controls::registry)
        .host_functions(|h| {
            #[cfg(target_os = "macos")]
            let h = h.add_blocking("restartStudio", |(): ()| updates::restart());
            h.add_blocking("appearance", appearance::select)
            .add_blocking("pokemon", |(): ()| {
                let gm = studio_formats::snapshot()?;
                Ok::<_, String>(gm.pokemon.iter().map(|p| {
                    let types: Vec<_> = p.types.iter().map(|t| t.as_str()).filter(|t| *t != "none").collect();
                    serde_json::json!({"id": p.species_id, "name": p.species_name, "types": types})
                }).collect::<Vec<_>>())
            })
            .add_blocking("analyze", |d: Draft| {
                compute(|| pack(studio_analysis::analyze(&d)?))
            })
            .add_blocking("stopSearch", |version: u64| {
                STOP_SEARCH.store(version, Ordering::Relaxed);
                Ok::<_, String>(())
            })
            .add_stream_blocking("optimize", |request: Optimize, sink| {
                compute(|| {
                    if sink.is_closed() {
                        return Ok(());
                    }
                    let (report, search) =
                        studio_optimizer::optimize_until(&request.draft, |progress| {
                            STOP_SEARCH.load(Ordering::Relaxed) != request.version
                                && sink.send_blocking(Optimization::Progress(progress)).is_ok()
                        })?;
                    if !sink.is_closed() {
                        let result = Box::new((pack(report)?, search));
                        let _ = sink.send_blocking(Optimization::Done(result));
                    }
                    Ok(())
                })
            })
            .add_blocking("save", |s: Save| {
                Library::open()?.save(&s.draft, s.parent.as_deref())
            })
            .add_blocking("history", |(): ()| Library::open()?.history())
            .add_blocking("deleteProject", |id: String| {
                Library::open()?.delete_project(&id)
            })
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
            .add_blocking("checkUpdates", updates::check)
            .add_stream_blocking("installUpdate", |offer: updates::Offer, sink| {
                let result = updates::install(offer, |percent| {
                    sink.send_blocking(updates::Event::Progress(percent))
                        .is_ok()
                })?;
                let _ = sink.send_blocking(updates::Event::Finished(result));
                Ok::<_, String>(())
            })
            .add_blocking("connectPvprank", publication::connect)
            .add_blocking("publication", publication::request)
            .add_blocking(
                "preparePvprank",
                |(draft, revision): (Draft, Option<String>)| {
                    let proposal = studio_formats::prepare_pvprank(&draft)?;
                    Ok::<_, String>((
                        proposal.draft != draft,
                        proposal.draft,
                        revision
                            .map(|id| Library::open()?.last_publication(&id))
                            .transpose()?
                            .flatten()
                            .map(|link| link.slug),
                    ))
                },
            )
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
        });
    let theme = runner.config().theme;
    let app = runner.app();
    app.handle()
        .update(move |state, _| appearance::install(state, theme));
    app.run();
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
