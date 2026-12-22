//! Recorded sound packs: Mechvibes folders (config versions 1 and 2), or a folder with `press/`
//! and `release/` files. Files named by a config are only read from inside the pack folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use parking_lot::Mutex;
use serde_json::Value;

use crate::builtin;
use crate::decode::{self, Audio};
use crate::dsp;
use crate::keys::{Key, KeyClass};

mod names;

/// A single audio file bigger than this is refused.
const MAX_FILE: u64 = 64 * 1024 * 1024;
const AUDIO_EXT: [&str; 4] = ["wav", "mp3", "ogg", "flac"];

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("not a sound pack: {0}")]
    NotAPack(String),
    #[error("cannot read {0}: {1}")]
    Io(PathBuf, String),
    #[error("cannot decode {0}: {1}")]
    Decode(PathBuf, String),
}

#[derive(Clone)]
pub(crate) struct RawClip {
    pub samples: Vec<f32>,
    pub rate: u32,
}

#[derive(Clone, Default)]
pub(crate) struct RawTakes {
    pub press: Vec<RawClip>,
    pub release: Vec<RawClip>,
}

/// A decoded pack: every clip cut out and trimmed, still at its own rate.
pub(crate) struct RawPack {
    pub keys: Vec<(Key, RawTakes)>,
    pub classes: [RawTakes; 4],
}

impl RawPack {
    pub fn clips(&self) -> impl Iterator<Item = &RawClip> {
        self.keys
            .iter()
            .map(|(_, t)| t)
            .chain(&self.classes)
            .flat_map(|t| t.press.iter().chain(&t.release))
    }
}

#[derive(Clone, PartialEq)]
enum CacheId {
    Builtin(String),
    Dir(PathBuf, Option<SystemTime>),
}

/// The last pack used, so moving a slider does not decode it again.
static CACHE: Mutex<Option<(CacheId, Arc<RawPack>)>> = Mutex::new(None);

fn cached(
    id: CacheId,
    load: impl FnOnce() -> Result<RawPack, PackError>,
) -> Result<Arc<RawPack>, PackError> {
    if let Some((have, pack)) = &*CACHE.lock()
        && *have == id
    {
        return Ok(Arc::clone(pack));
    }
    let pack = Arc::new(load()?);
    *CACHE.lock() = Some((id, Arc::clone(&pack)));
    Ok(pack)
}

pub(crate) fn load_builtin(id: &str) -> Result<Arc<RawPack>, PackError> {
    cached(CacheId::Builtin(id.to_owned()), || {
        let (config, audio) = builtin::get(id).ok_or_else(|| PackError::NotAPack(id.to_owned()))?;
        let config = Config::parse(config)?;
        config.load(&mut |name| {
            decode::decode(Box::new(std::io::Cursor::new(audio)), Some("ogg"))
                .map_err(|e| PackError::Decode(name.into(), e))
        })
    })
}

pub(crate) fn load_dir(dir: &Path) -> Result<Arc<RawPack>, PackError> {
    let stamp = std::fs::metadata(dir.join("config.json"))
        .or_else(|_| std::fs::metadata(dir))
        .and_then(|m| m.modified())
        .ok();
    cached(CacheId::Dir(dir.to_owned(), stamp), || {
        open(dir)?.load(&mut |name| read_audio(&dir.join(name)))
    })
}

fn read_audio(path: &Path) -> Result<Audio, PackError> {
    let io = |e: std::io::Error| PackError::Io(path.to_owned(), e.to_string());
    let file = File::open(path).map_err(io)?;
    let meta = file.metadata().map_err(io)?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(PackError::Io(path.to_owned(), "not a usable file".into()));
    }
    let ext = path.extension().and_then(|e| e.to_str());
    decode::decode(Box::new(file), ext).map_err(|e| PackError::Decode(path.to_owned(), e))
}

/// Where one clip comes from.
#[derive(Clone, Debug, PartialEq)]
struct Cut {
    file: String,
    /// Start and end in ms; `None` = whole file.
    span: Option<(f64, f64)>,
}

