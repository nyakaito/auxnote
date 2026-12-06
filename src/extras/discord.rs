use super::{
    Track,
    lastfm::unix_now,
    worker::{Control, Snapshot},
};
use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{Activity, ActivityType, Assets, Timestamps},
};
use std::{
    sync::mpsc::Sender,
    time::{Duration, Instant},
};
use tokio::sync::watch;

fn activity(track: &Track, now: u64, art: bool) -> Activity<'static> {
    let details: String = track.title.chars().take(128).collect();
    let mut state = [track.artist.as_str(), track.album.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if !track.playing {
        state = if state.is_empty() {
            "Paused".into()
        } else {
            format!("Paused · {state}")
        };
    }
    let mut activity = Activity::new()
        .activity_type(ActivityType::Listening)
        .details(details);
    if !state.is_empty() {
        activity = activity.state(state.chars().take(128).collect::<String>());
    }
    if track.playing && track.duration > 0 {
        let start = now.saturating_sub(track.position / 1000) as i64;
        activity = activity.timestamps(
            Timestamps::new()
                .start(start)
                .end(start + track.duration.div_ceil(1000) as i64),
        );
    }
    if art {
        activity = activity.assets(Assets::new().large_image("auxnote"));
    }
    activity
}

fn clear(client: &mut Option<DiscordIpcClient>) {
    if let Some(mut client) = client.take() {
        let _ = client.clear_activity();
        let _ = client.close();
    }
}

pub fn run(
    mut control: watch::Receiver<Control>,
    playback: watch::Receiver<Snapshot>,
    status: Sender<String>,
) {
    let mut client = None;
    let mut key = String::new();
    let mut previous: Option<(Track, Instant, bool)> = None;
    let mut failures = 0u32;
    let mut next_retry = Instant::now();
    let mut last_status = String::new();
    let mut last_test = 0;
    let mut report = |message: &str| {
        if last_status != message {
            last_status = message.into();
            let _ = status.send(last_status.clone());
        }
    };
    loop {
        if control.has_changed().is_err() {
            break;
        }
        let current = control.borrow_and_update().clone();
        let enabled = current.settings.discord && !current.paused;
        if current.discord_test == u64::MAX {
            break;
        }
        let test = current.discord_test != last_test;
        last_test = current.discord_test;
        if test {
            next_retry = Instant::now();
            failures = 0;
            clear(&mut client);
            previous = None;
        }
        if current.settings.discord_id != key {
            clear(&mut client);
            previous = None;
            key = current.settings.discord_id.clone();
            failures = 0;
            next_retry = Instant::now();
        }
        let now = Instant::now();
        if key.is_empty() || (!enabled && !test) {
            clear(&mut client);
            previous = None;
            if !test && !enabled && current.discord_test == 0 {
                report(if current.paused { "Paused" } else { "Disabled" });
            }
            next_retry = now;
            failures = 0;
        } else if now >= next_retry {
            if client.is_none() {
                let mut candidate = DiscordIpcClient::new(&key);
                if connect(&mut candidate, &key) {
                    if enabled {
                        client = Some(candidate);
                        report("Connected");
                    } else {
                        let _ = candidate.close();
                        report("Test succeeded");
                    }
                    failures = 0;
                } else {
                    failures += 1;
                    next_retry = now + Duration::from_secs((1u64 << failures.min(6)).min(60));
                    report(if enabled {
                        "Discord unavailable · retrying"
                    } else {
                        "Test failed · open Discord desktop"
                    });
                }
            }
            if let Some(ipc) = &mut client {
                let track = playback.borrow().track.clone();
                let changed = match (&previous, &track) {
                    (None, None) => false,
                    (Some((old, observed, art)), Some(new)) => {
                        let expected = old.position
                            + if old.playing {
                                observed.elapsed().as_millis() as u64
                            } else {
                                0
                            };
                        old.fingerprint() != new.fingerprint()
                            || old.playing != new.playing
                            || expected.min(old.duration).abs_diff(new.position) > 3_000
                            || *art != current.settings.discord_art
                    }
                    _ => true,
                };
                if changed {
                    let result = if let Some(ref track) = track {
                        ipc.set_activity(activity(track, unix_now(), current.settings.discord_art))
                    } else {
                        ipc.clear_activity()
                    };
                    if result.is_ok() {
                        previous = track.map(|track| (track, now, current.settings.discord_art));
                        report("Connected · presence updated");
                    } else {
                        clear(&mut client);
                        previous = None;
                        next_retry = now + Duration::from_secs(2);
                        report("Discord disconnected · retrying");
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(350));
    }
    clear(&mut client);
}

fn connect(client: &mut DiscordIpcClient, key: &str) -> bool {
    let handshake = serde_json::json!({"v": 1, "client_id": key});
    let response = client
        .connect_ipc()
        .and_then(|_| client.send(handshake, 0))
        .and_then(|_| client.recv());
    if matches!(response, Ok((1, ref message)) if message["evt"] == "READY") {
        return true;
    }
    let _ = client.close();
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamps_exist_only_during_playback() {
        let mut track = Track {
            playing: true,
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            position: 5000,
            duration: 90000,
        };
        let playing = serde_json::to_value(activity(&track, 100, true)).unwrap();
        assert_eq!(playing["type"], 2);
        assert_eq!(playing["timestamps"]["start"], 95);
        assert_eq!(playing["assets"]["large_image"], "auxnote");
        track.playing = false;
        let paused = serde_json::to_value(activity(&track, 100, false)).unwrap();
        assert!(paused["timestamps"].is_null());
        assert_eq!(paused["state"], "Paused · Artist · Album");
    }
}
