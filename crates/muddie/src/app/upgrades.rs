//! Muddie brought up to date, as the window sees it: on starting, whether a
//! newer one is out, offered once; asked to, got ready meanwhile, and put
//! in place on leaving; and, the time after, said. How each step is done is
//! in crate::upgrade.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::*;
use crate::upgrade::{self, Installed, Ready};

/// Where the releases are looked for and fetched from: those published,
/// but another for the tests.
#[derive(Clone)]
pub(crate) struct Source {
    pub latest: String,
    pub downloads: String,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            latest: upgrade::LATEST.to_owned(),
            downloads: upgrade::DOWNLOADS.to_owned(),
        }
    }
}

/// What the window knows of a newer Muddie.
#[derive(Default)]
pub(crate) struct Upgrades {
    /// How this one was installed; none, as when built, is never offered
    /// one.
    pub installed: Option<Installed>,
    pub work: Option<PathBuf>,
    pub source: Source,
    looking: Option<Receiver<Result<Option<String>, String>>>,
    /// Looked for because the player asked, who is told what came of it
    /// even when there is nothing newer.
    asked: bool,
    /// The newer one out, offered until it is answered.
    pub offered: Option<String>,
    getting: Option<Receiver<Result<Ready, String>>>,
    /// Got ready, to be put in place on leaving.
    pub ready: Option<Ready>,
}

impl Upgrades {
    /// What there is of it as Muddie starts: the one installed, and if the
    /// settings say so, the look for a newer one, away from the window.
    pub(super) fn at_start(settings: &Settings, ctx: &egui::Context) -> Self {
        let mut upgrades = Self {
            installed: upgrade::installed(),
            work: upgrade::work_dir(),
            ..Self::default()
        };
        if settings.update_muddie && upgrades.installed.is_some() {
            upgrades.look(ctx);
        }
        upgrades
    }

    /// Whether it is looking for a newer one now.
    pub(super) fn is_looking(&self) -> bool {
        self.looking.is_some()
    }

    /// Looks for a newer one because the player asked.
    pub(super) fn look_now(&mut self, ctx: &egui::Context) {
        self.asked = true;
        self.look(ctx);
    }

    pub(super) fn look(&mut self, ctx: &egui::Context) {
        let (tell, told) = channel();
        let (latest, ctx) = (self.source.latest.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tell.send(upgrade::newer(&latest));
            ctx.request_repaint();
        });
        self.looking = Some(told);
    }
}

impl App {
    /// Said once, the time after Muddie was brought up to date.
    pub(super) fn say_brought_up(&mut self) {
        let work = self.upgrades.work.clone();
        let installed = self.upgrades.installed.clone();
        if let Some(version) =
            work.and_then(|work| upgrade::just_brought_up(&work, installed.as_ref()))
        {
            let said = trf("Muddie brought up to date: {0}.", &[&version]);
            self.tabs[self.active].say_again(&said, false);
        }
    }

    /// Takes what came of looking for a newer Muddie and of getting it
    /// ready, once each is done.
    pub(super) fn check_upgrades(&mut self) {
        if let Some(looking) = &self.upgrades.looking {
            match looking.try_recv() {
                Err(TryRecvError::Empty) => {}
                found => {
                    self.upgrades.looking = None;
                    let asked = std::mem::take(&mut self.upgrades.asked);
                    // Offline, say, is no reason to bother anyone who did
                    // not ask.
                    match found {
                        Ok(Ok(Some(version))) => self.offer_upgrade(version),
                        Ok(Ok(None)) if asked => {
                            let said = trf(
                                "Muddie {0} is the newest.",
                                &[crate::plugins::version::CURRENT],
                            );
                            self.tabs[self.active].say_again(&said, false);
                        }
                        Ok(Err(error)) if asked => {
                            let said = trf("Could not look for a new version: {0}", &[&error]);
                            self.tabs[self.active].say_again(&said, true);
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(getting) = &self.upgrades.getting {
            match getting.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(Ok(ready)) => {
                    self.upgrades.getting = None;
                    let said = trf(
                        "Muddie {0} is ready: it is put in place when you leave.",
                        &[&ready.version],
                    );
                    self.tabs[self.active].say_again(&said, false);
                    self.upgrades.ready = Some(ready);
                }
                Ok(Err(error)) => {
                    self.upgrades.getting = None;
                    let said = trf("Muddie could not be brought up to date: {0}", &[&error]);
                    self.tabs[self.active].say_again(&said, true);
                }
                Err(TryRecvError::Disconnected) => self.upgrades.getting = None,
            }
        }
    }

    /// Offered over the corner and under the bell, and said once: what it
    /// is and what is asked.
    fn offer_upgrade(&mut self, version: String) {
        self.upgrades.offered = Some(version);
        if let Some((what, about)) = self.upgrade_offered() {
            self.tabs[self.active].say_aside(&format!("{what} {about}"));
        }
    }

    /// What the newer one offered is, said as the offer says it.
    pub(super) fn upgrade_offered(&self) -> Option<(String, String)> {
        let version = self.upgrades.offered.as_ref()?;
        Some((
            trf("Muddie {0} is out.", &[version]),
            tr("Bring it up to date when you leave?").to_owned(),
        ))
    }

    /// The answer to the offer: yes gets it ready now, to be put in place
    /// on leaving; no leaves it until Muddie starts again.
    pub(super) fn answer_upgrade(&mut self, yes: bool) {
        let Some(version) = self.upgrades.offered.take() else {
            return;
        };
        let (Some(installed), Some(work), true) = (
            self.upgrades.installed.clone(),
            self.upgrades.work.clone(),
            yes,
        ) else {
            return;
        };
        let said = trf("Getting Muddie {0} ready…", &[&version]);
        self.tabs[self.active].say_again(&said, false);
        let (tell, told) = channel();
        let (downloads, ctx) = (self.upgrades.source.downloads.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tell.send(upgrade::prepare(&downloads, &version, &installed, &work));
            ctx.request_repaint();
        });
        self.upgrades.getting = Some(told);
    }

    /// Puts what was got ready in place, as Muddie leaves.
    pub(super) fn upgrade_on_leaving(&mut self) {
        let (Some(ready), Some(installed), Some(work)) = (
            self.upgrades.ready.take(),
            self.upgrades.installed.as_ref(),
            self.upgrades.work.as_ref(),
        ) else {
            return;
        };
        if let Err(error) = upgrade::apply(&ready, installed, work) {
            eprintln!("muddie: could not be brought up to date: {error}");
        }
    }
}

#[cfg(test)]
impl App {
    pub fn upgrades_for_tests(&mut self) -> &mut Upgrades {
        &mut self.upgrades
    }

    pub fn offer_upgrade_for_tests(&mut self, version: &str) {
        self.offer_upgrade(version.to_owned());
    }

    pub fn say_brought_up_for_tests(&mut self) {
        self.say_brought_up();
    }
}