#[derive(Clone, Debug, Default)]
struct Cuts {
    press: Vec<Cut>,
    release: Vec<Cut>,
}

#[derive(Debug, Default)]
struct Config {
    name: String,
    keys: BTreeMap<u16, Cuts>,
    /// For every key without its own entry.
    generic: Cuts,
}

/// A file name from a config: relative, inside the pack, nothing clever.
fn safe_name(name: &str) -> Option<String> {
    let p = Path::new(name.trim_start_matches("./"));
    let plain = !name.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)));
    plain.then(|| p.to_string_lossy().into_owned())
}

/// `GENERIC_R{0-4}.mp3` -> five names.
fn expand(name: &str) -> Vec<String> {
    let parts = name.split_once('{').and_then(|(head, rest)| {
        let (range, tail) = rest.split_once('}')?;
        let (a, b) = range.split_once('-')?;
        let (a, b) = (a.parse::<u32>().ok()?, b.parse::<u32>().ok()?);
        (a <= b && b - a < 32).then(|| {
            (a..=b)
                .map(|n| format!("{head}{n}{tail}"))
                .collect::<Vec<_>>()
        })
    });
    parts.unwrap_or_else(|| vec![name.to_owned()])
}

fn whole_files(value: Option<&Value>) -> Vec<Cut> {
    value
        .and_then(Value::as_str)
        .map(expand)
        .unwrap_or_default()
        .iter()
        .filter_map(|n| safe_name(n))
        .map(|file| Cut { file, span: None })
        .collect()
}

fn pair(v: &Value) -> Option<(f64, f64)> {
    match v.as_array()?.as_slice() {
        [a, b] => Some((a.as_f64()?, b.as_f64()?)),
        _ => None,
    }
}

