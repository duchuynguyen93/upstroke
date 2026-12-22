//! The app's state and everything that outlives the window: settings, engine, key listener, menu
//! bar item. Views only read it and call its methods.

mod listening;
mod sound;
mod system;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use gpui_kit::*;
use upstroke_engine::{Engine, KeySender, OutputDevice, Status};
use upstroke_platform::{Instance, Listener, OutputFacts};
use upstroke_sound::{Bank, Key, Sound, Source};
use upstroke_ui::theme;

use crate::args::{Args, Tab};
use crate::catalog;
use crate::compare::Compare;
use crate::demo;
use crate::listen::{Shared, Typing};
use crate::os::{self, Tray};
use crate::settings::{self, Settings};
use crate::sound_jobs::Coalescer;

/// Handle kept for the life of the app: the model survives the window.
pub struct AppModel(pub Entity<Model>);
impl Global for AppModel {}

const TICK: Duration = Duration::from_millis(200);
const SAVE_DELAY: Duration = Duration::from_millis(400);

pub struct Model {
    pub settings: Settings,
    pub demo: bool,
    pub tab: Tab,
    pub shared: Arc<Shared>,
    /// macOS Input Monitoring is granted.
    pub permission: bool,
    pub listen_error: Option<String>,
    pub bank_error: Option<String>,
    pub import_error: Option<String>,
    pub status: Status,
    pub facts: OutputFacts,
    pub devices: Vec<OutputDevice>,
    pub autostart: bool,
    pub bundled: bool,
    /// A password field has been hiding keys for a while.
    pub secure_note: bool,
    pub(crate) scroll_to_bottom: bool,
    /// `--dialog` of the demo.
    pub(crate) demo_dialog: Option<String>,
    window_size: (f32, f32),
    engine: Option<Engine>,
    typing: Option<Typing>,
    pointer: Option<KeySender>,
    listener: Option<Listener>,
    tray: Option<Tray>,
    pub(crate) instance: Option<Instance>,
    jobs: Coalescer,
    /// Sample rate of the latest bank asked for.
    bank_rate: u32,
    facts_for: Option<String>,
    secure_since: Option<Instant>,
    held: Option<Key>,
    /// The bank in use and the sound it was built from.
    installed: Option<(Sound, Arc<Bank>)>,
    pub compare: Option<Compare<Arc<Bank>>>,
    /// Keys the running listen test holds down; `None` when no test runs.
    listening: Option<Vec<Key>>,
    /// Which run of the listen test is current.
    test_run: u64,
    preview: u64,
    save: u64,
}

impl Model {
    pub fn new(args: &Args, mut settings: Settings, cx: &mut Context<Self>) -> Self {
        let demo = args.demo;
        // A preset or saved sound that no longer exists (edited file, older version).
        if catalog::base_sound(&settings, &settings.selected).is_none() {
            let fallback = Settings::default();
            settings.selected = fallback.selected;
            settings.sound = fallback.sound;
        }
        let shared = Arc::new(Shared::default());
        shared.enabled.store(settings.enabled, Ordering::Relaxed);
        let mut model = Self {
            demo,
            tab: args.tab.unwrap_or(match settings.sound.source {
                Source::Synth(_) => Tab::Switch,
                // Nothing to build on a recording: start where it can be shaped.
                Source::Recorded(_) | Source::Pack(_) => Tab::Mix,
            }),
            shared,
            permission: if demo {
                !args.no_permission
            } else {
                upstroke_platform::can_listen()
            },
            listen_error: None,
            bank_error: None,
            import_error: None,
            status: Status::default(),
            facts: OutputFacts::default(),
            devices: Vec::new(),
            autostart: !demo && os::autostart_enabled(),
            bundled: !demo && os::bundled(),
            secure_note: false,
            scroll_to_bottom: demo && args.bottom,
            demo_dialog: args.dialog.clone().filter(|_| demo),
            window_size: args
                .size
                .filter(|_| demo)
                .map_or((theme::WINDOW_W, theme::WINDOW_H), |(w, h)| {
                    (w as f32, h as f32)
                }),
            engine: None,
            typing: None,
            pointer: None,
            listener: None,
            tray: None,
            instance: None,
            jobs: Coalescer::default(),
            bank_rate: 0,
            facts_for: None,
            secure_since: None,
            held: None,
            installed: None,
            compare: None,
            listening: None,
            test_run: 0,
            preview: 0,
            save: 0,
            settings,
        };
        if demo {
            model.status = demo::status();
            model.facts = demo::facts();
            model.devices = vec![demo::device()];
            model.demo_states(args, cx);
        } else {
            model.start_tray();
            model.start_engine(cx);
            model.start_ticking(cx);
        }
        model
    }

    pub fn window_size(&self) -> (f32, f32) {
        self.window_size
    }

    pub fn window_closed(&mut self) {
        self.stop_listening();
        self.shared.set_watching(false);
        self.held = None;
    }

    /// Write the settings after a short quiet time.
    pub fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        self.save += 1;
        let this_save = self.save;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            // A newer change writes instead.
            if this
                .update(cx, |m, _| {
                    if m.save == this_save {
                        m.save_now();
                    }
                })
                .is_err()
            {
                log::debug!("app is closing; settings were written on quit");
            }
        })
        .detach();
    }

    /// Small file, written where it is called so two writes never overlap.
    pub fn save_now(&mut self) {
        if self.demo {
            return;
        }
        if let Some(path) = settings::settings_path()
            && let Err(e) = self.settings.save(&path)
        {
            log::warn!("could not save settings: {e}");
        }
    }
}
