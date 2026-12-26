//! Publication on PvPRank: the proposal, the Discord connection, staging and publishing.

use rune::Tx;
use std::collections::{HashMap, HashSet};
use studio_exchange::publication::{Action, State as Remote};
use studio_library::Library as Revisions;

use super::*;
use crate::publication;
use crate::ui::title;

impl Studio {
    /// Whether the current revision can be staged or published.
    pub fn ready_to_publish(&self) -> bool {
        let p = &self.publication;
        let (Some(saved), Some(run)) = (&self.saved, &self.run) else {
            return false;
        };
        self.draft() == saved.draft
            && run.draft.same_results(&saved.draft)
            && p.proposal.as_ref().is_some_and(|p| !p.changes)
            && p.staged.as_ref().is_none_or(|s| *s == saved.id)
    }

    /// Asks what PvPRank accepts for the rules, and the last public link of the revision.
    pub(super) fn ask_proposal(&mut self) {
        let (draft, version, revision) = (self.draft(), self.version, self.current_revision());
        let asked = draft.clone();
        let p = &mut self.publication;
        p.busy = true;
        p.error.clear();
        p.asking = Some(version);
        self.spawn(
            move || {
                let accepted = match studio_formats::prepare_pvprank(&draft) {
                    Ok(proposal) => proposal,
                    Err(e) => return Ok(Err(e)),
                };
                let slug = match revision {
                    Some(id) => Revisions::open()?
                        .last_publication(&id)?
                        .map(|link| link.slug),
                    None => None,
                };
                Ok(Ok(Proposal {
                    changes: accepted.draft != draft,
                    draft: accepted.draft,
                    notes: accepted.notes,
                    added: accepted.added,
                    slug,
                }))
            },
            // A new name or team rule keeps the version.
            move |s, proposal, _| {
                if s.draft() == asked {
                    s.proposed(version, proposal);
                }
            },
        );
    }

    /// The answer to the proposal request of `version`: a proposal, or the rule that PvPRank
    /// cannot hold. An answer for older rules or runs goes.
    pub(super) fn proposed(
        &mut self,
        version: u64,
        proposal: Result<Result<Proposal, String>, String>,
    ) {
        let p = &mut self.publication;
        // A rule change ended the request, and another task may hold `busy` now.
        if p.asking != Some(version) {
            return;
        }
        p.asking = None;
        p.busy = false;
        if version != self.version {
            return;
        }
        match proposal {
            Ok(Ok(proposal)) => p.proposal = Some(proposal),
            Ok(Err(reason)) => p.blocked = Some(reason),
            Err(e) => self.publish_failed(e),
        }
    }

    pub fn prepare(&mut self) {
        let p = &mut self.publication;
        if p.busy {
            return;
        }
        p.confirming = false;
        p.proposal = None;
        p.blocked = None;
        self.ask_proposal();
    }

    /// Takes the roster changes that PvPRank asks for. The rankings stay the same.
    pub fn adopt(&mut self) {
        let p = &self.publication;
        let Some(proposal) = p.proposal.clone().filter(|p| p.changes) else {
            return;
        };
        if p.busy {
            return;
        }
        self.change(edit(&proposal.draft), false);
        // The rules can have other positions now.
        self.open_team_item(None);
        self.publication.proposal = Some(Proposal {
            changes: false,
            slug: None,
            ..proposal
        });
    }

    /// Starts a PvPRank session and opens its Discord sign-in in the browser.
    pub fn connect(&mut self) {
        let p = &mut self.publication;
        if p.busy || !matches!(p.remote, Remote::Disconnected) {
            return;
        }
        p.error.clear();
        p.busy = true;
        self.spawn(publication::connect, |s, pairing, tx| {
            let opened = pairing.and_then(|p| {
                tx.open_url(&p.url)
                    .map(|()| p.code)
                    .map_err(|e| e.to_string())
            });
            match opened {
                Ok(code) => {
                    s.publication.code = code;
                    s.publication.busy = false;
                }
                Err(e) => s.publish_failed(e),
            }
        });
    }