impl Config {
    fn parse(text: &str) -> Result<Self, PackError> {
        let json: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| PackError::NotAPack(format!("config.json: {e}")))?;
        let mut out = Self {
            name: json
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned(),
            ..Self::default()
        };
        if let Some(defs) = json.get("definitions").or_else(|| json.get("defs")) {
            out.parse_v2(&json, defs);
        } else if let Some(defs) = json.get("defines") {
            out.parse_v1(&json, defs);
        }
        if out.keys.is_empty() && out.generic.press.is_empty() {
            return Err(PackError::NotAPack("no keys defined in config.json".into()));
        }
        Ok(out)
    }

    fn parse_v2(&mut self, json: &Value, defs: &Value) {
        let main = json
            .get("audio_file")
            .and_then(Value::as_str)
            .and_then(safe_name);
        for (name, def) in defs.as_object().into_iter().flatten() {
            let Some(key) = names::from_code(name) else {
                continue;
            };
            let own = def
                .get("audio_file")
                .and_then(Value::as_str)
                .and_then(safe_name);
            let Some(file) = own.or_else(|| main.clone()) else {
                continue;
            };
            let timing = def.get("timing").and_then(Value::as_array);
            let cut = |i: usize| -> Vec<Cut> {
                timing
                    .and_then(|t| pair(t.get(i)?))
                    .map(|span| Cut {
                        file: file.clone(),
                        span: Some(span),
                    })
                    .into_iter()
                    .collect()
            };
            let press = if timing.is_none() {
                vec![Cut {
                    file: file.clone(),
                    span: None,
                }]
            } else {
                cut(0)
            };
            self.keys.insert(
                key.0,
                Cuts {
                    press,
                    release: cut(1),
                },
            );
        }
    }

    fn parse_v1(&mut self, json: &Value, defs: &Value) {
        let single = json.get("key_define_type").and_then(Value::as_str) != Some("multi");
        let main = json
            .get("sound")
            .and_then(Value::as_str)
            .and_then(safe_name);
        if !single {
            self.generic = Cuts {
                press: whole_files(json.get("sound")),
                release: whole_files(json.get("soundup")),
            };
        }
        for (code, def) in defs.as_object().into_iter().flatten() {
            let (code, up) = code
                .strip_suffix("-up")
                .map_or((code.as_str(), false), |c| (c, true));
            let Some(key) = code.parse().ok().and_then(names::from_scancode) else {
                continue;
            };
            // Single-file packs give [start, length].
            let cuts = if let (Some((start, len)), Some(file)) = (pair(def), main.clone()) {
                vec![Cut {
                    file,
                    span: Some((start, start + len)),
                }]
            } else {
                whole_files(Some(def))
            };
            if cuts.is_empty() {
                continue;
            }
            let slot = self.keys.entry(key.0).or_default();
            if up {
                slot.release = cuts;
            } else {
                slot.press = cuts;
            }
        }
        // A key with only one half of its own takes the other from the generic files.
        for slot in self.keys.values_mut() {
            if slot.press.is_empty() {
                slot.press = self.generic.press.clone();
            }
            if slot.release.is_empty() {
                slot.release = self.generic.release.clone();
            }
        }
    }

    /// `press/` + `release/` folder. Special names: SPACE, ENTER, BACKSPACE, SHIFT, TAB; the rest
    /// are interchangeable takes.
    fn from_folders(dir: &Path) -> Result<Self, PackError> {
        let mut out = Self {
            name: folder_name(dir),
            ..Self::default()
        };
        for (sub, down) in [("press", true), ("release", false)] {
            let Ok(entries) = std::fs::read_dir(dir.join(sub)) else {
                continue;
            };
            let mut files: Vec<_> = entries
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| is_audio(n))
                .collect();
            files.sort();
            for n in files {
                let stem = n.rsplit_once('.').map_or(n.as_str(), |(s, _)| s);
                let cut = Cut {
                    file: format!("{sub}/{n}"),
                    span: None,
                };
                let usages = names::special(&stem.to_ascii_uppercase());
                if usages.is_empty() {
                    let g = &mut out.generic;
                    let list = if down { &mut g.press } else { &mut g.release };
                    list.push(cut.clone());
                }
                for u in usages {
                    let slot = out.keys.entry(*u).or_default();
                    let list = if down {
                        &mut slot.press
                    } else {
                        &mut slot.release
                    };
                    list.push(cut.clone());
                }
            }
        }
        if out.generic.press.is_empty() {
            return Err(PackError::NotAPack(
                "no config.json and no sounds in a press folder".into(),
            ));
        }
        for slot in out.keys.values_mut() {
            if slot.press.is_empty() {
                slot.press = out.generic.press.clone();
            }
            if slot.release.is_empty() {
                slot.release = out.generic.release.clone();
            }
        }
        Ok(out)
    }

    fn files(&self) -> BTreeSet<&str> {
        self.keys
            .values()
            .chain(std::iter::once(&self.generic))
            .flat_map(|c| c.press.iter().chain(&c.release))
            .map(|c| c.file.as_str())
            .collect()
    }

    /// Decode every file once, then cut and trim. Missing files only silence their keys.
    fn load(
        &self,
        read: &mut dyn FnMut(&str) -> Result<Audio, PackError>,
    ) -> Result<RawPack, PackError> {
        let mut audio = BTreeMap::new();
        let mut first_error = None;
        for name in self.files() {
            match read(name) {
                Ok(a) => {
                    audio.insert(name.to_owned(), a);
                }
                Err(e) => first_error = first_error.or(Some(e)),
            }
        }
        let clips = |cuts: &[Cut]| -> Vec<RawClip> {
            cuts.iter()
                .filter_map(|c| {
                    let a = audio.get(&c.file)?;
                    let raw = match c.span {
                        Some((start, end)) => a.slice_ms(start, end.min(start + 2000.0)),
                        None => a.slice_ms(0.0, 2000.0),
                    };
                    let samples = dsp::trim_attack(raw, a.rate);
                    (!samples.is_empty()).then_some(RawClip {
                        samples,
                        rate: a.rate,
                    })
                })
                .collect()
        };
        let takes = |c: &Cuts| RawTakes {
            press: clips(&c.press),
            release: clips(&c.release),
        };
        let keys: Vec<_> = self
            .keys
            .iter()
            .map(|(u, c)| (Key(*u), takes(c)))
            .filter(|(_, t)| !t.press.is_empty())
            .collect();
        let classes = fallback(&keys, &takes(&self.generic));
        if classes.iter().all(|c| c.press.is_empty()) {
            return Err(first_error
                .unwrap_or_else(|| PackError::NotAPack("no usable sound in the pack".into())));
        }
        Ok(RawPack { keys, classes })
    }
}

