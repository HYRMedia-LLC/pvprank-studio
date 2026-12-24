#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
compile_error!("Studio supports macOS on Apple Silicon only.");

use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use studio_analysis::{ENGINE, METHOD, Report, analyze, matchups};
use studio_formats::quick_add::{self, Group, NameResult, SpeciesList};
use studio_formats::{Data, Draft, Part, data, eligible, export_pvpoke, import_pvpoke, league};
use studio_library::{Library, MAX_PROJECT_BYTES};
use studio_optimizer::{MAX_EDITS, Options, forms_to_keep, optimize_with_report};

#[derive(Parser)]
#[command(
    name = "pvprank-studio",
    version,
    about = "Test custom Pokémon GO PvP formats locally. Use - to read JSON from stdin.",
    after_help = "Game data\n  A command that uses game data first asks pvprank.win for new data. If the check fails, the\n  command uses the last good data and tells you on stderr. Set PVPRANK_STUDIO_OFFLINE=1 to\n  prevent the check and use the built-in copy.\n\nExit codes\n  0  The command wrote its result. Read `legal` in the result of check-roster.\n  1  The command failed. The reason is on stderr.\n  2  The arguments are wrong."
)]
struct Cli {
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Give the commit, the date and the digest of the game data in use. `sameRanks` tells you
    /// if this version gives the ranks of PvPRank. It is null when Studio did not compare them.
    Data,
    /// Give the official rankings and the balance of a draft. Include the raw matrix with --matrix.
    Analyze {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
        /// Include the battle rating of each pair.
        #[arg(long)]
        matrix: bool,
    },
    /// Compare the same diagnostics across two drafts.
    Compare {
        /// The first Studio draft.
        original: PathBuf,
        /// The Studio draft to compare with it.
        revised: PathBuf,
    },
    /// Search for rule edits that meet all three experimental balance targets.
    Optimize {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
        /// The largest number of rule edits in a result.
        #[arg(long, default_value_t = MAX_EDITS as u8, value_parser = clap::value_parser!(u8).range(1..=MAX_EDITS as i64))]
        max_edits: u8,
        /// Names or form IDs that the search must not ban, separated by commas. A name also
        /// protects its Shadow form, but not from a ban on all Shadow forms.
        #[arg(long, value_name = "NAMES")]
        never_ban: Option<String>,
        /// Do not test a ban on all Shadow forms.
        #[arg(long)]
        keep_shadows: bool,
    },
    /// Give the balance measures at 0, 1 and 2 shields per side.
    Shields {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
    },
    /// Find the opponents that a core of one to three Pokémon does not beat. The output names a
    /// team rule that the core breaks, and offers only partners that the team rules permit.
    Core {
        /// The Studio draft, or - for stdin. Its shield count applies.
        file: PathBuf,
        /// Names or form IDs of the core, separated by commas.
        #[arg(long)]
        names: String,
        /// Test the first forms of the Overall ranking as opponents.
        #[arg(long, default_value_t = 24, value_parser = clap::value_parser!(u16).range(1..))]
        top: u16,
    },
    /// Convert supported PvPoke Custom Rankings settings into a Studio draft. The low performer
    /// filter of the settings is always on in Studio, as on PvPRank.
    ImportPvpoke {
        /// The PvPoke settings, or - for stdin.
        file: PathBuf,
        /// Also save the draft in the desktop history.
        #[arg(long)]
        save: bool,
    },
    /// List the public PvPRank format catalog.
    Published,
    /// Check the rules and preview a PvPRank draft offline.
    PreparePvprank {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
    },
    /// Read a PvPRank JSON file or a public link or slug.
    ImportPvprank {
        /// The PvPRank format or its rules, or - for stdin.
        #[arg(required_unless_present = "published", conflicts_with = "published")]
        file: Option<PathBuf>,
        /// The link or the slug of a public format.
        #[arg(long)]
        published: Option<String>,
        /// Also save the draft in the desktop history.
        #[arg(long)]
        save: bool,
    },
    /// Write PvPoke settings for a compatible Studio draft. The low performer filter is always on.
    ExportPvpoke {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
    },
    /// Write a draft with more bans, or more exceptions, from names, groups or a league ranking.
    #[command(group = clap::ArgGroup::new("pick").required(true).multiple(true))]
    QuickAdd {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
        /// Names or form IDs, separated by commas, semicolons or line breaks. A plain name
        /// means the regular form.
        #[arg(long, group = "pick")]
        names: Option<String>,
        /// Groups such as legendary, legendary-mega, mythical, ultra-beast or gen1.
        #[arg(long, value_delimiter = ',', group = "pick")]
        group: Vec<Group>,
        /// Every form of the species of this name or form ID.
        #[arg(long, group = "pick")]
        species: Option<String>,
        /// Every form of the species and its evolutions.
        #[arg(long, group = "pick")]
        family: Option<String>,
        /// The first ranks of the official Overall list of the league, up to 100.
        #[arg(long, group = "pick", value_parser = clap::value_parser!(u8).range(1..=100))]
        top: Option<u8>,
        /// Add exceptions in place of bans.
        #[arg(long)]
        exceptions: bool,
    },
    /// Explain whether a form can enter the cup.
    Explain {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
        /// The name or form ID, such as gardevoir_shadow.
        id: String,
    },
    /// Check a team against the cup and its team rules. The exit code is 0 for a legal and for an
    /// illegal team. Read `legal` and `violations` in the result.
    CheckRoster {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
        /// Six names or form IDs, separated by commas.
        #[arg(long, value_delimiter = ',', required = true)]
        roster: Vec<String>,
        /// The three names or form IDs of the roster for one battle.
        #[arg(long, value_delimiter = ',')]
        selected: Vec<String>,
    },
    /// List the official cups of the game data, or write the draft for one cup ID.
    Community {
        /// A cup ID, such as mountain.
        id: Option<String>,
    },
    /// Write CSV, Markdown, a search preview or license notices.
    Export {
        /// The kind of file.
        #[arg(value_parser = ["rankings", "matrix", "rulesheet", "report", "search", "licenses"])]
        kind: String,
        /// The Studio draft, or - for stdin.
        file: PathBuf,
    },
    /// Write the project with this revision selected, including all branches.
    ExportProject {
        /// The revision ID.
        id: String,
    },
    /// Verify and copy a portable project into the library.
    ImportProject {
        /// The Studio project, or - for stdin.
        file: PathBuf,
    },
    /// Add a draft to desktop history, optionally as a branch.
    Save {
        /// The Studio draft, or - for stdin.
        file: PathBuf,
        /// The revision ID that the branch starts from.
        #[arg(long)]
        parent: Option<String>,
    },
    /// List revisions, or write one draft by ID.
    History {
        /// The revision ID.
        id: Option<String>,
    },
    /// Delete the format that contains this revision, including all branches.
    Delete {
        /// The revision ID.
        id: String,
    },
}

