//! The official rankings of a cup: the lists that PvPRank publishes for the same rules.

use pvpoke_rust::{
    gamemaster::{GameMaster, RANKING_CATEGORIES},
    ranker::{self, Config, RankEntry, RunObserver, RunOptions},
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

pub(super) fn rankings(
    gm: &GameMaster,
    draft: &Draft,
    observer: Option<&dyn RunObserver>,
) -> Result<Rankings, String> {
    let cup = official_cup(draft);
    let mut rankings = rank(gm, &ranking_setup(gm, draft)?, cup, observer)?;
    if cup.is_some() {
        let custom = rank(gm, &custom_ranking_setup(gm, draft)?, None, observer)?;
        rankings.custom = Some(Box::new(custom));
    }
    Ok(rankings)
}

fn rank(
    gm: &GameMaster,
    config: &Config,
    cup: Option<&'static str>,
    observer: Option<&dyn RunObserver>,
) -> Result<Rankings, String> {
    // The engine finds the level cap of a custom cup in the game data.
    let capped = (config.cup.level_cap.unwrap_or(50.0) != 50.0).then(|| {
        let mut gm = gm.clone();
        gm.cups.push(config.cup.clone());
        gm
    });
    let gm = capped.as_ref().unwrap_or(gm);
    let pipeline =
        ranker::run_observed(gm, config, RunOptions::default(), observer).and_then(|run| {
            let overall = ranker::build_overall_from(gm, config, &run)?;
            Ok((run, overall))
        });
    let (run, overall) = match pipeline {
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
    let role = |slug| {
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
    let [_, leads, closers, switches, chargers, attackers, _] = RANKING_CATEGORIES.map(role);
    Ok(Rankings {
        cup,
        overall: totals(&overall.overall),
        leads,
        closers,
        switches,
        chargers,
        attackers,
        consistency: totals(&overall.consistency),
        custom: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_formats::{official_draft, snapshot};

    #[test]
    fn each_list_has_the_category_with_its_name() {
        assert_eq!(
            Role::ALL.map(|r| r.label().to_lowercase()),
            RANKING_CATEGORIES
        );
        let gm = snapshot().unwrap();
        let config = ranking_setup(gm, &official_draft(gm, "gymbreakers").unwrap()).unwrap();
        let (run, _) = ranker::pipeline(gm, &config, RunOptions::default()).unwrap();
        let rankings = rank(gm, &config, None, None).unwrap();
        for scenario in &run.scenarios {
            let role = |r: &Role| r.label().to_lowercase() == scenario.slug;
            let list = rankings.list(Role::ALL.into_iter().find(role).unwrap());
            let entries = scenario
                .entries
                .iter()
                .filter_map(|e| Some((&e.species_id, e.score?)));
            assert!(!list.is_empty() && list.iter().map(|s| (&s.id, s.score)).eq(entries));
        }
        assert_eq!(run.scenarios.len(), 5);
    }
}
