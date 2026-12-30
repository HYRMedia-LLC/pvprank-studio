pub mod publication;
mod published;
pub use published::{Published, import_published, published};
mod community;
mod csv;
mod import;
mod live;

#[cfg(test)]
#[path = "../../formats/tests/support/mod.rs"]
mod support;
pub use live::{built_in_files, refresh};

pub use community::{Community, community};
pub use import::{Import, read_import};
use std::{collections::BTreeSet, fmt::Write};
use studio_analysis::{ENGINE, METHOD, Report, Role, analyze};
use studio_formats::{
    Draft, PVPOKE_LICENSE, TeamRules, data, eligible, form_name, snapshot, thousands,
};

pub fn export(draft: &Draft, kind: &str, revision: Option<&str>) -> Result<String, String> {
    export_with_run(draft, kind, revision, None)
}

/// The caller must keep the game data of the completed run in use until the export ends.
pub fn export_with_run(
    draft: &Draft,
    kind: &str,
    revision: Option<&str>,
    run: Option<(&Draft, &Report)>,
) -> Result<String, String> {
    let revision = revision.unwrap_or("unsaved");
    if !revision.starts_with(|c: char| c.is_ascii_alphanumeric())
        || revision.len() > 128
        || !revision
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err("Invalid revision ID.".into());
    }
    let csv = match kind {
        "rankings" => Some(csv::Kind::Rankings),
        "matrix" => Some(csv::Kind::Matrix),
        "report" => None,
        "search" => return search(draft).map(|s| format!("{}\n\n{}", s.query, s.warning)),
        "licenses" => {
            return Ok(format!(
                "PvPRank Studio\n\n{}\nPvPoke game data\n\n{PVPOKE_LICENSE}\nSource\n{}",
                include_str!("../../../LICENSE"),
                data().source
            ));
        }
        "rulesheet" => {
            return rulesheet(
                draft,
                revision,
                "Tournament rules",
                eligible(draft)?.len(),
                "",
            );
        }
        _ => return Err("Choose rankings, matrix, rulesheet, report, search or licenses.".into()),
    };
    let fresh;
    let report = match run {
        Some((rules, report)) if rules == draft => {
            // The designer can edit the name or team rules while the analysis runs.
            draft.validate(snapshot()?)?;
            report
        }
        _ => {
            fresh = analyze(draft)?;
            &fresh
        }
    };
    match csv {
        Some(kind) => csv::render(draft, revision, report, kind),
        None => rulesheet(
            draft,
            revision,
            "Balance report",
            report.rows.len(),
            &summary(draft, report),
        ),
    }
}

/// One Markdown list item for each line. The names in a line come from the designer, so they
/// cannot add Markdown.
fn bullets(lines: &[String]) -> String {
    lines.iter().map(|l| format!("- {}\n", plain(l))).collect()
}

/// `text` on one line, without a meaning in Markdown.
fn plain(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().fold(String::new(), |mut output, c| {
        if "\\`*_[]<>#|~&".contains(c) {
            output.push('\\');
        }
        output.push(c);
        output
    })
}

/// The rules in words for the players, then `details`, then the exact inputs.
fn rulesheet(
    draft: &Draft,
    revision: &str,
    title: &str,
    count: usize,
    details: &str,
) -> Result<String, String> {
    let json = serde_json::to_string_pretty(draft).map_err(|e| e.to_string())?;
    let cp = match draft.cp {
        10000 => "No CP limit".into(),
        cp => format!("CP limit {}", thousands(cp)),
    };
    let advanced = draft.advanced.clone().unwrap_or_default();
    let team = |heading: &str, rules: Option<TeamRules>| {
        let lines = rules.unwrap_or_default().describe();
        if lines.is_empty() {
            String::new()
        } else {
            format!("## {heading}\n\n{}\n", bullets(&lines))
        }
    };
    Ok(format!(
        "# {title} for {}\n\n{cp}. Level limit {}. {count} eligible forms.\n\n\
        ## Pokémon that can enter\n\n{}\n{}{}{details}\
        ## Studio data\n\n\
        Revision {revision}  \nSnapshot SHA-256 `{}`  \nEngine `{ENGINE}`\n\n\
        These are the exact rules. The shields change only the matchups. The move overrides change the local ranking, and PvPRank does not use them.\n\n\
        ```json\n{json}\n```\n",
        plain(&draft.name),
        draft.level_cap,
        bullets(&draft.describe()),
        team("Team of six", advanced.roster),
        team("Three Pokémon for a battle", advanced.selected),
        data().sha256,
    ))
}

fn move_name(id: &str) -> &str {
    let data = snapshot().ok().and_then(|gm| gm.move_data(id));
    data.map_or(id, |m| &m.name)
}

fn summary(draft: &Draft, report: &Report) -> String {
    let source = match report.rankings.cup {
        Some("little") => "the ranking of the official Little Cup rules with the current game data. The list on PvPRank uses older data".into(),
        Some(cup) => format!("the `{cup}` ranking of PvPRank at {} CP", draft.cp),
        None => "the ranking that PvPRank gives a custom format with these rules".into(),
    };
    let fixed = if draft.moves.is_empty() {
        ""
    } else {
        ", but with your fixed moves. PvPRank does not use them, so its ranks can differ"
    };
    let mut text = format!(
        "## Official ranking\n\n\
        This is {source}{fixed}. It combines leads, closers, switches, chargers, attackers and consistency. \
        It has {} of the {} eligible forms. The official method leaves the others out.\n\n",
        report.rankings.overall.len(),
        report.rows.len(),
    );
    match report.rankings.empty(Role::Overall) {
        Some(reason) => writeln!(text, "{reason}").unwrap(),
        None => text += "Rank | Pokémon | Moves | Overall score\n---: | --- | --- | ---:\n",
    }
    let ranked = report.rows.iter().zip(&report.rankings.overall);
    for (rank, (row, entry)) in (1..=10).zip(ranked) {
        let score = entry.score;
        writeln!(
            text,
            "{rank} | {} | {} | {score}",
            form_name(&row.id),
            row.moves
                .iter()
                .map(|id| move_name(id))
                .collect::<Vec<_>>()
                .join(", ")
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

/// A search for Pokémon GO, and what it cannot check.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    pub query: String,
    pub warning: String,
}

pub fn search(draft: &Draft) -> Result<Search, String> {
    let gm = snapshot()?;
    let mut dex = BTreeSet::new();
    let mut shadows = false;
    for id in eligible(draft)? {
        let form = gm
            .pokemon_by_id(&id)
            .ok_or_else(|| format!("Unknown eligible form {id}."))?;
        dex.insert(form.dex);
        shadows |= form.has_tag("shadow");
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
    let mut warning = format!(
        "This search checks CP and Pokédex numbers{}. It can show other forms of the same species that cannot enter.\n\n\
        Check the level limit of {} and these rules in Studio.\n{}",
        if shadows {
            ""
        } else {
            " and hides Shadow Pokémon"
        },
        draft.level_cap,
        draft
            .describe()
            .iter()
            .map(|l| format!("- {l}\n"))
            .collect::<String>()
    );
    let advanced = draft.advanced.clone().unwrap_or_default();
    let team = [advanced.roster, advanced.selected];
    if team
        .iter()
        .flatten()
        .any(|rules| !rules.describe().is_empty())
    {
        warning.push_str("\nThe search cannot check the team rules. Read them on the rulesheet.\n");
    }
    Ok(Search {
        query: format!(
            "cp-{}&{}{}",
            draft.cp,
            terms.join(","),
            if shadows { "" } else { "&!shadow" }
        ),
        warning,
    })
}
