pub mod publication;
mod published;
pub use published::{Published, import_published, published};
mod community;
mod csv;

pub use community::{Community, community};
use std::{collections::BTreeSet, fmt::Write};
use studio_analysis::{DATA_SHA256, ENGINE, METHOD, Report, analyze};
use studio_formats::{Draft, PVPOKE_LICENSE, PVPOKE_SOURCE, eligible, snapshot};

pub fn export(draft: &Draft, kind: &str, revision: Option<&str>) -> Result<String, String> {
    let revision = revision.unwrap_or("unsaved");
    if !revision.starts_with(|c: char| c.is_ascii_alphanumeric())
        || revision.len() > 128
        || !revision
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err("Invalid revision ID.".into());
    }
    let level = draft.level_cap;
    match kind {
        "rankings" => csv::render(draft, revision, &analyze(draft)?, csv::Kind::Rankings),
        "matrix" => csv::render(draft, revision, &analyze(draft)?, csv::Kind::Matrix),
        "search" => search(draft),
        "licenses" => Ok(format!(
            "PvPRank Studio\n\n{}\nPvPoke game data\n\n{PVPOKE_LICENSE}\nSource\n{PVPOKE_SOURCE}",
            include_str!("../../../LICENSE")
        )),
        "rulesheet" | "report" => {
            let (title, count, details) = if kind == "report" {
                let report = analyze(draft)?;
                ("Balance report", report.rows.len(), summary(draft, &report))
            } else {
                ("Tournament rules", eligible(draft)?.len(), String::new())
            };
            let name = draft.name.split_whitespace().collect::<Vec<_>>().join(" ");
            let name = name.chars().fold(String::new(), |mut output, c| {
                if c.is_ascii_punctuation() {
                    output.push('\\');
                }
                output.push(c);
                output
            });
            let json = serde_json::to_string_pretty(draft).map_err(|e| e.to_string())?;
            let restrictions = restrictions(draft);
            Ok(format!(
                "# {title} for {name}\n\nRevision {revision}  \nSnapshot SHA-256 `{DATA_SHA256}`  \nEngine `{ENGINE}`\n\n\
                ## Eligibility\n\nCP limit {}. Level limit {level}. {count} eligible forms.\n\n{restrictions}\n\n\
                {details}## Complete Studio rules and simulation settings\n\n\
                Apply the advanced eligibility and team rules below when present. Move overrides affect the simulation only.\n\n\
                ```json\n{json}\n```\n",
                draft.cp
            ))
        }
        _ => Err("Choose rankings, matrix, rulesheet, report, search or licenses.".into()),
    }
}

fn restrictions(draft: &Draft) -> String {
    let mut text = String::new();
    for (label, values) in [
        ("Allowed types", &draft.types),
        ("Excluded types", &draft.excluded_types),
        ("Bans", &draft.bans),
        ("Exceptions", &draft.exceptions),
    ] {
        if !values.is_empty() {
            writeln!(text, "- {label} include {}.", values.join(", ")).unwrap();
        }
    }
    let status = |enabled| if enabled { "on" } else { "off" };
    write!(
        text,
        "- Shadow forms are {}. Mega forms are {}.",
        status(draft.shadows),
        status(draft.megas)
    )
    .unwrap();
    text
}

fn summary(draft: &Draft, report: &Report) -> String {
    let source = match report.rankings.cup {
        Some("little") => "the ranking of the official Little Cup rules with the current game data. The list on PvPRank uses older data".into(),
        Some(cup) => format!("the `{cup}` ranking of PvPRank at {} CP", draft.cp),
        None => "the ranking that PvPRank gives a custom format with these rules".into(),
    };
    let mut text = format!(
        "## Official ranking\n\n\
        This is {source}. It combines leads, closers, switches, chargers, attackers and consistency. \
        It has {} of the {} eligible forms. The official method leaves the others out.\n\n\
        Rank | Form ID | Moves | Overall score\n---: | --- | --- | ---:\n",
        report.rankings.overall.len(),
        report.rows.len(),
    );
    let ranked = report.rows.iter().zip(&report.rankings.overall);
    for (rank, (row, entry)) in (1..=10).zip(ranked) {
        let score = entry.score.map_or("none".into(), |s| s.to_string());
        writeln!(
            text,
            "{rank} | `{}` | {} | {score}",
            row.id,
            row.moves.join(", ")
        )
        .unwrap();
    }
    write!(
        text,
        "\n## Quick analysis ({METHOD})\n\n\
        The matchups use default IVs, zero starting energy and the moves of the official ranking. Each side starts with {}. \
        A move override replaces the official moves.\n\n\
        The matchups contain all {} eligible forms. The balance measures describe the strongest {}. \
        Of their {} distinct pairs, {} have a winning battle rating of at least 700 points. \
        They have {} counter cycles. In {} cycles, each win reaches 700 points.\n\n\
        ## Limitations\n\nThe balance measures cover one scenario of individual battles. Pair counts exclude mirrors. They do not predict team performance or tournament use. A counter cycle alone does not establish a balance problem.\n\n",
        match draft.shields {
            0 => "no shields",
            1 => "one shield",
            _ => "two shields",
        },
        report.rows.len(),
        report.measured,
        report.pairs,
        report.hard_pairs,
        report.cycle_count,
        report.hard_cycles
    )
    .unwrap();
    text
}

fn search(draft: &Draft) -> Result<String, String> {
    let level = draft.level_cap;
    let gm = snapshot()?;
    let mut dex = BTreeSet::new();
    for id in eligible(draft)? {
        let form = gm
            .pokemon_by_id(&id)
            .ok_or_else(|| format!("Unknown eligible form {id}."))?;
        dex.insert(form.dex);
    }
    if dex.is_empty() {
        return Err("No eligible forms to search for.".into());
    }
    let mut numbers = dex.into_iter().peekable();
    let mut terms = Vec::new();
    while let Some(first) = numbers.next() {
        let mut last = first;
        while numbers.next_if_eq(&(last + 1)).is_some() {
            last += 1;
        }
        terms.push(if first == last {
            first.to_string()
        } else {
            format!("{first}-{last}")
        });
    }
    let mut text = format!(
        "cp-{}&{}\n\nWarning. Copy only the first line into Pokémon GO. This search checks CP and Pokédex numbers. It can include ineligible forms of the same species.\n\n\
        Check the level limit of {level} and these rules in Studio. Check roster restrictions on the rulesheet.\n{}\n",
        draft.cp,
        terms.join(","),
        restrictions(draft)
    );
    if let Some(rules) = &draft.advanced {
        let advanced = serde_json::to_string(rules).map_err(|e| e.to_string())?;
        writeln!(
            text,
            "The search cannot check these advanced rules.\n{advanced}"
        )
        .unwrap();
    }
    Ok(text)
}