/// Sounds for keys the pack does not know: generic files, else a few keys of the same family.
fn fallback(keys: &[(Key, RawTakes)], generic: &RawTakes) -> [RawTakes; 4] {
    if !generic.press.is_empty() {
        return std::array::from_fn(|_| generic.clone());
    }
    let family = |class: KeyClass| {
        let mut t = RawTakes::default();
        for (_, k) in keys.iter().filter(|(k, _)| k.class() == class).take(4) {
            t.press.extend(k.press.iter().cloned());
            t.release.extend(k.release.iter().cloned());
        }
        t
    };
    let mut out = KeyClass::ALL.map(family);
    let any = out
        .iter()
        .find(|t| !t.press.is_empty())
        .cloned()
        .unwrap_or_default();
    for t in out.iter_mut().filter(|t| t.press.is_empty()) {
        *t = any.clone();
    }
    out
}

fn is_audio(name: &str) -> bool {
    !name.starts_with('.')
        && name
            .rsplit_once('.')
            .is_some_and(|(_, e)| AUDIO_EXT.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .map_or_else(|| "Pack".to_owned(), |n| n.to_string_lossy().into_owned())
}

fn open(dir: &Path) -> Result<Config, PackError> {
    let path = dir.join("config.json");
    if !path.is_file() {
        return Config::from_folders(dir);
    }
    let text =
        std::fs::read_to_string(&path).map_err(|e| PackError::Io(path.clone(), e.to_string()))?;
    let mut config = Config::parse(&text)?;
    if config.name.is_empty() {
        config.name = folder_name(dir);
    }
    Ok(config)
}

/// Name of the pack in `dir`, after checking that it loads.
pub fn inspect(dir: &Path) -> Result<String, PackError> {
    load_dir(dir)?;
    Ok(open(dir)?.name)
}

/// Folder name for a pack: letters, digits, dashes.
fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            s.extend(c.to_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
        if s.len() >= 40 {
            break;
        }
    }
    let s = s.trim_end_matches('-');
    if s.is_empty() { "pack" } else { s }.to_owned()
}

/// Check `src`, copy only the files it uses into a new folder under `library`, return that folder.
pub fn import(src: &Path, library: &Path) -> Result<PathBuf, PackError> {
    let name = inspect(src)?;
    let config = open(src)?;
    let base = slug(&name);
    let mut dir = library.join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = library.join(format!("{base}-{n}"));
        n += 1;
    }
    let done = copy_pack(src, &dir, &config);
    if done.is_err() {
        // The folder was created by this call, so a half copy can go.
        let _ = std::fs::remove_dir_all(&dir);
    }
    done.map(|()| dir)
}

fn copy_pack(src: &Path, dir: &Path, config: &Config) -> Result<(), PackError> {
    let io = |p: &Path, e: std::io::Error| PackError::Io(p.to_owned(), e.to_string());
    std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    if src.join("config.json").is_file() {
        std::fs::copy(src.join("config.json"), dir.join("config.json"))
            .map_err(|e| io(&src.join("config.json"), e))?;
    }
    for file in config.files() {
        let (from, to) = (src.join(file), dir.join(file));
        if !from.is_file() {
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        std::fs::copy(&from, &to).map_err(|e| io(&from, e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