    /// Sends `action` to PvPRank: a status check, staging the revision, publishing it, or
    /// disconnecting.
    pub fn remote_action(&mut self, action: PublishAction) {
        let ready = self.ready_to_publish();
        let p = &self.publication;
        let stageable = matches!(p.remote, Remote::Connected { .. } | Remote::Draft { .. });
        let reviewing = matches!(p.remote, Remote::Review { .. });
        let blocked = p.busy
            || (action == PublishAction::Stage && (!ready || !stageable))
            || (action == PublishAction::Publish && (!p.confirming || !ready || !reviewing));
        if blocked {
            return;
        }
        let staged = if action == PublishAction::Stage {
            self.saved.as_ref().map(|s| s.id.clone())
        } else {
            p.staged.clone()
        };
        let action = match action {
            PublishAction::Status => Action::Status,
            PublishAction::Stage => Action::Stage,
            PublishAction::Publish => {
                let set_id = match &p.remote {
                    Remote::Review { set_id, .. } => set_id.clone(),
                    _ => String::new(),
                };
                Action::Publish {
                    slug: self.slug.text.clone(),
                    set_id,
                }
            }
            PublishAction::Disconnect => Action::Disconnect,
        };
        let p = &mut self.publication;
        p.staged = staged.clone();
        p.error.clear();
        p.busy = true;
        p.confirming = false;
        self.spawn(
            move || publication::request(staged, action),
            |s, remote, _| match remote {
                Ok(remote) => s.remote_changed(remote),
                Err(e) => s.publish_failed(e),
            },
        );
    }

    fn remote_changed(&mut self, remote: Remote) {
        let saved = self.saved.as_ref().map(|s| s.id.clone());
        let p = &mut self.publication;
        if matches!(remote, Remote::Disconnected) {
            let proposal = p.proposal.take();
            *p = Publication {
                proposal,
                ..Publication::default()
            };
            set_text(&mut self.slug, "");
        } else {
            if let (Remote::Published { slug, .. }, Some(proposal)) = (&remote, &mut p.proposal)
                && p.staged.is_some()
                && p.staged == saved
            {
                proposal.slug = Some(slug.clone());
            }
            p.remote = remote;
            p.busy = false;
            p.code.clear();
            p.confirming = false;
        }
        self.review_changed();
    }

    /// A review compares the eligible forms of the old data. The next status compares them again.
    pub(super) fn forget_review(&mut self) {
        let p = &mut self.publication;
        if let Remote::Review {
            account, format_id, ..
        } = &p.remote
        {
            p.remote = Remote::Draft {
                account: account.clone(),
                format_id: format_id.clone(),
                message: "The game data changed. Refresh the status to review the official rankings again."
                    .into(),
            };
        }
    }

    fn publish_failed(&mut self, message: String) {
        let p = &mut self.publication;
        p.busy = false;
        p.error = message;
        p.confirming = false;
    }

    /// The designer typed in the public link field.
    pub fn slug_edited(&mut self) {
        self.publication.confirming = false;
    }

    pub fn confirm_publish(&mut self, open: bool) {
        self.publication.confirming = open;
    }

    /// Opens `path` on pvprank.win in the browser.
    pub fn visit(&mut self, path: &str, tx: &mut Tx) {
        if let Err(e) = tx.open_url(&format!("https://pvprank.win/{path}")) {
            self.publish_failed(e.to_string());
        }
    }

    /// Fills the review's read-only fields from the run and PvPRank's rankings.
    pub(super) fn review_changed(&mut self) {
        let compared = self
            .run
            .as_ref()
            .and_then(|run| compared(run, &self.publication.remote));
        let (diff, omitted) = match compared {
            Some(Comparison {
                differences,
                omitted,
                ..
            }) => (
                differences
                    .iter()
                    .map(|r| format!("{}   #{} → #{}{}", r.name, r.rank, r.official, r.moves))
                    .collect::<Vec<_>>()
                    .join("\n"),
                omitted.join(", "),
            ),
            None => (String::new(), String::new()),
        };
        set_text(&mut self.rank_diff, &diff);
        set_text(&mut self.omitted, &omitted);
    }
}