impl Operation {
    fn uses_game_data(&self) -> bool {
        match self {
            Self::Published | Self::History { .. } | Self::Delete { .. } => false,
            Self::Data
            | Self::Analyze { .. }
            | Self::Compare { .. }
            | Self::Optimize { .. }
            | Self::Shields { .. }
            | Self::Core { .. }
            | Self::ImportPvpoke { .. }
            | Self::PreparePvprank { .. }
            | Self::ImportPvprank { .. }
            | Self::ExportPvpoke { .. }
            | Self::QuickAdd { .. }
            | Self::Explain { .. }
            | Self::CheckRoster { .. }
            | Self::Community { .. }
            | Self::Export { .. }
            | Self::ExportProject { .. }
            | Self::ImportProject { .. }
            | Self::Save { .. } => true,
        }
    }
}

/// Uses the game data of PvPRank. A failure is only a message, because older data is still valid.
fn update_data() {
    if let Err(e) = studio_library::use_kept_data() {
        eprintln!("Studio cannot use the last download of the game data. {e}");
    }
    match studio_exchange::refresh(data()) {
        Ok(None) => (),
        Ok(Some(new)) => {
            if let Err(e) = studio_library::keep_data(studio_formats::install(new)) {
                eprintln!("Studio cannot keep the new game data for offline use. {e}");
            }
        }
        Err(e) => eprintln!("{}", not_checked(data(), &e)),
    }
    if same_ranks(data()) == Some(false) {
        eprintln!(
            "Warning. PvPoke changed the battle rules. The ranks can be different from PvPRank. Install the newest Studio version."
        );
    }
}

