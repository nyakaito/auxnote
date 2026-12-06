use super::{
    Track,
    config::{self, Settings},
    discord,
    lastfm::{self, Api, Queue, Tracker},
    themes,
};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc as async_mpsc, watch};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub track: Option<Track>,
    pub observed: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct Control {
    pub settings: Settings,
    pub proxy: crate::settings::ProxyConfig,
    pub paused: bool,
    pub discord_test: u64,
}

pub enum Action {
    Save(Settings),
    TestDiscord,
    Secret(String),
    Authorize,
    Complete,
    Disconnect,
    Install(usize),
    InstallAll,
    Remove(usize),
    RefreshThemes,
    DiscardQueue,
}

#[derive(Clone, Default)]
pub struct FmStatus {
    pub user: Option<String>,
    pub count: usize,
    pub success: Option<u64>,
    pub message: String,
    pub authorizing: bool,
}

pub enum Event {
    Notice(String),
    LastFm(FmStatus),
    Settings(Settings),
    Themes(Vec<themes::State>, bool),
}

pub struct Workers {
    pub control: watch::Sender<Control>,
    pub playback: watch::Sender<Snapshot>,
    pub discord_status: mpsc::Receiver<String>,
    pub events: mpsc::Receiver<Event>,
    pub actions: async_mpsc::UnboundedSender<Action>,
    runtime: Option<tokio::runtime::Runtime>,
    discord_thread: Option<std::thread::JoinHandle<()>>,
}

impl Workers {
    pub fn new(folder: PathBuf) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (control, controls) = watch::channel(Control::default());
        let (playback, snapshot) = watch::channel(Snapshot::default());
        let (discord_events, discord_status) = mpsc::channel();
        let (send_event, events) = mpsc::channel();
        let (actions, queue) = async_mpsc::unbounded_channel();
        runtime.spawn(lastfm_worker(
            control.clone(),
            controls.clone(),
            snapshot.clone(),
            queue,
            send_event,
            folder,
        ));
        let discord_thread = std::thread::Builder::new()
            .name("auxnote-discord".into())
            .spawn(move || discord::run(controls, snapshot, discord_events))?;
        Ok(Self {
            control,
            playback,
            discord_status,
            events,
            actions,
            runtime: Some(runtime),
            discord_thread: Some(discord_thread),
        })
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.control.send_modify(|c| {
            c.paused = true;
            c.discord_test = u64::MAX;
        });
        if let Some(thread) = self.discord_thread.take() {
            let deadline = Instant::now() + Duration::from_secs(1);
            while !thread.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            if thread.is_finished() {
                let _ = thread.join();
            }
        }
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Session {
    owner: String,
    key: String,
    api_key: String,
}

struct LastFm {
    folder: PathBuf,
    session: Option<Session>,
    pending_token: Option<(String, String)>,
    queue: Queue,
    queue_available: bool,
    tracker: Tracker,
    last_notice: String,
    next_send: Instant,
    attempts: u32,
    now_playing: Option<Track>,
    pending_save: Option<Queue>,
}

impl LastFm {
    fn new(folder: PathBuf) -> Self {
        let session = config::credential("lastfm-session")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok());
        let loaded = config::read(&folder.join("scrobbles.json"));
        let queue_available = loaded.is_ok();
        Self {
            folder,
            session,
            pending_token: None,
            queue: loaded.unwrap_or_default(),
            queue_available,
            tracker: Tracker::default(),
            last_notice: if queue_available {
                String::new()
            } else {
                "Queue file unreadable. Keep a backup before repairing it.".into()
            },
            next_send: Instant::now(),
            attempts: 0,
            now_playing: None,
            pending_save: None,
        }
    }

    fn status(&self) -> Event {
        Event::LastFm(FmStatus {
            user: self.session.as_ref().map(|session| session.owner.clone()),
            count: self.queue.pending.len(),
            success: self.queue.last_success,
            message: self.last_notice.clone(),
            authorizing: self.pending_token.is_some(),
        })
    }

    fn persist(&mut self, queue: Queue) -> Result<()> {
        if !self.queue_available {
            bail!("The queue file could not be loaded");
        }
        config::save(&self.folder.join("scrobbles.json"), &queue)?;
        self.queue = queue;
        Ok(())
    }

