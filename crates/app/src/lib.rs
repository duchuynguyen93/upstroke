//! Upstroke application crate: settings, glue to the engine and platform, and the window.
//! `main.rs` only calls [`run`].

#![recursion_limit = "512"]

mod args;
mod assets;
mod board;
mod catalog;
mod compare;
mod demo;
mod dialogs;
mod header;
mod knobs;
mod latency;
mod listen;
mod listen_test;
mod menus;
mod model;
mod os;
mod output_tab;
mod settings;
mod sidebar;
mod sound_jobs;
mod statusbar;
mod tabs;
mod texts;
mod view;
mod window;

#[cfg(test)]
mod source_check;

use gpui_kit::*;

use crate::model::{AppModel, Model};

/// Entry point called by `main`.
pub fn run() {
    env_logger::init();
    let args = args::parse(std::env::args().skip(1));
    // A demo is only photographed and may run beside the real app.
    let instance = match args.demo {
        true => None,
        false => match upstroke_platform::claim_instance() {
            Some(instance) => Some(instance),
            None => return,
        },
    };
    let mut saved = match &args.demo {
        true => demo::settings(),
        false => settings::Settings::load(settings::settings_path().as_deref()),
    };
    demo::apply_args(&args, &mut saved);
    texts::set_lang(args.lang.unwrap_or_else(|| texts::resolve(saved.language)));

    // Explicit: closing the window keeps the app in the menu bar or notification area.
    let app = gpui_kit::application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::Explicit);
    app.on_reopen(window::open);
    app.run(move |cx| {
        gpui_kit::init(cx);
        assets::load_fonts(cx);
        menus::init(cx);
        view::apply_theme(saved.theme, cx.window_appearance(), cx);
        let model = cx.new(|cx| Model::new(&args, saved, cx));
        model.update(cx, |m, _| m.instance = instance);
        cx.set_global(AppModel(model.clone()));
        let demo = args.demo;
        let closed = model.clone();
        cx.on_window_closed(move |cx, _| {
            if cx.windows().is_empty() {
                closed.update(cx, |m, _| m.window_closed());
                if demo || !closed.read(cx).stays_when_closed() {
                    cx.quit();
                }
            }
        })
        .detach();
        cx.on_app_quit(move |cx| {
            model.update(cx, |m, _| {
                m.stop_listening();
                m.save_now();
            });
            std::future::ready(())
        })
        .detach();
        window::open(cx);
    });
}
