//! The official rankings of a cup: the lists that PvPRank publishes for the same rules.

use pvpoke_rust::{
    gamemaster::GameMaster,
    ranker::{self, RankEntry, RunOptions},
};
use serde::Serialize;
use studio_formats::{Draft, official_cup, ranking_setup};

/// A list of the official rankings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Overall,
    Leads,
    Closers,
    Switches,
    Chargers,
    Attackers,
    Consistency,
}

impl Role {
    pub const ALL: [Self; 7] = [
        Self::Overall,
        Self::Leads,
        Self::Closers,
        Self::Switches,
        Self::Chargers,
        Self::Attackers,
        Self::Consistency,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overall => "Overall",
            Self::Leads => "Leads",
            Self::Closers => "Closers",
            Self::Switches => "Switches",
            Self::Chargers => "Chargers",
            Self::Attackers => "Attackers",
            Self::Consistency => "Consistency",
        }
    }
}

/// A form and its score from 0 to 100 in one list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Scored {
    pub id: String,
    /// The method gives no score if no opponent counts, for example in a very small cup.
    pub score: Option<f64>,
}

/// The seven official lists. The order of a list gives the ranks.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rankings {
    /// The league or cup with these rules on PvPRank. A custom cup has none.
    pub cup: Option<&'static str>,
    pub overall: Vec<Scored>,
    pub leads: Vec<Scored>,
    pub closers: Vec<Scored>,
    pub switches: Vec<Scored>,
    pub chargers: Vec<Scored>,
    pub attackers: Vec<Scored>,
    pub consistency: Vec<Scored>,
}

impl Rankings {
    pub fn list(&self, role: Role) -> &[Scored] {
        match role {
            Role::Overall => &self.overall,
            Role::Leads => &self.leads,
            Role::Closers => &self.closers,
            Role::Switches => &self.switches,
            Role::Chargers => &self.chargers,
            Role::Attackers => &self.attackers,
            Role::Consistency => &self.consistency,
        }
    }
}

impl Rankings {
    /// The rank from 1 and the score of a form in one list.
    pub fn place(&self, role: Role, id: &str) -> Option<(usize, Option<f64>)> {
        let list = self.list(role);
        let i = list.iter().position(|entry| entry.id == id)?;
        Some((i + 1, list[i].score))
    }
}

fn scored<'a>(list: impl IntoIterator<Item = (&'a String, Option<f64>)>) -> Vec<Scored> {
    list.into_iter()
        .map(|(id, score)| Scored {
            id: id.clone(),
            score,
        })
        .collect()
}

pub(super) fn rankings(gm: &GameMaster, draft: &Draft) -> Result<Rankings, String> {
    let config = ranking_setup(gm, draft)?;
    let cup = official_cup(draft);
    // The engine finds the level cap of a custom cup in the game data.
    let capped = (config.cup.level_cap.unwrap_or(50.0) != 50.0).then(|| {
        let mut gm = gm.clone();
        gm.cups.push(config.cup.clone());
        gm
    });
    let gm = capped.as_ref().unwrap_or(gm);
    let (run, overall) = match ranker::pipeline(gm, &config, RunOptions::default()) {
        Ok(result) => result,
        // Every form is below the score that the official method needs.
        Err(ranker::Error::EmptyRanking) => {
            return Ok(Rankings {
                cup,
                ..Rankings::default()
            });
        }
        Err(e) => return Err(e.to_string()),
    };
    let role = |slug: &str| {
        let entries = run.scenarios.iter().find(|s| s.slug == slug);
        let entries: &[RankEntry] = entries.map_or(&[], |s| &s.entries);
        scored(entries.iter().map(|e| (&e.species_id, e.score)))
    };
    // The method combines the role scores. In a small cup, a role without a score makes each total
    // zero, and the order is then the order of the names. That is not a ranking.
    let total = |entries: &[ranker::OverallEntry]| {
        let none = entries.iter().all(|e| e.score == 0.0);
        scored(
            entries
                .iter()
                .map(|e| (&e.species_id, (!none).then_some(e.score))),
        )
    };
    Ok(Rankings {
        cup,
        overall: total(&overall.overall),
        leads: role("leads"),
        closers: role("closers"),
        switches: role("switches"),
        chargers: role("chargers"),
        attackers: role("attackers"),
        consistency: total(&overall.consistency),
    })
}