    async fn action(&mut self, action: Action, control: &Control) -> Result<String> {
        let settings = &control.settings;
        match action {
            Action::Secret(secret) => {
                if secret.trim().is_empty() {
                    bail!("Enter your Last.fm shared secret");
                }
                config::store("lastfm-secret", Some(secret.trim()))?;
                Ok("Shared secret saved in Windows Credential Manager".into())
            }
            Action::Authorize => {
                if !settings.lastfm || control.paused {
                    bail!("Enable Last.fm before authorizing");
                }
                let (token, url) = Api::new(&settings.api_key, &control.proxy)?.token().await?;
                open::that_detached(url.as_str()).map_err(|_| {
                    anyhow::anyhow!("Could not open the Last.fm authorization page")
                })?;
                self.pending_token = Some((settings.api_key.clone(), token));
                Ok("Approve access in your browser, then click Finish authorization".into())
            }
            Action::Complete => {
                if !settings.lastfm || control.paused {
                    bail!("Enable Last.fm before authorizing");
                }
                let (api_key, token) = self
                    .pending_token
                    .as_ref()
                    .context("Start authorization first")?;
                if *api_key != settings.api_key {
                    bail!("API key changed. Start authorization again");
                }
                let (owner, key) = Api::new(api_key, &control.proxy)?.authorize(token).await?;
                let session = Session {
                    owner,
                    key,
                    api_key: api_key.clone(),
                };
                config::store("lastfm-session", Some(&serde_json::to_string(&session)?))?;
                self.session = Some(session);
                self.pending_token = None;
                self.next_send = Instant::now();
                self.tracker = Tracker::default();
                Ok("Last.fm authorized".into())
            }
            Action::Disconnect => {
                config::store("lastfm-session", None)?;
                self.session = None;
                self.pending_token = None;
                self.now_playing = None;
                self.tracker = Tracker::default();
                config::store("lastfm-secret", None)?;
                Ok("Last.fm credentials removed. Pending scrobbles were retained.".into())
            }
            Action::DiscardQueue => {
                let mut queue = self.pending_save.as_ref().unwrap_or(&self.queue).clone();
                queue.pending.clear();
                self.persist(queue)?;
                self.pending_save = None;
                Ok("Pending scrobbles discarded".into())
            }
            Action::RefreshThemes => Ok("Theme status refreshed".into()),
            Action::Save(_) | Action::TestDiscord => {
                unreachable!("Handled by the integration worker")
            }
            Action::Install(index) | Action::Remove(index) => {
                let folder = self.theme_folder()?;
                let manifest = self.folder.join("installed-themes.json");
                let theme = &themes::CATALOG[index];
                let verb = if matches!(action, Action::Install(_)) {
                    themes::install(theme, &folder, &manifest)?;
                    "Installed"
                } else {
                    themes::remove(theme, &folder, &manifest)?;
                    "Removed"
                };
                Ok(format!("{verb} {}", theme.name))
            }
            Action::InstallAll => {
                let folder = self.theme_folder()?;
                let manifest = self.folder.join("installed-themes.json");
                let mut installed = 0;
                let mut skipped = 0;
                for theme in &themes::CATALOG {
                    if themes::status(theme, &folder, &manifest)? == themes::State::Available {
                        themes::install(theme, &folder, &manifest)?;
                        installed += 1;
                    } else {
                        skipped += 1;
                    }
                }
                Ok(format!("{installed} installed, {skipped} already present"))
            }
        }
    }

    fn theme_folder(&self) -> Result<PathBuf> {
        Ok(self
            .folder
            .parent()
            .context("Missing Auxnote config folder")?
            .join("themes"))
    }

    fn observe(&mut self, snapshot: &Snapshot, control: &Control) -> Result<()> {
        let Some(session) = self.session.as_ref().filter(|s| {
            control.settings.lastfm && !control.paused && s.api_key == control.settings.api_key
        }) else {
            self.tracker = Tracker::default();
            self.now_playing = None;
            return Ok(());
        };
        let Some(time) = snapshot.observed else {
            return Ok(());
        };
        let (new, listen) = self.tracker.observe(
            snapshot.track.as_ref(),
            time,
            lastfm::unix_now(),
            &session.owner,
            config::POLL_SECONDS * 1_000 + 1_500,
        );
        if new {
            self.now_playing = snapshot
                .track
                .clone()
                .filter(|track| !track.artist.trim().is_empty());
        }
        if snapshot.track.as_ref().is_none_or(|track| !track.playing) {
            self.now_playing = None;
        }
        if let Some(listen) = listen {
            let mut queue = self.pending_save.as_ref().unwrap_or(&self.queue).clone();
            if queue.add(listen) {
                if let Err(error) = self.persist(queue) {
                    self.tracker.retry_emit();
                    return Err(error);
                }
                self.pending_save = None;
            }
        }
        Ok(())
    }

