use super::{Track, config};
use anyhow::{Context, Result, bail};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Fields = BTreeMap<String, String>;

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn signature(fields: &Fields, secret: &str) -> String {
    let mut input = String::new();
    for (name, value) in fields {
        if matches!(name.as_str(), "format" | "callback" | "api_sig") {
            continue;
        }
        input.push_str(name);
        input.push_str(value);
    }
    input.push_str(secret);
    format!("{:x}", Md5::digest(input))
}

#[derive(thiserror::Error, Debug)]
pub enum ApiError {
    #[error("Last.fm returned error {0}")]
    Code(u64),
    #[error("Last.fm network request failed")]
    Network,
    #[error("Last.fm returned HTTP {0}")]
    Http(u16),
    #[error("Last.fm returned an unexpected response")]
    Response,
}
impl ApiError {
    pub fn session_invalid(&self) -> bool {
        matches!(self, Self::Code(9))
    }
}

pub struct Api {
    client: reqwest::Client,
    key: String,
    secret: String,
}
impl Api {
    pub fn new(key: &str, proxy: &crate::settings::ProxyConfig) -> Result<Self> {
        if key.trim().is_empty() {
            bail!("Enter your Last.fm API key");
        }
        let secret = config::credential("lastfm-secret")?
            .context("Save your Last.fm shared secret first")?;
        Ok(Self {
            client: crate::http::build_collection_client(proxy).map_err(anyhow::Error::msg)?,
            key: key.to_owned(),
            secret,
        })
    }

    async fn call(&self, method: &str, mut fields: Fields, write: bool) -> Result<Value, ApiError> {
        fields.insert("method".into(), method.into());
        fields.insert("api_key".into(), self.key.clone());
        fields.insert("api_sig".into(), signature(&fields, &self.secret));
        fields.insert("format".into(), "json".into());
        let endpoint = "https://ws.audioscrobbler.com/2.0/";
        let request = if write {
            self.client.post(endpoint).form(&fields)
        } else {
            self.client.get(endpoint).query(&fields)
        };
        let response = request
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .map_err(|_| ApiError::Network)?;
        let status = response.status();
        let body = response.json::<Value>().await;
        if let Ok(value) = &body
            && let Some(code) = value["error"].as_u64()
        {
            return Err(ApiError::Code(code));
        }
        if !status.is_success() {
            return Err(ApiError::Http(status.as_u16()));
        }
        body.map_err(|_| ApiError::Response)
    }

    pub async fn token(&self) -> Result<(String, reqwest::Url)> {
        let response = self.call("auth.getToken", Fields::new(), false).await?;
        let token = required(&response["token"])?;
        let mut url = reqwest::Url::parse("https://www.last.fm/api/auth/")?;
        url.query_pairs_mut()
            .append_pair("api_key", &self.key)
            .append_pair("token", &token);
        Ok((token, url))
    }

    pub async fn authorize(&self, token: &str) -> Result<(String, String)> {
        let response = self
            .call(
                "auth.getSession",
                Fields::from([("token".into(), token.into())]),
                false,
            )
            .await?;
        session_response(&response)
    }

    pub async fn now_playing(&self, key: &str, track: &Track) -> Result<(), ApiError> {
        let mut fields = metadata(&track.title, &track.artist, &track.album, track.duration);
        fields.insert("sk".into(), key.into());
        let response = self.call("track.updateNowPlaying", fields, true).await?;
        if response.get("nowplaying").is_none() {
            return Err(ApiError::Response);
        }
        Ok(())
    }

    pub async fn submit(&self, key: &str, batch: &[Listen]) -> Result<Vec<u64>, ApiError> {
        let mut fields = Fields::from([("sk".into(), key.into())]);
        for (i, listen) in batch.iter().enumerate() {
            for (name, value) in metadata(
                &listen.title,
                &listen.artist,
                &listen.album,
                listen.duration,
            ) {
                fields.insert(format!("{name}[{i}]"), value);
            }
            fields.insert(format!("timestamp[{i}]"), listen.started.to_string());
        }
        let response = self.call("track.scrobble", fields, true).await?;
        batch_response(&response, batch.len())
    }
}

fn batch_response(response: &Value, size: usize) -> Result<Vec<u64>, ApiError> {
    let rows = &response["scrobbles"]["scrobble"];
    let rows = match rows {
        Value::Array(values) => values.iter().collect::<Vec<_>>(),
        Value::Object(_) => vec![rows],
        _ => return Err(ApiError::Response),
    };
    if rows.len() != size {
        return Err(ApiError::Response);
    }
    rows.into_iter()
        .map(|row| {
            let code = &row["ignoredMessage"]["code"];
            code.as_u64()
                .or_else(|| code.as_str()?.parse().ok())
                .ok_or(ApiError::Response)
        })
        .collect()
}

fn required(value: &Value) -> Result<String> {
    Ok(value
        .as_str()
        .filter(|s| !s.is_empty())
        .context("Last.fm response omitted a required field")?
        .into())
}

fn session_response(response: &Value) -> Result<(String, String)> {
    let session = &response["session"];
    Ok((required(&session["name"])?, required(&session["key"])?))
}

