//! The drawn keyboard: the layout of the sound crate, lit keys, and clicks.

use gpui_kit::*;
use upstroke_sound::Key;
use upstroke_sound::keys::{LAYOUT, LAYOUT_H, LAYOUT_W};
use upstroke_ui::theme;
use upstroke_ui::{Cap, Keyboard};

use crate::listen;
use crate::view::MainView;

/// The layout is a Mac's; other systems have other names for the same keys.
fn label(mac: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        return mac;
    }
    match mac {
        "cmd" if cfg!(target_os = "linux") => "super",
        "cmd" => "win",
        "opt" => "alt",
        "delete" => "backspace",
        "return" => "enter",
        other => other,
    }
}

impl MainView {
    pub fn keyboard(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let viewport = crate::view::content_size(window);
        let unit = theme::key_unit(
            f32::from(viewport.width),
            f32::from(viewport.height),
            LAYOUT_W,
            LAYOUT_H,
        );
        let caps = LAYOUT
            .iter()
            .map(|shape| Cap {
                id: shape.key.0,
                label: label(shape.label).into(),
                x: shape.x,
                y: shape.y,
                w: shape.w,
                lit: listen::is_lit(&self.lit, shape.key),
            })
            .collect();
        let accent = theme::stem(&self.model.read(cx).stem());
        let (down, up) = (self.model.clone(), self.model.clone());
        Keyboard::new(caps, unit, LAYOUT_W, LAYOUT_H, accent)
            .on_press(move |id, _, cx| down.update(cx, |m, _| m.pointer_down(Key(id))))
            .on_release(move |_, cx| up.update(cx, |m, _| m.pointer_up()))
    }
}
