//! The official rankings of a cup: the lists that PvPRank publishes for the same rules.

use pvpoke_rust::{
    gamemaster::GameMaster,
    ranker::{self, Config, RankEntry, RunOptions},
};
use serde::Serialize;
use studio_formats::{Draft, custom_ranking_setup, official_cup, ranking_setup};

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
    pub score: f64,
}

/// The seven official lists. The order of a list gives the ranks. A form without a score has no
/// place in a list.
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
    /// The lists of a league or an official cup with the method for custom formats.
    #[serde(skip)]
    custom: Option<Box<Rankings>>,
}

impl Rankings {
    /// The lists for a comparison with `other`. PvPoke ranks an official cup and a custom cup in
    /// two different ways. When only one of the two is official, its lists use the method for
    /// custom formats, so each change of a rank comes from the rules.
    pub fn compared_with(&self, other: &Self) -> &Self {
        match &self.custom {
            Some(custom) if other.cup.is_none() => custom,
            _ => self,
        }
    }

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
    pub fn place(&self, role: Role, id: &str) -> Option<(usize, f64)> {
        let list = self.list(role);
        let i = list.iter().position(|entry| entry.id == id)?;
        Some((i + 1, list[i].score))
    }

    /// The reason that the list of `role` is empty.
    pub fn empty(&self, role: Role) -> Option<String> {
        if !self.list(role).is_empty() {
            return None;
        }
        let full = Role::ALL.into_iter().filter(|r| !self.list(*r).is_empty());
        let full: Vec<_> = full.map(Role::label).collect();
        let mut text = format!(
            "The PvPRank method gives no {} scores to a cup with so few strong Pokémon.",
            role.label()
        );
        if !full.is_empty() {
            text += &format!(" These lists have scores: {}.", full.join(", "));
        }
        Some(text)
    }
}

/// The method combines the role scores into a total. In a small cup, a role without a score makes
/// each total zero, and the order is then the order of the names. That is not a ranking.
fn totals(entries: &[ranker::OverallEntry]) -> Vec<Scored> {
    if entries.iter().all(|e| e.score == 0.0) {
        return vec![];
    }
    let scored = |e: &ranker::OverallEntry| Scored {
        id: e.species_id.clone(),
        score: e.score,
    };
    entries.iter().map(scored).collect()
}

pub(super) fn rankings(gm: &GameMaster, draft: &Draft) -> Result<Rankings, String> {
    let cup = official_cup(draft);
    let mut rankings = rank(gm, &ranking_setup(gm, draft)?, cup)?;
    if cup.is_some() {
        let custom = rank(gm, &custom_ranking_setup(gm, draft)?, None)?;
        rankings.custom = Some(Box::new(custom));
    }
    Ok(rankings)
}

fn rank(gm: &GameMaster, config: &Config, cup: Option<&'static str>) -> Result<Rankings, String> {
    // The engine finds the level cap of a custom cup in the game data.
    let capped = (config.cup.level_cap.unwrap_or(50.0) != 50.0).then(|| {
        let mut gm = gm.clone();
        gm.cups.push(config.cup.clone());
        gm
    });
    let gm = capped.as_ref().unwrap_or(gm);
    let (run, overall) = match ranker::pipeline(gm, config, RunOptions::default()) {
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
        let scored = |e: &RankEntry| {
            Some(Scored {
                id: e.species_id.clone(),
                score: e.score?,
            })
        };
        entries.iter().filter_map(scored).collect()
    };
    Ok(Rankings {
        cup,
        overall: totals(&overall.overall),
        leads: role("leads"),
        closers: role("closers"),
        switches: role("switches"),
        chargers: role("chargers"),
        attackers: role("attackers"),
        consistency: totals(&overall.consistency),
        custom: None,
    })
}
