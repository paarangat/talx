//! Settings are one JSON text. Reading lays every stored value over the defaults on its own, so
//! a value that means nothing any more costs itself and nothing else.

use super::{read_kv, write_kv, Result, Store};
use crate::Settings;
use rusqlite::Connection;
use serde_json::Value;

const KEY: &str = "settings";

impl Store {
    /// Settings. Unknown or broken fields fall back to their default one by one.
    pub fn settings(&self) -> Settings {
        read_kv(&self.lock(), KEY).ok().flatten().map(|json| parse(&json)).unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        write(&self.lock(), s)
    }
}

pub fn write(conn: &Connection, s: &Settings) -> Result<()> {
    write_kv(conn, KEY, &serde_json::to_string(s)?)
}

pub fn exist(conn: &Connection) -> Result<bool> {
    Ok(read_kv(conn, KEY)?.is_some())
}

pub fn parse(json: &str) -> Settings {
    let Ok(stored) = serde_json::from_str::<Value>(json) else { return Settings::default() };
    if let Ok(all) = serde_json::from_value::<Settings>(stored.clone()) {
        return sensible(all);
    }
    let Ok(mut good) = serde_json::to_value(Settings::default()) else { return Settings::default() };
    let mut paths = Vec::new();
    leaves(&good, &mut String::new(), &mut paths);
    for path in paths {
        let Some(value) = stored.pointer(&path) else { continue };
        let Some(slot) = good.pointer_mut(&path) else { continue };
        let before = std::mem::replace(slot, value.clone());
        if serde_json::from_value::<Settings>(good.clone()).is_err() {
            if let Some(slot) = good.pointer_mut(&path) {
                *slot = before;
            }
        }
    }
    serde_json::from_value(good).map(sensible).unwrap_or_default()
}

/// JSON pointers of every value that is not itself a group of settings.
fn leaves(value: &Value, at: &mut String, out: &mut Vec<String>) {
    let Value::Object(group) = value else {
        out.push(at.clone());
        return;
    };
    for (name, inner) in group {
        let length = at.len();
        at.push('/');
        at.push_str(name);
        leaves(inner, at, out);
        at.truncate(length);
    }
}

/// Numbers the app divides by or draws with.
fn sensible(mut s: Settings) -> Settings {
    let d = Settings::default();
    let or = |value: f32, low: f32, high: f32, otherwise: f32| {
        if value.is_finite() {
            value.clamp(low, high)
        } else {
            otherwise
        }
    };
    s.appearance.text_scale = or(s.appearance.text_scale, 0.8, 2.0, d.appearance.text_scale);
    s.capture.sound_volume = or(s.capture.sound_volume, 0.0, 1.0, d.capture.sound_volume);
    s.capture.pause_writes_after_ms = s.capture.pause_writes_after_ms.clamp(300, 10_000);
    s.general.typing_wpm = s.general.typing_wpm.clamp(5, 250);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Place, ProviderId, Theme};

    #[test]
    fn one_broken_value_costs_only_itself() {
        let json = r#"{
            "onboardingDone": true, "somethingNew": {"a": 1},
            "general": {"launchAtLogin": true, "showStats": "maybe", "typingWpm": 60, "checkForUpdates": false},
            "appearance": {"theme": "dark", "font": "comicSans", "textScale": 1.15, "motion": "system"},
            "speech": {"place": "cloud", "cloudProvider": "gone", "languages": ["hi", "en"]},
            "writing": {"provider": "anthropic"},
            "output": null, "pill": 7
        }"#;
        let s = parse(json);
        let d = Settings::default();
        assert!(
            s.onboarding_done
                && s.general.launch_at_login
                && s.general.show_stats
                && !s.general.check_for_updates
        );
        assert_eq!(
            (s.general.typing_wpm, s.appearance.theme, s.appearance.font),
            (60, Theme::Dark, d.appearance.font)
        );
        assert_eq!((s.speech.place, s.speech.cloud_provider), (Place::Cloud, d.speech.cloud_provider));
        assert_eq!(s.speech.languages, ["hi", "en"]);
        assert_eq!(s.writing.provider, Some(ProviderId::Anthropic));
        assert_eq!((s.output, s.pill), (d.output, d.pill));
    }

    #[test]
    fn nonsense_becomes_the_defaults() {
        for json in ["", "null", "[]", "{", "42"] {
            assert_eq!(parse(json), Settings::default(), "{json}");
        }
        assert_eq!(parse(r#"{"general":{"typingWpm":0}}"#).general.typing_wpm, 5);
    }
}