fn not_checked(data: &Data, reason: &str) -> String {
    format!(
        "Studio cannot check PvPRank for new game data. It uses the data of {} UTC, commit {}. {reason}",
        data.timestamp, data.commit
    )
}

/// Whether this engine gives the ranks of PvPRank, if Studio compared them.
fn same_ranks(data: &Data) -> Option<bool> {
    let check = data.ranks.as_ref().filter(|r| r.engine == ENGINE)?;
    Some(check.same)
}

fn read(path: &Path) -> Result<String, String> {
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin())
    } else {
        Box::new(fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?)
    };
    let mut text = String::new();
    input
        .take(MAX_PROJECT_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if text.len() > MAX_PROJECT_BYTES {
        return Err(format!("Input exceeds {MAX_PROJECT_BYTES} bytes."));
    }
    Ok(text)
}

fn write_text(text: &str) -> Result<(), String> {
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())
}

fn draft(path: &Path) -> Result<Draft, String> {
    serde_json::from_str(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(data: &impl Serialize) -> Result<(), String> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut stdout, data).map_err(|e| e.to_string())?;
    writeln!(stdout)
        .and_then(|_| stdout.flush())
        .map_err(|e| e.to_string())
}

fn summary(draft: &Draft, r: &Report) -> serde_json::Value {
    json!({"draft":draft,"forms":r.rows.len(),"ranked":r.rankings.overall.len(),"measured":r.measured,"hardPairFraction":r.hard_pairs as f64/r.pairs as f64,
        "cycleExposure":r.cycle_exposure,"cycleCount":r.cycle_count,"highestPressure":r.threats[0]})
}

