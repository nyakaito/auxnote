mod config;
mod discord;
mod lastfm;
pub(crate) mod native;
pub(crate) mod themes;
mod worker;

use self::{
    config::Settings,
    themes::State,
    worker::{Action, Event, FmStatus, Snapshot, Workers},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub struct Track {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position: u64,
    pub duration: u64,
}

impl Track {
    pub fn fingerprint(&self) -> (String, String, String, u64) {
        let normalize = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        (
            normalize(&self.title),
            normalize(&self.artist),
            normalize(&self.album),
            self.duration,
        )
    }
}

impl From<crate::app::NowPlaying> for Track {
    fn from(now: crate::app::NowPlaying) -> Self {
        Self {
            playing: now.playing && !now.loading,
            title: now.title,
            artist: now.subtitle,
            album: now.album_name,
            position: u64::from(now.position_ms.min(now.duration_ms)),
            duration: u64::from(now.duration_ms),
        }
    }
}

pub struct Extras {
    workers: Workers,
    next_sample: Instant,
    last_fm: FmStatus,
    discord_status: String,
    themes: Vec<State>,
    notice: String,
    draft: Settings,
    secret: String,
    confirm_disconnect: bool,
    confirm_discard: bool,
}

impl Extras {
    pub fn new(folder: PathBuf) -> anyhow::Result<Self> {
        Ok(Self {
            workers: Workers::new(folder)?,
            next_sample: Instant::now(),
            last_fm: FmStatus::default(),
            discord_status: "Disabled".into(),
            themes: Vec::new(),
            notice: String::new(),
            draft: Settings::default(),
            secret: String::new(),
            confirm_disconnect: false,
            confirm_discard: false,
        })
    }

    pub fn sample_due(&self) -> bool {
        let control = self.workers.control.borrow();
        (control.settings.discord || control.settings.lastfm) && Instant::now() >= self.next_sample
    }

    pub fn sample(&mut self, now: Option<crate::app::NowPlaying>) {
        self.next_sample = Instant::now() + Duration::from_secs(config::POLL_SECONDS);
        let track = now
            .filter(|track| !track.resuming && !track.is_episode)
            .map(Track::from);
        self.workers.playback.send_replace(Snapshot {
            track,
            observed: Some(Instant::now()),
        });
    }

    pub fn refresh(&mut self, ctx: &egui::Context, proxy: &crate::settings::ProxyConfig) -> bool {
        self.workers.control.send_if_modified(|control| {
            if &control.proxy == proxy {
                return false;
            }
            control.proxy = proxy.clone();
            true
        });
        let mut reload = false;
        for event in self.workers.events.try_iter() {
            match event {
                Event::Notice(message) => self.notice = message,
                Event::LastFm(status) => self.last_fm = status,
                Event::Settings(settings) => self.draft = settings,
                Event::Themes(states, changed) => {
                    self.themes = states;
                    reload |= changed;
                }
            }
        }
        if let Some(status) = self.workers.discord_status.try_iter().last() {
            self.discord_status = status;
        }
        ctx.request_repaint_after(Duration::from_secs(config::POLL_SECONDS));
        reload
    }

    fn send(&mut self, action: Action) {
        if self.workers.actions.send(action).is_err() {
            self.notice = "Integration worker unavailable".into();
        }
    }

    fn save(&mut self) -> bool {
        self.draft.discord_id = self.draft.discord_id.trim().into();
        self.draft.api_key = self.draft.api_key.trim().into();
        if let Err(error) = config::validate(&self.draft) {
            self.notice = error.to_string();
            return false;
        }
        self.send(Action::Save(self.draft.clone()));
        true
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.heading("Discord Rich Presence");
        ui.label(&self.discord_status);
        ui.checkbox(
            &mut self.draft.discord,
            "Share what I’m listening to on Discord",
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Application ID");
            ui.add(egui::TextEdit::singleline(&mut self.draft.discord_id).desired_width(220.0));
            ui.hyperlink_to(
                "Discord Developer Portal",
                "https://discord.com/developers/applications",
            );
        });
        ui.checkbox(&mut self.draft.discord_art, "Use auxnote artwork");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Save Discord settings").clicked() {
                self.save();
            }
            if ui.button("Test Discord connection").clicked() {
                if self.draft.discord_id.trim().parse::<u64>().unwrap_or(0) == 0 {
                    self.notice = "Enter your numeric Discord Application ID first".into();
                } else if self.save() {
                    self.send(Action::TestDiscord);
                }
            }
        });

        ui.add_space(12.0);
        ui.heading("Last.fm");
        ui.label(format!(
            "{} · {} queued",
            self.last_fm.user.as_deref().unwrap_or("Signed out"),
            self.last_fm.count
        ));
        if let Some(success) = self.last_fm.success {
            let minutes = lastfm::unix_now().saturating_sub(success) / 60;
            ui.label(format!("Last scrobble sync · {minutes} min ago"));
        }
        if !self.last_fm.message.is_empty() {
            ui.label(&self.last_fm.message);
        }
        ui.checkbox(&mut self.draft.lastfm, "Enable Last.fm scrobbling");
        ui.horizontal_wrapped(|ui| {
            ui.label("API key");
            ui.add(egui::TextEdit::singleline(&mut self.draft.api_key).desired_width(220.0));
            ui.hyperlink_to("Get an API key", "https://www.last.fm/api/account/create");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Shared secret");
            ui.add(
                egui::TextEdit::singleline(&mut self.secret)
                    .desired_width(220.0)
                    .password(true),
            );
        });
        ui.horizontal_wrapped(|ui| {
            let save = ui.button("Save Last.fm settings").clicked();
            let connect = ui.button("Connect Last.fm").clicked();
            if (save || connect) && self.save() {
                if !self.secret.is_empty() {
                    let secret = std::mem::take(&mut self.secret);
                    self.send(Action::Secret(secret));
                }
                if connect {
                    self.send(Action::Authorize);
                }
            }
            if ui
                .add_enabled(
                    self.last_fm.authorizing,
                    egui::Button::new("Finish authorization"),
                )
                .clicked()
            {
                self.send(Action::Complete);
            }
            if ui.button("Disconnect…").clicked() {
                self.confirm_disconnect = true;
            }
            if ui
                .add_enabled(self.last_fm.count > 0, egui::Button::new("Discard queue…"))
                .clicked()
            {
                self.confirm_discard = true;
            }
        });
        if self.confirm_disconnect {
            ui.horizontal_wrapped(|ui| {
                ui.label("Remove the saved Last.fm credentials?");
                if ui.button("Disconnect Last.fm").clicked() {
                    self.confirm_disconnect = false;
                    self.secret.clear();
                    self.send(Action::Disconnect);
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_disconnect = false;
                }
            });
        }
        if self.confirm_discard {
            ui.horizontal_wrapped(|ui| {
                ui.label("Permanently discard pending scrobbles?");
                if ui.button("Discard pending scrobbles").clicked() {
                    self.confirm_discard = false;
                    self.send(Action::DiscardQueue);
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_discard = false;
                }
            });
        }

        ui.add_space(12.0);
        ui.heading("Extra themes");
        ui.label("Installed palettes appear under Appearance → Theme.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Install available palettes").clicked() {
                self.send(Action::InstallAll);
            }
            if ui.button("Refresh palette status").clicked() {
                self.send(Action::RefreshThemes);
            }
        });
        for (index, theme) in themes::CATALOG.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(theme.name).strong());
                ui.label(theme.description);
                match self.themes.get(index).copied() {
                    Some(State::Available) => {
                        if ui.push_id(index, |ui| ui.button("Install")).inner.clicked() {
                            self.send(Action::Install(index));
                        }
                    }
                    Some(State::Installed) => {
                        if ui.push_id(index, |ui| ui.button("Remove")).inner.clicked() {
                            self.send(Action::Remove(index));
                        }
                    }
                    Some(State::Conflict) => {
                        ui.label("Existing palette kept");
                    }
                    None => {}
                }
            });
        }
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
    }
}
