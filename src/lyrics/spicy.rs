//! Adapter for the documented Spicy Lyrics developer API.

use super::{Line, Lyrics, LyricsCredit, TimedWord};
use serde_json::Value;

const API: &str = "https://api.spicylyrics.org/v1/lyrics/";

pub(crate) async fn fetch(http: &reqwest::Client, uri: &str) -> Option<Lyrics> {
    let key = option_env!("AUXNOTE_SPICY_LYRICS_CLIENT_KEY")?.trim();
    if !valid_client_key(key) {
        return None;
    }
    let id = uri.strip_prefix("spotify:track:")?;
    if id.len() != 22 || !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    // The release key must explicitly allow native requests without Origin.
    // No Spotify authorization, account identifier or cookies are added.
    let response = http
        .get(format!("{API}{id}"))
        .bearer_auth(key)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body_len = 512 * 1024;
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > body_len {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    decode(&serde_json::from_slice(&bytes).ok()?, id)
}

fn valid_client_key(key: &str) -> bool {
    key.strip_prefix("sl_pk_").is_some_and(|tail| {
        !tail.is_empty()
            && tail
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

fn millis(value: &Value) -> Option<u32> {
    let ms = (value.as_f64()? * 1000.0).round();
    (0.0..=f64::from(u32::MAX))
        .contains(&ms)
        .then_some(ms as u32)
}

fn contributor(value: &Value) -> Option<(String, String)> {
    let name = value["username"].as_str()?.trim();
    let url = reqwest::Url::parse(value["url"].as_str()?).ok()?;
    if name.is_empty()
        || url.scheme() != "https"
        || url.host_str() != Some("spicylyrics.org")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || !url.path().starts_with("/uid/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    Some((name.to_owned(), url.to_string()))
}

fn syllable_line(value: &Value) -> Option<Line> {
    let lead = &value["Lead"];
    let syllables = lead["Syllables"].as_array()?;
    let mut words = Vec::<TimedWord>::new();
    let mut previous_continues = false;
    let mut previous_end = 0;
    for syllable in syllables {
        let part = syllable["Text"].as_str()?;
        let start = millis(&syllable["StartTime"])?;
        let end = millis(&syllable["EndTime"])?;
        if part.trim().is_empty() || start < previous_end || end <= start {
            return None;
        }
        if previous_continues {
            let word = words.last_mut()?;
            word.text.push_str(part);
            word.end_ms = Some(end);
        } else {
            if let Some(word) = words.last_mut() {
                word.text.push(' ');
            }
            words.push(TimedWord {
                at_ms: start,
                end_ms: Some(end),
                text: part.to_owned(),
            });
        }
        previous_continues = syllable["IsPartOfWord"].as_bool().unwrap_or(false);
        previous_end = end;
    }
    let first = words.first()?.at_ms;
    Some(Line {
        at_ms: Some(millis(&lead["StartTime"]).unwrap_or(first).min(first)),
        text: words.iter().map(|word| word.text.as_str()).collect(),
        words,
    })
}

fn decode(payload: &Value, id: &str) -> Option<Lyrics> {
    let body = &payload["Body"];
    if body["id"].as_str()? != id {
        return None;
    }
    let mut credit = LyricsCredit::default();
    credit.source = match body["source"].as_str() {
        Some("spicy_lyrics") => {
            let attribution = &body["UploadAttribution"];
            credit.uploader = Some(contributor(&attribution["Uploader"])?);
            if let Some(maker) = attribution.get("Maker") {
                credit.maker = Some(contributor(maker)?);
            }
            "Spicy Lyrics"
        }
        Some("spotify") => "Spotify",
        Some("apple_music") => "Apple Music",
        _ => "",
    }
    .to_owned();

    let mode = body["Type"].as_str()?;
    let lines = if mode == "Static" {
        &body["Lines"]
    } else {
        &body["Content"]
    };
    let mut decoded = Vec::new();
    for row in lines.as_array()? {
        if mode != "Static" && row["Type"].as_str() != Some("Vocal") {
            continue;
        }
        let line = match mode {
            "Syllable" => syllable_line(row)?,
            "Line" | "Static" => Line {
                text: row["Text"].as_str()?.to_owned(),
                at_ms: if mode == "Line" {
                    Some(millis(&row["StartTime"])?)
                } else {
                    None
                },
                words: Vec::new(),
            },
            _ => return None,
        };
        decoded.push(line);
    }
    if decoded.iter().all(|line| line.text.trim().is_empty()) {
        return None;
    }
    let synced = mode != "Static";
    if synced {
        decoded.sort_by_key(|line| line.at_ms);
    }
    Some(Lyrics {
        lines: decoded,
        synced,
        instrumental: false,
        credit: Some(credit),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn spicy_lyrics_groups_real_timings_and_requires_community_credit() {
        let mut fixture = json!({"Body": {
            "id": "fixture", "Type": "Syllable", "source": "spicy_lyrics",
            "UploadAttribution": {"Uploader": {"username": "Fixture", "url": "https://spicylyrics.org/uid/123"}},
            "Content": [{"Type": "Vocal", "Lead": {"Syllables": [
                {"Text": "Sun", "StartTime": 1.235, "EndTime": 1.5, "IsPartOfWord": true},
                {"Text": "rise", "StartTime": 1.5, "EndTime": 1.75},
                {"Text": "soon", "StartTime": 2.0, "EndTime": 2.25}
            ]}}]
        }});
        let lyrics = decode(&fixture, "fixture").unwrap();
        let line = &lyrics.lines[0];
        assert_eq!(line.text, "Sunrise soon");
        assert_eq!(line.active_word(1_750), None);
        assert_eq!(line.active_word(2_000), Some(1));
        assert_eq!(line.words[0].at_ms, 1_235);
        assert_eq!(lyrics.credit.unwrap().uploader.unwrap().0, "Fixture");
        assert!(decode(&fixture, "a different recording").is_none());
        fixture["Body"]["UploadAttribution"]["Uploader"]["url"] =
            json!("https://example.test/uid/123");
        assert!(decode(&fixture, "fixture").is_none());
    }

    #[test]
    fn spicy_lyrics_preserves_plain_and_line_modes_and_rejects_secret_keys() {
        let mut fixture = json!({"Body": {
            "id": "fixture", "source": "apple_music", "Type": "Line",
            "Content": [{"Type":"Vocal", "Text":"A line", "StartTime":5.0}],
            "Lines": [{"Text":"Plain text"}]
        }});
        let line = decode(&fixture, "fixture").unwrap();
        assert!(line.synced);
        assert_eq!(line.lines[0].at_ms, Some(5_000));
        assert!(line.lines[0].words.is_empty());
        assert_eq!(line.credit.unwrap().source, "Apple Music");
        fixture["Body"]["Type"] = json!("Static");
        let plain = decode(&fixture, "fixture").unwrap();
        assert!(!plain.synced);
        assert_eq!(plain.lines[0].at_ms, None);
        assert!(!valid_client_key("sl_sk_fixture"));
        assert!(valid_client_key("sl_pk_fixture"));
    }
}
