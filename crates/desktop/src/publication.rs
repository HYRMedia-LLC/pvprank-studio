use std::sync::Mutex;
use studio_exchange::publication::{Action, Pairing, Session, State};
use studio_library::Library;

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Starts a PvPRank session. The user signs in with Discord at the pairing link.
pub fn connect() -> Result<Pairing, String> {
    let (session, pairing) = Session::start()?;
    *SESSION.lock().map_err(|_| "Restart Studio to connect.")? = Some(session);
    Ok(pairing)
}

/// Sends `action` for the saved revision `revision`, and records a publication.
pub fn request(revision: Option<String>, action: Action) -> Result<State, String> {
    let mut guard = SESSION.lock().map_err(|_| "Restart Studio to connect.")?;
    if matches!(action, Action::Disconnect) {
        if let Some(mut session) = guard.take() {
            let _ = session.request(Action::Disconnect, None);
        }
        return Ok(State::Disconnected);
    }
    let session = guard.as_mut().ok_or("Connect with Discord first.")?;
    let saved = if let Some(id) = revision {
        Some(
            Library::open()?
                .history()?
                .into_iter()
                .find(|r| r.id == id)
                .ok_or("Cannot find the selected revision.")?,
        )
    } else {
        None
    };
    let state = session.request(action, saved.as_ref().map(|r| (r.id.as_str(), &r.draft)))?;
    if let State::Published {
        format_id,
        slug,
        version,
        set_id,
        snapshot,
        ..
    } = &state
    {
        let id = &saved.as_ref().ok_or("Select the published revision.")?.id;
        let receipt = studio_library::Publication {
            format_id: format_id.clone(),
            slug: slug.clone(),
            version: *version,
            set_id: set_id.clone(),
            snapshot: snapshot.clone(),
        };
        Library::open()
            .and_then(|db| db.record_publication(id, &receipt))
            .map_err(|e| {
                format!("Published at https://pvprank.win/f/{slug}. Cannot save the link. {e}")
            })?;
    }
    Ok(state)
}
