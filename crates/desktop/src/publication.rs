use std::sync::Mutex;
use studio_exchange::publication::{Action, Pairing, Session, State};
use studio_library::{Library, Saved};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Starts a PvPRank session. The user signs in with Discord at the pairing link.
pub fn connect() -> Result<Pairing, String> {
    let (session, pairing) = Session::start()?;
    *SESSION.lock().map_err(|_| "Restart Studio to connect.")? = Some(session);
    Ok(pairing)
}

/// Sends `action` for the saved revision `saved`, and records a publication.
pub fn request(saved: Option<Saved>, action: Action) -> Result<State, String> {
    let mut guard = SESSION.lock().map_err(|_| "Restart Studio to connect.")?;
    if matches!(action, Action::Disconnect) {
        if let Some(mut session) = guard.take() {
            let _ = session.request(Action::Disconnect, None);
        }
        return Ok(State::Disconnected);
    }
    let session = guard.as_mut().ok_or("Connect with Discord first.")?;
    if let Some(saved) = &saved
        && !Library::open()?.has(saved)?
    {
        return Err(format!(
            "Revision {} is no longer in the history. Save the rules as a new project. Then disconnect and connect again.",
            saved.id
        ));
    }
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
        let saved = saved.as_ref().ok_or("Select the published revision.")?;
        let receipt = studio_library::Publication {
            format_id: format_id.clone(),
            slug: slug.clone(),
            version: *version,
            set_id: set_id.clone(),
            snapshot: snapshot.clone(),
        };
        Library::open()
            .and_then(|db| db.record_publication(saved, &receipt))
            .map_err(|e| {
                format!("Published at https://pvprank.win/f/{slug}. Cannot save the link. {e}")
            })?;
    }
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use studio_formats::Draft;

    /// Runs again in a process of its own, because the library folder comes from the environment.
    #[test]
    fn a_project_that_reuses_the_revision_id_is_not_staged() {
        const FOLDER: &str = "STUDIO_STAGE_TEST";
        if std::env::var_os(FOLDER).is_none() {
            let folder = tempfile::tempdir().unwrap();
            let name = "publication::tests::a_project_that_reuses_the_revision_id_is_not_staged";
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env(FOLDER, "1")
                .env("PVPRANK_STUDIO_HOME", folder.path())
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
            return;
        }
        let library = Library::open().unwrap();
        let draft = Draft::default();
        let saved = Saved {
            id: library.save(&draft, None).unwrap(),
            draft: draft.clone(),
        };
        library.delete_project(&saved.id).unwrap();
        // The connection would refuse these rules, so this test never sends a request.
        let other = Draft {
            name: "Another cup".into(),
            ..draft
        };
        assert_ne!(
            studio_formats::prepare_pvprank(&other).unwrap().draft,
            other
        );
        assert_eq!(library.save(&other, None).unwrap(), saved.id);
        connect().unwrap();
        let error = request(Some(saved), Action::Stage).err().unwrap();
        assert_eq!(
            error,
            "Revision 1 is no longer in the history. Save the rules as a new project. Then disconnect and connect again."
        );
    }
}
