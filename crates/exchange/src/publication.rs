//! One browser approval permits a single new format. Only the native process holds the verifier.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};
use studio_formats::{Draft, eligible, prepare_pvprank, sha256};

const SITE: &str = "https://pvprank.win";

#[derive(Serialize)]
pub struct Pairing {
    pub url: String,
    pub code: String,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Action {
    Status,
    Stage,
    Publish {
        slug: String,
        #[serde(rename = "setId")]
        set_id: String,
    },
    Disconnect,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranked {
    pub species_id: String,
    pub moveset: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "stage",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum State {
    Connected {
        account: String,
    },
    Draft {
        account: String,
        format_id: String,
        message: String,
    },
    Ranking {
        account: String,
        format_id: String,
        run_id: String,
    },
    Review {
        account: String,
        format_id: String,
        set_id: String,
        snapshot: String,
        eligible: Vec<String>,
        rankings: Vec<Ranked>,
    },
    Published {
        account: String,
        format_id: String,
        slug: String,
        version: u32,
        set_id: String,
        snapshot: String,
    },
    Disconnected,
}

pub struct Session {
    verifier: String,
    revision: Option<String>,
    review: Option<String>,
}

impl Session {
    pub fn start() -> Result<(Self, Pairing), String> {
        let mut random = [0; 32];
        getrandom::fill(&mut random).map_err(|_| "Cannot start a secure connection.")?;
        let verifier = hex::encode(random);
        let challenge = sha256(verifier.as_bytes());
        let (prefix, code) = challenge.split_at(56);
        Ok((
            Self {
                verifier,
                revision: None,
                review: None,
            },
            Pairing {
                url: format!("{SITE}/studio?challenge={prefix}"),
                code: code.to_uppercase(),
            },
        ))
    }

    pub fn request(
        &mut self,
        action: Action,
        saved: Option<(&str, &Draft)>,
    ) -> Result<State, String> {
        self.exchange(action, saved, post)
    }

    fn exchange(
        &mut self,
        action: Action,
        saved: Option<(&str, &Draft)>,
        send: impl FnOnce(&str, Value) -> Result<State, String>,
    ) -> Result<State, String> {
        let message = match action {
            Action::Stage => {
                let (id, draft) = saved.ok_or("Save the current revision first.")?;
                let proposal = prepare_pvprank(draft)?;
                if proposal.draft != *draft {
                    return Err("Select Apply team rules first.".into());
                }
                if self.revision.as_deref().is_some_and(|bound| bound != id) {
                    return Err("Connect again for a different revision.".into());
                }
                self.revision = Some(id.to_owned());
                json!({"action":"stage","format":proposal.format})
            }
            Action::Status => json!({"action":"status"}),
            Action::Disconnect => json!({"action":"disconnect"}),
            Action::Publish { slug, set_id } => {
                let (id, _) = saved.ok_or("Select the saved revision.")?;
                if self.revision.as_deref() != Some(id) || self.review.as_ref() != Some(&set_id) {
                    return Err("Review the official rankings for this revision first.".into());
                }
                if super::published::slug(&slug)? != slug {
                    return Err("Enter only the public URL ending.".into());
                }
                json!({"action":"publish","slug":slug,"setId":set_id})
            }
        };
        self.review = None;
        let state = send(&self.verifier, message)?;
        if let State::Review {
            eligible: pool,
            rankings,
            set_id,
            ..
        } = &state
        {
            let (id, draft) = saved.ok_or("Reopen the staged revision to compare rankings.")?;
            if Some(id) != self.revision.as_deref() {
                return Err("Reopen the staged revision.".into());
            }
            let field = eligible(draft)?;
            let official: HashSet<_> = pool.iter().map(String::as_str).collect();
            if official.len() != pool.len()
                || field.len() != official.len()
                || field.iter().any(|s| !official.contains(s.as_str()))
            {
                return Err(format!(
                    "Eligibility differs. Studio has {} forms and PvPRank has {}. Review the private draft on PvPRank. Publication is blocked.",
                    field.len(),
                    pool.len()
                ));
            }
            let mut ranked = HashSet::new();
            if rankings.is_empty()
                || rankings.iter().any(|r| {
                    !official.contains(r.species_id.as_str()) || !ranked.insert(&r.species_id)
                })
            {
                return Err(
                    "The official Leads list is missing or invalid. Refresh the rankings.".into(),
                );
            }
            self.review = Some(set_id.clone());
        }
        Ok(state)
    }
}

fn post(verifier: &str, message: Value) -> Result<State, String> {
    settled(message, |message| send(verifier, message))
}

/// PvPRank can publish the format although its reply is lost. The status then shows the
/// publication, so that Studio can record its link.
fn settled(
    message: Value,
    send: impl Fn(&Value) -> Result<State, String>,
) -> Result<State, String> {
    send(&message).or_else(|error| {
        if message["action"] == "publish"
            && let Ok(state @ State::Published { .. }) = send(&json!({"action":"status"}))
        {
            return Ok(state);
        }
        Err(error)
    })
}

fn send(verifier: &str, message: &Value) -> Result<State, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .post(format!("{SITE}/api/studio"))
        .header("Origin", SITE)
        .header("Authorization", format!("Bearer {verifier}"))
        .header("Content-Type", "application/json")
        .send(message.to_string().as_bytes())
        .map_err(|_| "Cannot reach PvPRank. Check the connection and refresh the status.")?;
    let status = response.status();
    let text = response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| "Cannot read the PvPRank response.")?;
    if !status.is_success() {
        if let Ok(error) = serde_json::from_str::<Value>(&text)
            && let Some(message) = error["error"].as_str()
        {
            return Err(message.to_owned());
        }
        return Err(format!(
            "PvPRank publication is unavailable (HTTP {status})."
        ));
    }
    serde_json::from_str(&text)
        .map_err(|_| "PvPRank did not return a supported publication response.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn review(d: &Draft) -> State {
        State::Review {
            account: "Editor".into(),
            format_id: "fmt_test".into(),
            set_id: "set_test".into(),
            snapshot: "fixture".into(),
            eligible: eligible(d).unwrap(),
            rankings: eligible(d)
                .unwrap()
                .into_iter()
                .map(|species_id| Ranked {
                    species_id,
                    moveset: vec![],
                })
                .collect(),
        }
    }

    #[test]
    fn a_lost_publish_reply_asks_for_the_status_one_time() {
        let published = || State::Published {
            account: "Editor".into(),
            format_id: "fmt_test".into(),
            slug: "fixture".into(),
            version: 1,
            set_id: "set_test".into(),
            snapshot: "fixture".into(),
        };
        let run = |action: &str, status: Result<State, String>| {
            let sent = std::cell::RefCell::new(vec![]);
            let state = settled(json!({ "action": action }), |message| {
                let name = message["action"].as_str().unwrap().to_owned();
                sent.borrow_mut().push(name.clone());
                if name == "status" && sent.borrow().len() == 2 {
                    status.clone()
                } else {
                    Err("lost".into())
                }
            });
            (state, sent.into_inner())
        };
        let (state, sent) = run("publish", Ok(published()));
        assert!(matches!(state, Ok(State::Published { slug, .. }) if slug == "fixture"));
        assert_eq!(sent, ["publish", "status"]);

        // The first error tells why PvPRank did not publish the format.
        for status in [Ok(review(&Draft::default())), Err("status".into())] {
            assert_eq!(run("publish", status).0.err().unwrap(), "lost");
        }
        let (state, sent) = run("stage", Ok(published()));
        assert_eq!(state.err().unwrap(), "lost");
        assert_eq!(sent, ["stage"]);
    }

    #[test]
    fn approval_is_split_and_only_a_matching_review_can_publish() {
        let (mut session, pairing) = Session::start().unwrap();
        let challenge = format!(
            "{}{}",
            pairing.url.split_once('=').unwrap().1,
            pairing.code.to_lowercase()
        );
        assert_eq!(challenge, sha256(session.verifier.as_bytes()));
        assert!(!pairing.url.contains(&session.verifier));
        let draft = prepare_pvprank(&Draft::default()).unwrap().draft;
        let saved = Some(("1", &draft));
        let confirm = || Action::Publish {
            slug: "fixture".into(),
            set_id: "set_test".into(),
        };
        assert!(session.exchange(confirm(), saved, |_, _| panic!()).is_err());
        session
            .exchange(Action::Stage, saved, |_, body| {
                assert_eq!(body["action"], "stage");
                assert_eq!(body["format"].as_object().unwrap().len(), 2);
                Ok(review(&draft))
            })
            .unwrap();
        assert!(
            session
                .exchange(confirm(), Some(("2", &draft)), |_, _| panic!())
                .is_err()
        );
        session
            .exchange(confirm(), saved, |_, body| {
                assert_eq!(
                    body,
                    json!({"action":"publish","slug":"fixture","setId":"set_test"})
                );
                Ok(State::Published {
                    account: "Editor".into(),
                    format_id: "fmt_test".into(),
                    slug: "fixture".into(),
                    version: 1,
                    set_id: "set_test".into(),
                    snapshot: "fixture".into(),
                })
            })
            .unwrap();
        let mut filtered = review(&draft);
        if let State::Review { rankings, .. } = &mut filtered {
            rankings.pop();
        }
        session
            .exchange(Action::Status, saved, |_, _| Ok(filtered))
            .unwrap();
        let mut mismatch = review(&draft);
        if let State::Review {
            eligible, rankings, ..
        } = &mut mismatch
        {
            eligible.pop();
            rankings.pop();
        }
        assert!(
            session
                .exchange(Action::Status, saved, |_, _| Ok(mismatch))
                .is_err()
        );
        let mut wrong = review(&draft);
        if let State::Review { rankings, .. } = &mut wrong {
            rankings[0].species_id = "unknown".into();
        }
        assert!(
            session
                .exchange(Action::Status, saved, |_, _| Ok(wrong))
                .is_err()
        );
        assert!(session.exchange(confirm(), saved, |_, _| panic!()).is_err());
    }
}
