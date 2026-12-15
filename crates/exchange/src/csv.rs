use std::fmt::Write;
use studio_analysis::{DATA_SHA256, ENGINE, METHOD, Report};
use studio_formats::Draft;

pub(super) enum Kind {
    Rankings,
    Matrix,
}

pub(super) fn render(
    draft: &Draft,
    revision: &str,
    report: &Report,
    kind: Kind,
) -> Result<String, String> {
    let mut output = String::from(
        "source,category,scenario,revision,snapshot_sha256,engine,cp_limit,level_cap,shields_per_side,starting_energy_per_side,rank,pokedex_number,",
    );
    match kind {
        Kind::Rankings => {
            output.push_str("form_id,moveset,rating_points,wins,hard_wins,hard_losses")
        }
        Kind::Matrix => {
            output.push_str("attacker_form_id,attacker_moveset");
            for row in &report.rows {
                write!(output, ",opponent_{}_rating_points", row.id).unwrap();
            }
        }
    }
    output.push_str("\r\n");
    let level = draft.level_cap;
    let scenario = format!(
        "Studio,lead,{METHOD},{revision},{DATA_SHA256},{ENGINE},{},{level},{},0",
        draft.cp, draft.shields
    );
    let gm = studio_formats::snapshot()?;
    for (i, row) in report.rows.iter().enumerate() {
        let dex = gm
            .pokemon_by_id(&row.id)
            .ok_or_else(|| format!("Unknown ranked form {}.", row.id))?
            .dex;
        write!(
            output,
            "{scenario},{},{dex},{},{}",
            i + 1,
            row.id,
            row.moves.join(" ")
        )
        .unwrap();
        match kind {
            Kind::Rankings => write!(
                output,
                ",{},{},{},{}",
                row.rating, row.wins, row.hard_wins, row.hard_losses
            )
            .unwrap(),
            Kind::Matrix => {
                for rating in &report.matrix[i] {
                    write!(output, ",{rating}").unwrap();
                }
            }
        }
        output.push_str("\r\n");
    }
    Ok(output)
}
