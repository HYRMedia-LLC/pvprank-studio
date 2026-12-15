use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use studio_analysis::{DATA_SHA256, ENGINE, METHOD, Report, analyze};
use studio_formats::{Draft, export_pvpoke, import_pvpoke};
use studio_library::Library;

#[derive(Parser)]
#[command(
    name = "pvprank-studio",
    version,
    about = "Test custom Pokémon GO PvP formats locally. Use - to read JSON from stdin."
)]
struct Cli {
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Rank a draft. Include the raw, rank-ordered matrix with --matrix.
    Analyze {
        file: PathBuf,
        #[arg(long)]
        matrix: bool,
    },
    /// Compare the same diagnostics across two drafts.
    Compare { original: PathBuf, revised: PathBuf },
    /// Rerank candidate edits in a uniform field.
    Optimize { file: PathBuf },
    /// Convert supported PvPoke Custom Rankings settings into a Studio draft.
    ImportPvpoke {
        file: PathBuf,
        #[arg(long)]
        save: bool,
    },
    /// Write PvPoke settings for a compatible Studio draft.
    ExportPvpoke { file: PathBuf },
    /// Add a draft to desktop history, optionally as a branch.
    Save {
        file: PathBuf,
        #[arg(long)]
        parent: Option<String>,
    },
    /// List revisions, or write one draft by ID.
    History { id: Option<String> },
}

fn read(path: &Path) -> Result<String, String> {
    if path == Path::new("-") {
        let mut value = String::new();
        io::stdin()
            .read_to_string(&mut value)
            .map_err(|e| e.to_string())?;
        Ok(value)
    } else {
        fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
    }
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
    json!({"draft":draft,"forms":r.rows.len(),"hardPairFraction":r.hard_pairs as f64/r.pairs as f64,
        "cycleExposure":r.cycle_exposure,"cycleCount":r.cycle_count,"highestPressure":r.threats[0]})
}

fn run(command: Operation) -> Result<(), String> {
    let source = json!({"engine":ENGINE,"dataSha256":DATA_SHA256,"method":METHOD});
    match command {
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
            write(
                &json!({"source":source,"original":summary(&a,&left),"revised":summary(&b,&right),"changes":changes}),
            )
        }
        Operation::Optimize { file } => {
            let draft = draft(&file)?;
            let trials = studio_optimizer::optimize(&draft)?;
            write(&json!({"source":source,"draft":draft,"trials":trials}))
        }
        Operation::ImportPvpoke { file, save } => {
            let d = import_pvpoke(&read(&file)?)?;
            if save {
                let id = Library::open()?.save(&d, None)?;
                eprintln!("Saved local revision {id}.");
            }
            write(&d)
        }
        Operation::ExportPvpoke { file } => {
            let json = export_pvpoke(&draft(&file)?)?;
            writeln!(io::stdout().lock(), "{json}").map_err(|e| e.to_string())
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