/// A form whose official rank or moves differ from the local run.
pub struct Difference {
    pub name: String,
    pub rank: usize,
    pub official: usize,
    pub moves: String,
}

/// The official ranking beside the local one.
pub struct Comparison<'a> {
    /// The forms whose official rank or moves differ.
    pub differences: Vec<Difference>,
    /// The eligible forms that the official ranking leaves out.
    pub omitted: Vec<&'a str>,
    /// The forms in the official ranking.
    pub total: usize,
    /// The official forms that the local run does not have.
    pub missing: Vec<String>,
    /// PvPRank ranks each published format as a custom format. A local run of a league or an
    /// official cup has other data, so its ranks and moves are not comparable.
    pub comparable: bool,
}

/// Compares the Leads list of a review with the Leads list of the local run.
pub fn compared<'a>(run: &'a Run, remote: &Remote) -> Option<Comparison<'a>> {
    let Remote::Review { rankings, .. } = remote else {
        return None;
    };
    let rows: HashMap<&str, &studio_analysis::Entry> =
        run.report.rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let comparable = run.report.rankings.cup.is_none();
    let leads = run.report.rankings.leads.iter().enumerate();
    let local: HashMap<&str, usize> = leads.map(|(i, r)| (r.id.as_str(), i + 1)).collect();
    let mut missing = Vec::new();
    let mut differences = Vec::new();
    for (i, r) in rankings.iter().enumerate() {
        let id = r.species_id.as_str();
        if !comparable {
            if !rows.contains_key(id) {
                missing.push(id.into());
            }
            continue;
        }
        let (Some(rank), Some(row)) = (local.get(id), rows.get(id)) else {
            missing.push(id.into());
            continue;
        };
        let moves = if row.moves == r.moveset {
            String::new()
        } else {
            let names =
                |list: &[String]| list.iter().map(|m| title(m)).collect::<Vec<_>>().join(", ");
            format!("  ·  {} → {}", names(&row.moves), names(&r.moveset))
        };
        if *rank != i + 1 || !moves.is_empty() {
            differences.push(Difference {
                name: row.name.clone(),
                rank: *rank,
                official: i + 1,
                moves,
            });
        }
    }
    let ranked: HashSet<&str> = rankings.iter().map(|r| r.species_id.as_str()).collect();
    let omitted = run
        .report
        .rows
        .iter()
        .filter(|r| !ranked.contains(r.id.as_str()))
        .map(|r| r.name.as_str())
        .collect();
    Some(Comparison {
        differences,
        omitted,
        total: rankings.len(),
        missing,
        comparable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::tests::studio;
    use studio_exchange::publication::Ranked;

    #[test]
    fn a_review_compares_ranks_only_with_a_custom_format() {
        let gm = studio_formats::snapshot().unwrap();
        let mountain = studio_formats::official_draft(gm, "mountain").unwrap();
        for (draft, comparable) in [(Draft::default(), true), (mountain, false)] {
            let report = studio_analysis::analyze(&draft).unwrap();
            // PvPRank swaps the first two forms, and adds a form that cannot enter the cup.
            let mut ids: Vec<_> = report.rankings.leads.iter().map(|r| r.id.clone()).collect();
            ids.swap(0, 1);
            ids.push("unknown".into());
            let moves = |id: &String| report.rows.iter().find(|r| r.id == *id);
            let rankings = ids.iter().map(|id| Ranked {
                species_id: id.clone(),
                moveset: moves(id).map_or_else(Vec::new, |r| r.moves.clone()),
            });
            let remote = Remote::Review {
                account: String::new(),
                format_id: String::new(),
                set_id: String::new(),
                snapshot: String::new(),
                eligible: vec![],
                rankings: rankings.collect(),
            };
            let mut s = studio();
            s.change(edit(&draft), false);
            s.rank(draft);
            s.ranked(s.version, Arc::new(report), None);
            let review = compared(s.run.as_ref().unwrap(), &remote).unwrap();
            assert_eq!(review.comparable, comparable);
            assert_eq!(review.differences.len(), if comparable { 2 } else { 0 });
            assert_eq!(review.missing, ["unknown"]);
        }
    }
}
