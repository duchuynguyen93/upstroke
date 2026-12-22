//! Opening the one window, or bringing it forward.

use gpui_kit::*;
use upstroke_ui::theme;

use crate::model::AppModel;
use crate::texts;
use crate::view::MainView;

pub fn open(cx: &mut App) {
    if let Some(existing) = cx.windows().first().copied() {
        if existing
            .update(cx, |_, window, _| window.activate_window())
            .is_err()
        {
            log::debug!("the window is busy; it is already in front");
        }
        cx.activate(true);
        return;
    }
    let model = cx.global::<AppModel>().0.clone();
    let (w, h) = model.read(cx).window_size();
    let want = size(px(w), px(h));
    let min = size(px(theme::WINDOW_MIN_W), px(theme::WINDOW_MIN_H));
    let mac = cfg!(target_os = "macos");
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, want, cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(texts::APP_NAME.into()),
            appears_transparent: mac,
            traffic_light_position: mac.then(|| point(theme::TRAFFIC_X, theme::TRAFFIC_Y)),
        }),
        window_min_size: Some(min),
        // Ties the window to the desktop file, for its name and icon.
        app_id: cfg!(target_os = "linux").then(|| "com.akitostudio.upstroke".to_owned()),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| MainView::new(model, window, cx))
    });
    if let Err(e) = opened {
        log::error!("could not open the window: {e}");
    }
    cx.activate(true);
}