fn metadata(title: &str, artist: &str, album: &str, duration: u64) -> Fields {
    let mut fields = Fields::from([
        ("track".into(), title.into()),
        ("artist".into(), artist.into()),
    ]);
    if !album.is_empty() {
        fields.insert("album".into(), album.into());
    }
    if duration >= 1000 {
        fields.insert("duration".into(), (duration / 1000).to_string());
    }
    fields
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Listen {
    pub owner: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: u64,
    pub started: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    pub pending: Vec<Listen>,
    pub recent: Vec<Listen>,
    pub last_success: Option<u64>,
}

impl Queue {
    pub fn add(&mut self, listen: Listen) -> bool {
        let same_play = |other: &Listen| {
            other.owner.eq_ignore_ascii_case(&listen.owner)
                && other.title.eq_ignore_ascii_case(&listen.title)
                && other.artist.eq_ignore_ascii_case(&listen.artist)
                && other.album.eq_ignore_ascii_case(&listen.album)
                && other.duration == listen.duration
                && other.started.abs_diff(listen.started) <= 8
        };
        if self.pending.iter().chain(&self.recent).any(same_play) {
            return false;
        }
        self.pending.push(listen);
        true
    }
}

#[derive(Default)]
pub struct Tracker {
    current: Option<(Track, Instant)>,
    played: u64,
    started: Option<u64>,
    emitted: bool,
}

impl Tracker {
    pub fn observe(
        &mut self,
        track: Option<&Track>,
        time: Instant,
        wall: u64,
        owner: &str,
        max_gap: u64,
    ) -> (bool, Option<Listen>) {
        let Some(track) = track else {
            *self = Self::default();
            return (false, None);
        };
        let mut new_play = false;
        match &self.current {
            Some((prior, previous))
                if prior.fingerprint() == track.fingerprint()
                    && !(prior.playing
                        && track.playing
                        && prior.position.saturating_add(5_000) >= prior.duration
                        && track.position < 3_000
                        && prior.position > track.position + 3_000) =>
            {
                let elapsed = time.saturating_duration_since(*previous).as_millis() as u64;
                let advancement = track.position.saturating_sub(prior.position);
                if prior.playing
                    && track.playing
                    && elapsed <= max_gap
                    && advancement <= elapsed + 700
                {
                    self.played += elapsed.min(advancement);
                }
            }
            _ => {
                self.played = 0;
                self.started = None;
                self.emitted = false;
            }
        }
        if track.playing && self.started.is_none() {
            self.started = Some(wall.saturating_sub(track.position / 1000));
            new_play = true;
        }
        self.current = Some((track.clone(), time));
        if self.emitted
            || track.duration <= 30_000
            || self.played < (track.duration / 2).min(240_000)
            || track.artist.trim().is_empty()
            || owner.is_empty()
        {
            return (new_play, None);
        }
        let Some(started) = self.started else {
            return (new_play, None);
        };
        self.emitted = true;
        (
            new_play,
            Some(Listen {
                owner: owner.to_owned(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration: track.duration,
                started,
            }),
        )
    }

    pub fn retry_emit(&mut self) {
        self.emitted = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs_sorted_fields_and_ignores_response_format() {
        let fields = Fields::from([
            ("track".into(), "Example".into()),
            ("api_key".into(), "key".into()),
            ("format".into(), "json".into()),
        ]);
        assert_eq!(
            signature(&fields, "secret"),
            format!("{:x}", Md5::digest("api_keykeytrackExamplesecret"))
        );
    }

    #[test]
    fn checks_auth_and_scrobble_fixtures() {
        assert_eq!(
            session_response(&serde_json::json!({"session":{"name":"listener","key":"fixture"}}))
                .unwrap(),
            ("listener".into(), "fixture".into())
        );
        assert!(session_response(&serde_json::json!({"error":14})).is_err());
        assert_eq!(batch_response(&serde_json::json!({"scrobbles":{"scrobble":[{"ignoredMessage":{"code":"0"}},{"ignoredMessage":{"code":3}}]}}),2).unwrap(), [0,3]);
        assert!(batch_response(&serde_json::json!({}), 1).is_err());
    }

    #[test]
    fn counts_listening_and_persists_unique_queue_entries() {
        let mut tracker = Tracker::default();
        let now = Instant::now();
        let mut track = Track {
            playing: true,
            title: "Song".into(),
            artist: "Artist".into(),
            album: "".into(),
            position: 0,
            duration: 40_000,
        };
        assert!(tracker.observe(Some(&track), now, 100, "user", 3_000).0);
        track.position = 19_000;
        assert!(
            tracker
                .observe(
                    Some(&track),
                    now + Duration::from_secs(2),
                    102,
                    "user",
                    3_000
                )
                .1
                .is_none()
        );
        track.playing = false;
        tracker.observe(
            Some(&track),
            now + Duration::from_secs(4),
            104,
            "user",
            3_000,
        );
        track.playing = true;
        tracker.observe(
            Some(&track),
            now + Duration::from_secs(6),
            106,
            "user",
            3_000,
        );
        let mut listen = None;
        for i in 1..=10 {
            track.position = 19_000 + i * 2_000;
            listen = tracker
                .observe(
                    Some(&track),
                    now + Duration::from_secs(6 + i * 2),
                    106 + i * 2,
                    "user",
                    3_000,
                )
                .1;
        }
        let listen = listen.unwrap();
        assert_eq!(listen.started, 100);
        let mut queue = Queue::default();
        assert!(queue.add(listen.clone()));
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("queue.json");
        config::save(&path, &queue).unwrap();
        let mut queue: Queue = config::read(&path).unwrap();
        assert!(!queue.add(listen));
    }
}