fn run(command: Operation) -> Result<(), String> {
    if command.uses_game_data() {
        update_data();
    }
    let source = json!({"engine":ENGINE,"dataSha256":data().sha256,"method":METHOD});
    match command {
        Operation::Data => {
            let data = data();
            write(
                &json!({"commit":data.commit,"timestamp":data.timestamp,"sha256":data.sha256,
                "engine":ENGINE,"sameRanks":same_ranks(data)}),
            )
        }
        Operation::Analyze { file, matrix } => {
            let draft = draft(&file)?;
            let mut report = analyze(&draft)?;
            if !matrix {
                report.matrix.clear();
            }
            #[derive(Serialize)]
            struct Output {
                source: serde_json::Value,
                draft: Draft,
                report: Report,
            }
            write(&Output {
                source,
                draft,
                report,
            })
        }
        Operation::Compare { original, revised } => {
            let a = draft(&original)?;
            let b = draft(&revised)?;
            let left = analyze(&a)?;
            let right = analyze(&b)?;
            let changes = studio_analysis::compare(&left, &right);
            let rules = studio_formats::changes(&a, &b);
            write(
                &json!({"source":source,"original":summary(&a,&left),"revised":summary(&b,&right),"rules":rules,"changes":changes}),
            )
        }
        Operation::Optimize {
            file,
            max_edits,
            never_ban,
            keep_shadows,
        } => {
            let draft = draft(&file)?;
            let options = Options {
                max_edits: max_edits.into(),
                never_ban: forms_to_keep(&never_ban.unwrap_or_default())?,
                keep_shadows,
            };
            let (report, search) = optimize_with_report(&draft, &options)?;
            write(
                &json!({"source":source,"draft":draft,"balance":report.balance,
                "trials":search.trials,"stop":search.stop,"problem":search.problem,"improved":search.improved,
                "tested":search.tested,"editLimit":search.edit_limit,
                "originalSpecies":search.original_species,
                "originalForms":search.original_forms}),
            )
        }
        Operation::Shields { file } => {
            let draft = draft(&file)?;
            let balances = studio_analysis::shield_balances(&draft)?;
            write(&json!({"source":source,"draft":draft,"balances":balances}))
        }
        Operation::Core { file, names, top } => {
            let draft = draft(&file)?;
            let names = named_forms(&names)?;
            if names.len() > 3 {
                return Err("A core has one to three Pokémon.".into());
            }
            let Report { rows, matrix, .. } = analyze(&draft)?;
            let row = |id: &String| {
                let form = rows.iter().position(|row| row.id == *id);
                form.ok_or_else(|| format!("{id} cannot enter this cup."))
            };
            let core = names.iter().map(row).collect::<Result<Vec<_>, _>>()?;
            let opponents: Vec<_> = (0..rows.len().min(top.into())).collect();
            let all: Vec<_> = (0..rows.len()).collect();
            let field: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
            let rules = Part::new(&draft, &field)?;
            let open = matchups::open(&matrix, &core, &opponents);
            let ids = |forms: &[usize]| -> Vec<_> { forms.iter().map(|&i| &rows[i].id).collect() };
            let results: Vec<_> = opponents
                .iter()
                .filter_map(|&o| {
                    let form = matchups::best(&matrix, &core, o)?;
                    Some(
                        json!({"id":rows[o].id,"best":rows[form].id,"rating":matrix[form][o],
                        "opponentRating":matrix[o][form]}),
                    )
                })
                .collect();
            let partners: Vec<_> = matchups::partners(&matrix, &core, &opponents, &all, &rules)
                .into_iter()
                .take(5)
                .map(|p| json!({"id":rows[p.form].id,"open":ids(&p.open)}))
                .collect();
            write(
                &json!({"source":source,"draft":draft,"core":ids(&core),"opponents":results,
                "open":ids(&open),"brokenRule":rules.broken(&core),"partners":partners}),
            )
        }
        Operation::PreparePvprank { file } => {
            write(&studio_formats::prepare_pvprank(&draft(&file)?)?)
        }
        Operation::Published => write(&studio_exchange::published()?),
        Operation::ImportPvprank {
            file,
            published,
            save,
        } => {
            let d = match (file, published) {
                (Some(file), None) => studio_formats::import_pvprank(&read(&file)?)?,
                (None, Some(link)) => studio_exchange::import_published(&link)?,
                _ => return Err("Provide a file or --published LINK.".into()),
            };
            imported(&d, save)
        }
        Operation::ImportPvpoke { file, save } => {
            let settings = import_pvpoke(&read(&file)?)?;
            notes(&settings.notes);
            imported(&settings.value, save)
        }
        Operation::ExportPvpoke { file } => {
            let settings = export_pvpoke(&draft(&file)?)?;
            notes(&settings.notes);
            writeln!(io::stdout().lock(), "{}", settings.value).map_err(|e| e.to_string())
        }
        Operation::QuickAdd {
            file,
            names,
            group,
            species,
            family,
            top,
            exceptions,
        } => {
            let original = draft(&file)?;
            eligible(&original)?;
            let list = if exceptions {
                SpeciesList::Exceptions
            } else {
                SpeciesList::Bans
            };
            let mut next = original.clone();
            if let Some(count) = top {
                next = list.add(&next, league(&original)?.first(count.into()));
            }
            for group in group {
                next = quick_add::add_group(&next, list, group)?;
            }
            if let Some(name) = species {
                let ids = quick_add::species_forms(&next, list, &one_species(&name)?)?;
                next = list.add(&next, &ids);
            }
            if let Some(name) = family {
                let ids = quick_add::family_forms(&next, list, &one_species(&name)?)?;
                next = list.add(&next, &ids);
            }
            if let Some(names) = names {
                next = list.add(&next, &named_forms(&names)?);
            }
            if next == original {
                eprintln!(
                    "No change. The draft already covers these forms, or its Shadow and Mega switches exclude them."
                );
            }
            write(&next)
        }
        Operation::Explain { file, id } => write(&studio_formats::explain(&draft(&file)?, &id)?),
        Operation::CheckRoster {
            file,
            roster,
            selected,
        } => write(&studio_formats::check_roster(
            &draft(&file)?,
            &roster,
            &selected,
        )?),
        Operation::Community { id } => {
            let cups = studio_exchange::community()?;
            if let Some(id) = id {
                let cup = cups
                    .iter()
                    .find(|c| c.id == id)
                    .ok_or_else(|| format!("Unknown cup {id}."))?;
                write(&cup.draft)
            } else {
                write(&cups)
            }
        }
        Operation::Export { kind, file } => {
            write_text(&studio_exchange::export(&draft(&file)?, &kind, None)?)
        }
        Operation::ExportProject { id } => write_text(&Library::open()?.export_project(&id)?),
        Operation::ImportProject { file } => {
            let text = read(&file)?;
            write(&Library::open()?.import_project(&text)?)
        }
        Operation::Save { file, parent } => {
            write(&Library::open()?.save(&draft(&file)?, parent.as_deref())?)
        }
        Operation::History { id } => {
            let revisions = Library::open()?.history()?;
            if let Some(id) = id {
                let revision = revisions
                    .iter()
                    .find(|r| r.id == id)
                    .ok_or_else(|| format!("Unknown revision {id}."))?;
                write(&revision.draft)
            } else {
                write(&revisions)
            }
        }
        Operation::Delete { id } => {
            write(&json!({"deleted": Library::open()?.delete_project(&id)?}))
        }
    }
}

