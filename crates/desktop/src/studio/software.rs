//! Software updates: the check on GitHub Releases, installation and restart.

use rune::Tx;
use std::sync::atomic::Ordering;

use super::*;
use crate::updates;

impl Studio {
    /// A check or an installation is running, or an installed update waits for a restart.
    pub fn update_busy(&self) -> bool {
        matches!(
            self.updates.stage,
            UpdateStage::Checking
                | UpdateStage::Installing
                | UpdateStage::Installed
                | UpdateStage::RestartFailed
        )
    }

    /// Why Studio cannot install the update or restart now, if it cannot.
    pub fn install_block(&self) -> Option<String> {
        let action = if self.updates.stage == UpdateStage::Installed {
            "restarting Studio"
        } else {
            "installing the update"
        };
        if self.saving || self.job.is_some() || self.publication.busy {
            return Some(format!(
                "Wait for the current task to finish before {action}."
            ));
        }
        if self.screen == Screen::Setup {
            return Some(format!(
                "Finish the new format or return to the league list before {action}."
            ));
        }
        let saved = self
            .saved
            .as_ref()
            .map_or_else(Draft::default, |s| s.draft.clone());
        (self.has_cup && self.draft() != saved)
            .then(|| format!("Save your revision before {action}."))
    }

    /// The label of the Updates button.
    pub fn update_label(&self) -> String {
        let u = &self.updates;
        match u.stage {
            UpdateStage::Installing if u.percent == 100 => "Installing…".into(),
            UpdateStage::Installing => format!("Update {}%", u.percent),
            UpdateStage::Installed | UpdateStage::RestartFailed => "Update installed".into(),
            UpdateStage::Available if u.offer.as_ref().is_some_and(|o| o.supported) => {
                "Update available".into()
            }
            _ => "Updates".into(),
        }
    }

    /// Opens or closes the Software updates sheet. It stays open while an update installs.
    pub fn show_updates(&mut self, open: bool) {
        // Another sheet is in front of the window.
        let other = self.sheet_open() && !self.updates.open;
        let blocked = self.updates.stage == UpdateStage::Installing || other;
        if !blocked {
            self.updates.open = open;
        }
    }

    /// Includes prereleases in the check, or not.
    pub fn include_previews(&mut self, include: bool) {
        if !self.update_busy() {
            self.updates = Updates {
                open: true,
                previews: include,
                ..Updates::default()
            };
        }
    }

    pub fn check_updates(&mut self) {
        if self.update_busy() {
            return;
        }
        let u = &mut self.updates;
        u.stage = UpdateStage::Checking;
        u.offer = None;
        u.message.clear();
        let previews = u.previews;
        self.spawn(
            move || updates::check(previews),
            |s, offer, _| match offer {
                Ok(offer) => {
                    s.updates.stage = if offer.is_some() {
                        UpdateStage::Available
                    } else {
                        UpdateStage::Current
                    };
                    s.updates.offer = offer;
                }
                Err(e) => s.set_update_stage(UpdateStage::Error, e),
            },
        );
    }

    fn set_update_stage(&mut self, stage: UpdateStage, message: String) {
        self.updates.stage = stage;
        self.updates.message = message;
    }

    /// Opens the release notes of the offered version, or the release list.
    pub fn release_notes(&mut self, tx: &mut Tx) {
        let mut url = "https://github.com/HYRMedia-LLC/pvprank-studio/releases".to_owned();
        if let Some(offer) = &self.updates.offer {
            url += &format!("/tag/v{}", offer.version);
        }
        if let Err(e) = tx.open_url(&url) {
            self.set_update_stage(UpdateStage::Error, e.to_string());
        }
    }

    /// Installs the offered update. It runs while the stage stays at installing.
    pub fn install_update(&mut self) {
        let supported = self.updates.offer.as_ref().is_some_and(|o| o.supported);
        if self.updates.stage == UpdateStage::Available
            && supported
            && self.install_block().is_none()
        {
            self.updates.stage = UpdateStage::Installing;
            self.updates.percent = 0;
        }
    }

    /// Installs `offer` as installation `id`, and stops the installation before.
    pub(super) fn start_install(&mut self, id: u64, offer: Option<Offer>) {
        self.versions
            .install
            .store(if offer.is_some() { id } else { 0 }, Ordering::Relaxed);
        let Some(offer) = offer else { return };
        let (handle, versions) = (self.handle.clone(), self.versions.clone());
        std::thread::spawn(move || {
            let live = || versions.install.load(Ordering::Relaxed) == id;
            let result = caught(|| {
                updates::install(offer, |percent| {
                    if live() {
                        handle.update(move |s: &mut Studio, _| s.updates.percent = percent);
                    }
                    live()
                })
            });
            if live() {
                handle.update(move |s: &mut Studio, _| match result {
                    Ok(message) => s.set_update_stage(UpdateStage::Installed, message),
                    Err(e) => s.set_update_stage(UpdateStage::Error, e),
                });
            }
        });
    }

    /// Restarts Studio into the installed update (macOS).
    pub fn restart(&mut self) {
        if !(self.mac
            && self.updates.stage == UpdateStage::Installed
            && self.install_block().is_none())
        {
            return;
        }
        self.spawn(updates::restart, |s, restarted, _| {
            if let Err(e) = restarted {
                s.set_update_stage(UpdateStage::RestartFailed, e);
            }
        });
    }
}
