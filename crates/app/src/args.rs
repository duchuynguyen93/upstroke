//! Command line: developer flags only, for demos and screenshots.

use crate::settings::ThemePref;
use crate::texts::Lang;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Switch,
    Board,
    Mix,
    Output,
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Switch, Self::Board, Self::Mix, Self::Output];

    fn parse(s: &str) -> Option<Self> {
        match s {
            "switch" => Some(Self::Switch),
            "board" => Some(Self::Board),
            "mix" => Some(Self::Mix),
            "output" => Some(Self::Output),
            _ => None,
        }
    }
}

#[derive(Default, Debug, PartialEq)]
pub struct Args {
    /// No key listener, no sound, fixed numbers, nothing read from or written to the user's files.
    pub demo: bool,
    /// `--no-permission` (demo): show the permission banner.
    pub no_permission: bool,
    /// `--lang vi|en`
    pub lang: Option<Lang>,
    /// `--theme dark|light`
    pub theme: Option<ThemePref>,
    /// `--tab switch|board|mix|output`
    pub tab: Option<Tab>,
    /// `--sound <id>` (demo)
    pub sound: Option<String>,
    /// `--size WxH` (demo)
    pub size: Option<(u32, u32)>,
    /// `--bottom` (demo): scroll the tab to its end.
    pub bottom: bool,
    /// `--modified` (demo): show the selected sound as changed.
    pub modified: bool,
    /// `--dialog save|delete|licences` (demo)
    pub dialog: Option<String>,
    /// `--listening` (demo): show the listen test running.
    pub listening: bool,
    /// `--compare <id>|none` (demo): show a compare with that sound as B, or without B.
    pub compare: Option<String>,
}

pub fn parse(args: impl Iterator<Item = String>) -> Args {
    let mut out = Args::default();
    let mut it = args;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--demo" => out.demo = true,
            "--no-permission" => out.no_permission = true,
            "--bottom" => out.bottom = true,
            "--modified" => out.modified = true,
            "--dialog" => out.dialog = it.next(),
            "--listening" => out.listening = true,
            "--compare" => out.compare = it.next(),
            "--lang" => {
                out.lang = match it.next().as_deref() {
                    Some("vi") => Some(Lang::Vi),
                    Some("en") => Some(Lang::En),
                    _ => None,
                };
            }
            "--theme" => {
                out.theme = match it.next().as_deref() {
                    Some("dark") => Some(ThemePref::Dark),
                    Some("light") => Some(ThemePref::Light),
                    _ => None,
                };
            }
            "--tab" => out.tab = it.next().as_deref().and_then(Tab::parse),
            "--sound" => out.sound = it.next(),
            "--size" => {
                out.size = it.next().and_then(|s| {
                    let (w, h) = s.split_once('x')?;
                    Some((w.parse().ok()?, h.parse().ok()?))
                });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(s: &str) -> Args {
        parse(s.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn flags() {
        let a = parse_str(
            "--demo --lang vi --theme light --tab mix --sound creamy --no-permission --size 900x620",
        );
        assert!(a.demo && a.no_permission);
        assert_eq!(a.lang, Some(Lang::Vi));
        assert_eq!(a.theme, Some(ThemePref::Light));
        assert_eq!(a.tab, Some(Tab::Mix));
        assert_eq!(a.sound.as_deref(), Some("creamy"));
        assert_eq!(a.size, Some((900, 620)));
        let b = parse_str("--demo --listening --compare creamy");
        assert!(b.listening);
        assert_eq!(b.compare.as_deref(), Some("creamy"));
    }

    #[test]
    fn bad_values_are_ignored() {
        let a = parse_str("--lang fr --theme blue --tab x --size big --unknown");
        assert_eq!(a, Args::default());
    }
}