/// The form that each name means. An unclear name stops the command.
fn named_forms(names: &str) -> Result<Vec<String>, String> {
    let mut ids = vec![];
    let mut errors = vec![];
    for name in quick_add::match_names(names) {
        match name.form() {
            Ok(id) => ids.push(id),
            Err(e) => errors.push(e),
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    if ids.is_empty() {
        return Err("Enter at least one name.".into());
    }
    Ok(ids)
}

/// A form of the species that `name` means. Any of its forms identifies the species.
fn one_species(name: &str) -> Result<String, String> {
    match quick_add::match_names(name).as_slice() {
        [
            quick_add::NameMatch {
                result: NameResult::Forms(forms),
                ..
            },
        ] => Ok(forms[0].clone()),
        [_] => Ok(named_forms(name)?.remove(0)),
        _ => Err("Enter one species.".into()),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn notes(notes: &[String]) {
    for note in notes {
        eprintln!("Note. {note}");
    }
}

fn imported(draft: &Draft, save: bool) -> Result<(), String> {
    if save {
        let id = Library::open()?.save(draft, None)?;
        eprintln!("Saved local revision {id}.");
    }
    write(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_formats::{RankCheck, built_in};

    #[test]
    fn a_failed_check_names_the_data_in_use_and_the_reason() {
        let data = built_in();
        let line = not_checked(data, "No connection.");
        for part in [&data.timestamp, &data.commit, "No connection."] {
            assert!(line.contains(part), "{line}");
        }
        assert_eq!(line.lines().count(), 1);
    }

    #[test]
    fn a_rank_check_of_another_engine_does_not_apply() {
        let ranks = |engine: &str, same| {
            let mut bundle = built_in().bundle();
            bundle.ranks = Some(RankCheck {
                engine: engine.into(),
                same,
            });
            same_ranks(&Data::new(bundle).unwrap())
        };
        assert_eq!(ranks(ENGINE, false), Some(false));
        assert_eq!(ranks(ENGINE, true), Some(true));
        assert_eq!(ranks("another engine", false), None);
        assert_eq!(same_ranks(built_in()), None);
    }
}