    async fn flush(&mut self, control: &Control) -> Result<()> {
        if let Some(queue) = self.pending_save.clone() {
            self.persist(queue)?;
            self.pending_save = None;
        }
        let settings = &control.settings;
        if !settings.lastfm || control.paused || Instant::now() < self.next_send {
            return Ok(());
        }
        let Some(session) = &self.session else {
            return Ok(());
        };
        if session.api_key != settings.api_key {
            bail!("Authorize Last.fm with the currently saved API key");
        }
        let mut batch = Vec::new();
        if self.queue_available {
            batch.extend(
                self.queue
                    .pending
                    .iter()
                    .filter(|listen| listen.owner.eq_ignore_ascii_case(&session.owner))
                    .take(50)
                    .cloned(),
            );
        }
        if batch.is_empty() && self.now_playing.is_none() {
            return Ok(());
        }
        let api = Api::new(&settings.api_key, &control.proxy)?;
        let now_playing = match self.now_playing.take() {
            Some(track) => api
                .now_playing(&session.key, &track)
                .await
                .map_err(|error| {
                    self.now_playing = Some(track);
                    error
                }),
            None => Ok(()),
        };
        let result = if batch.is_empty()
            || now_playing
                .as_ref()
                .is_err_and(lastfm::ApiError::session_invalid)
        {
            now_playing.map(|_| None)
        } else {
            api.submit(&session.key, &batch).await.map(Some)
        };
        match result {
            Ok(codes) => {
                self.attempts = 0;
                self.next_send = Instant::now() + Duration::from_secs(2);
                if let Some(codes) = codes {
                    let mut queue = self.queue.clone();
                    let mut rejected = 0;
                    let mut rate_limited = false;
                    for (listen, code) in batch.into_iter().zip(codes) {
                        if code == 5 {
                            rate_limited = true;
                            continue;
                        }
                        queue.pending.retain(|pending| pending != &listen);
                        queue.recent.push(listen);
                        if code == 0 {
                            queue.last_success = Some(lastfm::unix_now());
                        } else {
                            rejected += 1;
                        }
                    }
                    if queue.recent.len() > 200 {
                        queue.recent.drain(..queue.recent.len() - 200);
                    }
                    self.pending_save = Some(queue.clone());
                    self.persist(queue)?;
                    self.pending_save = None;
                    if rate_limited {
                        self.next_send = Instant::now() + Duration::from_secs(3600);
                        self.last_notice =
                            "Last.fm daily limit reached. Pending entries will retry.".into();
                        return Ok(());
                    }
                    self.last_notice = if rejected == 0 {
                        "Scrobbles synced".into()
                    } else {
                        format!("Last.fm declined {rejected} scrobble(s).")
                    };
                }
            }
            Err(error) => {
                self.attempts += 1;
                self.next_send =
                    Instant::now() + Duration::from_secs((2u64 << self.attempts.min(8)).min(600));
                if error.session_invalid() {
                    self.session = None;
                    config::store("lastfm-session", None)?;
                    bail!("Last.fm session expired. Authorize again to resume syncing.");
                }
                return Err(error.into());
            }
        }
        Ok(())
    }
}

fn publish_themes(state: &LastFm, events: &mpsc::Sender<Event>, reload: bool) {
    let states = state.theme_folder().and_then(|folder| {
        let manifest = state.folder.join("installed-themes.json");
        themes::CATALOG
            .iter()
            .map(|theme| themes::status(theme, &folder, &manifest))
            .collect()
    });
    let _ = events.send(match states {
        Ok(states) => Event::Themes(states, reload),
        Err(error) => Event::Notice(error.to_string()),
    });
}

async fn lastfm_worker(
    control: watch::Sender<Control>,
    mut controls: watch::Receiver<Control>,
    mut playback: watch::Receiver<Snapshot>,
    mut actions: async_mpsc::UnboundedReceiver<Action>,
    events: mpsc::Sender<Event>,
    folder: PathBuf,
) {
    let settings_path = folder.join("settings.json");
    match config::read::<Settings>(&settings_path) {
        Ok(settings) => {
            control.send_modify(|c| c.settings = settings.clone());
            let _ = events.send(Event::Settings(settings));
        }
        Err(error) => {
            let _ = events.send(Event::Notice(error.to_string()));
        }
    }
    let mut state = LastFm::new(folder);
    publish_themes(&state, &events, false);
    let mut timer = tokio::time::interval(Duration::from_secs(config::POLL_SECONDS));
    let _ = events.send(state.status());
    loop {
        tokio::select! {
            value = actions.recv() => {
                let Some(action) = value else { break; };
                if let Action::Save(settings) = action {
                    let result = config::validate(&settings).and_then(|()| config::save(&settings_path, &settings));
                    match result {
                        Ok(()) => {
                            control.send_modify(|c| c.settings = settings.clone());
                            let _ = events.send(Event::Notice("Integration preferences saved".into()));
                        }
                        Err(error) => { let _ = events.send(Event::Notice(error.to_string())); }
                    }
                } else if matches!(action, Action::TestDiscord) {
                    control.send_modify(|c| c.discord_test += 1);
                } else {
                    let settings = controls.borrow().clone();
                    let mutating_theme = matches!(action, Action::Install(_) | Action::InstallAll | Action::Remove(_));
                    let theme = mutating_theme || matches!(action, Action::RefreshThemes);
                    let message = state.action(action, &settings).await.unwrap_or_else(|error| error.to_string());
                    let _ = events.send(Event::Notice(message));
                    if theme { publish_themes(&state, &events, mutating_theme); }
                }
            },
            result = playback.changed() => {
                if result.is_err() { break; }
                let snapshot = playback.borrow_and_update().clone();
                let control = controls.borrow().clone();
                if let Err(error) = state.observe(&snapshot, &control) { state.last_notice = error.to_string(); }
            },
            result = controls.changed() => {
                if result.is_err() { break; }
                if !controls.borrow().settings.lastfm || controls.borrow().paused {
                    state.now_playing = None;
                    state.tracker = Tracker::default();
                }
            },
            _ = timer.tick() => {
                let control = controls.borrow().clone();
                if let Err(error) = state.flush(&control).await { state.last_notice = error.to_string(); }
            },
        }
        let _ = events.send(state.status());
    }
}
