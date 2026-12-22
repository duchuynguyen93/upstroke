//! Settings saved as JSON in `dirs::config_dir()/Upstroke/settings.json`. A missing file means
//! defaults; a broken one is kept aside as `settings.json.bad`.
//! Adapted from duchuynguyen93/assay settings.rs (MIT).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use upstroke_sound::{Sound, presets};

pub const DEFAULT_VOLUME: f32 = 0.6;

/// Language chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LangPref {
    Vi,
    En,
    /// Follow the system locale. Must be last for `serde(other)`.
    #[default]
    #[serde(other)]
    Auto,
}

impl LangPref {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Vi, Self::En];
}

/// Colour mode chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePref {
    Dark,
    Light,
    #[default]
    #[serde(other)]
    Auto,
}

impl ThemePref {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Dark, Self::Light];
}

/// Audio buffer size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LatencyPref {
    Balanced,
    Saver,
    #[default]
    #[serde(other)]
    Realtime,
}

impl LatencyPref {
    pub const ALL: [Self; 3] = [Self::Realtime, Self::Balanced, Self::Saver];

    pub fn frames(self) -> u32 {
        match self {
            Self::Realtime => 32,
            Self::Balanced => 128,
            Self::Saver => 512,
        }
    }
}

/// Seconds without a key before the stream pauses; 0 = never.
pub const IDLE_CHOICES: [u64; 4] = [15, 60, 300, 0];

/// Which entry of the sound list is selected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Selection {
    /// A synthesised preset or a built-in recording.
    Builtin(String),
    Custom(u64),
    /// Folder of an imported pack.
    Pack(PathBuf),
}

impl Default for Selection {
    fn default() -> Self {
        Self::Builtin(presets::DEFAULT_ID.to_owned())
    }
}

/// A sound saved by the user.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub id: u64,
    pub name: String,
    /// Id whose stem colour it wears.
    #[serde(default)]
    pub stem: String,
    pub sound: Sound,
}

/// An imported sound pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub name: String,
    pub dir: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: LangPref,
    pub theme: ThemePref,
    pub enabled: bool,
    pub volume: f32,
    pub selected: Selection,
    /// The sound in use: the selected one, possibly changed.
    pub sound: Sound,
    pub custom: Vec<Custom>,
    pub packs: Vec<Pack>,
    /// cpal device id; `None` follows the system.
    pub output: Option<String>,
    pub latency: LatencyPref,
    pub idle_sleep: u64,
    pub quiet_on_mic: bool,
    pub hide_dock: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: LangPref::default(),
            theme: ThemePref::default(),
            enabled: true,
            volume: DEFAULT_VOLUME,
            selected: Selection::default(),
            sound: presets::by_id(presets::DEFAULT_ID).unwrap_or_default(),
            custom: Vec::new(),
            packs: Vec::new(),
            output: None,
            latency: LatencyPref::default(),
            idle_sleep: 60,
            quiet_on_mic: false,
            hide_dock: false,
        }
    }
}

/// `None` when the OS gives no config folder: then nothing is remembered.
pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Upstroke"))
}

pub fn settings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.json"))
}

impl Settings {
    pub fn load(path: Option<&Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(s) => s.sanitized(),
            Err(e) => {
                log::warn!("settings file is broken, using defaults: {e}");
                if let Err(e) = std::fs::rename(path, path.with_extension("json.bad")) {
                    log::warn!("could not keep the broken settings aside: {e}");
                }
                Self::default()
            }
        }
    }

    fn sanitized(mut self) -> Self {
        self.volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            DEFAULT_VOLUME
        };
        if !IDLE_CHOICES.contains(&self.idle_sleep) {
            self.idle_sleep = 60;
        }
        self.sound = self.sound.sanitized();
        for c in &mut self.custom {
            c.sound = c.sound.clone().sanitized();
        }
        self
    }

    /// Write through a temp file so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let mut s = Settings {
            language: LangPref::Vi,
            volume: 0.25,
            selected: Selection::Custom(3),
            ..Settings::default()
        };
        s.custom.push(Custom {
            id: 3,
            name: "Của tôi".into(),
            stem: "creamy".into(),
            sound: Sound::default(),
        });
        s.packs.push(Pack {
            name: "p".into(),
            dir: "/tmp/p".into(),
        });
        s.save(&path).unwrap();
        assert_eq!(Settings::load(Some(&path)), s);
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load(Some(&path)), Settings::default());
        assert!(!path.exists());
        assert!(dir.path().join("settings.json.bad").exists());
    }

    #[test]
    fn hand_edited_values_are_brought_into_range() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"volume":9,"idle_sleep":7,"latency":"warp"}"#).unwrap();
        let s = Settings::load(Some(&path));
        assert_eq!(s.volume, 1.0);
        assert_eq!(s.idle_sleep, 60);
        assert_eq!(s.latency, LatencyPref::Realtime);
        assert_eq!(Settings::default().volume, 0.6);
    }
}
