//! The shortcuts, and the macOS menu bar. Adapted from duchuynguyen93/assay menus.rs (MIT).

use gpui_kit::component::input::{Copy as CopyText, Cut, Paste, SelectAll};
use gpui_kit::*;

use crate::model::AppModel;
use crate::texts;

actions!(upstroke, [Quit, Minimise, CloseWindow, OpenGuide]);

/// Bind the shortcuts and put up the menu bar.
pub fn init(cx: &mut App) {
    // Quitting runs `on_app_quit`, which writes the settings.
    cx.on_action(|_: &Quit, cx| cx.quit());
    // Deferred: the window is busy while it dispatches the action.
    cx.on_action(|_: &CloseWindow, cx| {
        on_active_window(cx, |window| window.remove_window());
    });
    cx.on_action(|_: &Minimise, cx| {
        on_active_window(cx, |window| window.minimize_window());
    });
    cx.on_action(|_: &OpenGuide, cx| {
        let model = cx.global::<AppModel>().0.clone();
        model.update(cx, |m, cx| m.open_guide(false, cx));
    });
    cx.bind_keys(bindings(cfg!(target_os = "macos")));
    set_menu_bar(cx);
}

fn on_active_window(cx: &mut App, f: impl FnOnce(&mut Window) + 'static) {
    cx.defer(move |cx| {
        if let Some(handle) = cx.active_window()
            && handle.update(cx, |_, window, _| f(window)).is_err()
        {
            log::debug!("the window is already gone");
        }
    });
}

/// `KeyBinding` panics on a keystroke it cannot parse, so a test builds these.
fn bindings(mac: bool) -> Vec<KeyBinding> {
    let [quit, close, minimise] = if mac {
        ["cmd-q", "cmd-w", "cmd-m"]
    } else {
        ["ctrl-q", "ctrl-w", "ctrl-m"]
    };
    vec![
        KeyBinding::new(quit, Quit, None),
        KeyBinding::new(close, CloseWindow, None),
        KeyBinding::new(minimise, Minimise, None),
    ]
}

/// (Re)build the menu bar in the current language. macOS only.
pub fn set_menu_bar(cx: &App) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let t = texts::t();
    cx.set_menus([
        Menu::new(texts::APP_NAME).items([MenuItem::action(t.bar_quit, Quit)]),
        Menu::new(t.bar_edit).items([
            MenuItem::os_action(t.bar_cut, Cut, OsAction::Cut),
            MenuItem::os_action(t.bar_copy, CopyText, OsAction::Copy),
            MenuItem::os_action(t.bar_paste, Paste, OsAction::Paste),
            MenuItem::separator(),
            MenuItem::os_action(t.bar_select_all, SelectAll, OsAction::SelectAll),
        ]),
        Menu::new(t.bar_window).items([
            MenuItem::action(t.bar_minimise, Minimise),
            MenuItem::action(t.bar_close, CloseWindow),
        ]),
        Menu::new(t.bar_help).items([MenuItem::action(t.guide_faq, OpenGuide)]),
    ]);
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_shortcut_parses() {
        for mac in [true, false] {
            assert_eq!(super::bindings(mac).len(), 3);
        }
    }
}
