use std::collections::HashMap;
use std::fmt::Write;
use studio_analysis::{ENGINE, METHOD, Report, Role};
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
        "source,category,scenario,revision,snapshot_sha256,engine,cp_limit,level_cap,matchup_shields_per_side,matchup_starting_energy_per_side,overall_rank,pokedex_number,",
    );
    match kind {
        Kind::Rankings => {
            output.push_str("form_id,moveset");
            for role in Role::ALL {
                write!(output, ",{}_score", role.label().to_lowercase()).unwrap();
            }
            output.push_str(",wins,hard_wins,hard_losses,elite_moves,legacy_moves");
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
        "Studio,{},{METHOD},{revision},{},{ENGINE},{},{level},{},0",
        match kind {
            Kind::Rankings => "overall",
            Kind::Matrix => "matchups",
        },
        studio_formats::data().sha256,
        draft.cp,
        draft.shields
    );
    let gm = studio_formats::snapshot()?;
    let scores = Role::ALL.map(|role| {
        let list = report.rankings.list(role).iter();
        list.map(|entry| (entry.id.as_str(), entry.score))
            .collect::<HashMap<_, _>>()
    });
    for (i, row) in report.rows.iter().enumerate() {
        let dex = gm
            .pokemon_by_id(&row.id)
            .ok_or_else(|| format!("Unknown ranked form {}.", row.id))?
            .dex;
        write!(
            output,
            "{scenario},{},{dex},{},{}",
            report
                .rank(i)
                .map_or_else(String::new, |rank| rank.to_string()),
            row.id,
            row.moves.join(" ")
        )
        .unwrap();
        match kind {
            Kind::Rankings => {
                for list in &scores {
                    output.push(',');
                    if let Some(score) = list.get(row.id.as_str()) {
                        write!(output, "{score}").unwrap();
                    }
                }
                let used = |list: &[String]| {
                    let moves = row.moves.iter().filter(|id| list.contains(id));
                    moves.cloned().collect::<Vec<_>>().join(" ")
                };
                write!(
                    output,
                    ",{},{},{},{},{}",
                    row.wins,
                    row.hard_wins,
                    row.hard_losses,
                    used(&row.elite_moves),
                    used(&row.legacy_moves)
                )
                .unwrap();
            }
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
