//! The window: view state only (sliders, dialog, lit keys). Everything else lives in the model.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::{TITLE_BAR_HEIGHT, TitleBar, window_paddings};
use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_ui::theme::{self, Scheme};

use crate::demo;
use crate::dialogs::DialogState;
use crate::knobs::{self, Knob};
use crate::listen::Lights;
use crate::model::Model;
use crate::settings::ThemePref;

/// Lit keys are read at 60 Hz while the window is visible.
const LIGHT_POLL: Duration = Duration::from_millis(16);

pub fn apply_theme(pref: ThemePref, system: WindowAppearance, cx: &mut App) {
    let scheme = match pref {
        ThemePref::Dark => Scheme::Dark,
        ThemePref::Light => Scheme::Light,
        ThemePref::Auto => match system {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Scheme::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Scheme::Dark,
        },
    };
    theme::apply(cx, scheme);
}

pub struct MainView {
    pub model: Entity<Model>,
    pub sliders: Vec<(Knob, Entity<SliderState>)>,
    pub dialog: Option<DialogState>,
    pub name_input: Entity<InputState>,
    pub dialog_focus: FocusHandle,
    pub lit: Lights,
    pub list_scroll: ScrollHandle,
    pub tab_scroll: ScrollHandle,
    pub drag_armed: bool,
    light_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| InputState::new(window, cx));
        let mut subs = vec![
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.sync_sliders(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&name_input, window, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.confirm_dialog(cx);
                }
            }),
        ];

        let mut sliders = Vec::new();
        let (sound, volume) = {
            let m = model.read(cx);
            (m.settings.sound.clone(), m.settings.volume)
        };
        for knob in knobs::all() {
            let (min, max, step) = knob.range();
            let value = knob.get(&sound, volume).unwrap_or_else(|| min.max(0.0));
            let state = cx.new(|_| {
                SliderState::new()
                    .step(step)
                    .min(min)
                    .max(max)
                    .default_value(value)
            });
            subs.push(cx.subscribe(&state, move |this, _, ev: &SliderEvent, cx| {
                if let SliderEvent::Change(v) = ev {
                    let value = v.end();
                    this.model.update(cx, |m, cx| m.set_knob(knob, value, cx));
                }
            }));
            sliders.push((knob, state));
        }

        let weak = cx.weak_entity();
        subs.push(window.observe_window_visibility(move |_, window, cx| {
            if weak
                .update(cx, |this, cx| this.watch_keys(window, cx))
                .is_err()
            {
                log::debug!("the view is gone");
            }
        }));
        let weak = cx.weak_entity();
        subs.push(window.observe_window_appearance(move |window, cx| {
            let appearance = window.appearance();
            let applied = weak.update(cx, |this, cx| {
                let pref = this.model.read(cx).settings.theme;
                apply_theme(pref, appearance, cx);
                cx.notify();
            });
            if applied.is_err() {
                log::debug!("the view is gone");
            }
        }));
        let pref = model.read(cx).settings.theme;
        apply_theme(pref, window.appearance(), cx);

        let mut view = Self {
            model,
            sliders,
            dialog: None,
            name_input,
            dialog_focus: cx.focus_handle(),
            lit: [0; 4],
            list_scroll: ScrollHandle::new(),
            tab_scroll: ScrollHandle::new(),
            drag_armed: false,
            light_task: None,
            _subs: subs,
        };
        view.watch_keys(window, cx);
        // The list can only be scrolled once it has been laid out.
        cx.on_next_frame(window, |_, window, cx| {
            cx.on_next_frame(window, |this, _, cx| {
                this.show_selected(cx);
                cx.notify();
            });
            cx.notify();
        });
        view.open_demo_dialog(window, cx);
        view.model.update(cx, |m, cx| m.devices_changed(cx));
        view
    }

    fn sync_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let m = self.model.read(cx);
        let (sound, volume) = (m.settings.sound.clone(), m.settings.volume);
        for (knob, state) in &self.sliders {
            if let Some(v) = knob.get(&sound, volume)
                && (state.read(cx).value().end() - v).abs() > f32::EPSILON
            {
                state.update(cx, |s, cx| s.set_value(v, window, cx));
            }
        }
    }

    /// `--dialog save|delete|licences`.
    fn open_demo_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = match self.model.read(cx).demo_dialog.as_deref() {
            Some("save") => DialogState::SaveAs,
            Some("licences") => DialogState::Licences,
            Some("delete") => {
                let first = self.model.read(cx).settings.custom.first();
                match first {
                    Some(c) => DialogState::Delete(c.id, c.name.clone()),
                    None => return,
                }
            }
            _ => return,
        };
        self.open_dialog(dialog, "", window, cx);
    }

    /// Follow the lit keys while the window can be seen, and only then.
    fn watch_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (shared, demo) = {
            let m = self.model.read(cx);
            (Arc::clone(&m.shared), m.demo)
        };
        log::debug!("window visible: {}", window.is_visible());
        // A demo window is photographed, possibly while behind others.
        let visible = demo || window.is_visible();
        shared.set_watching(visible);
        if demo {
            for key in demo::LIT {
                shared.light(key, true);
            }
            self.lit = shared.lights();
        }
        if !visible || demo {
            self.light_task = None;
            if !visible {
                self.lit = [0; 4];
            }
            cx.notify();
            return;
        }
        self.light_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LIGHT_POLL).await;
                let lit = shared.lights();
                let updated = this.update(cx, |this, cx| {
                    if this.lit != lit {
                        this.lit = lit;
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        }));
    }

    /// Empty title-bar area that moves the window (and zooms it on a double click).
    pub fn drag_area(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .h_full()
            .flex_1()
            .when(cfg!(target_os = "macos"), |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, window, _| {
                        if ev.click_count >= 2 {
                            window.titlebar_double_click();
                        } else {
                            this.drag_armed = true;
                        }
                    }),
                )
                .on_mouse_move(cx.listener(|this, _, window, _| {
                    if std::mem::take(&mut this.drag_armed) {
                        window.start_window_move();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, _| this.drag_armed = false),
                )
            })
    }
}

/// GNOME on Wayland leaves the title bar and its buttons to the program. gpui-component's root
/// already draws the border, the shadow and the resize edges.
fn own_title_bar(window: &Window) -> bool {
    cfg!(target_os = "linux") && matches!(window.window_decorations(), Decorations::Client { .. })
}

/// The window without a frame and title bar of its own.
pub(crate) fn content_size(window: &Window) -> Size<Pixels> {
    let mut size = window.viewport_size();
    if own_title_bar(window) {
        let frame = window_paddings(window);
        size.width -= frame.left + frame.right;
        size.height -= frame.top + frame.bottom + TITLE_BAR_HEIGHT;
    }
    size
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.model.read(cx).scroll_to_bottom {
            self.tab_scroll.scroll_to_bottom();
        }
        let sidebar = self.sidebar(cx);
        let header = self.header(cx);
        let keyboard = self.keyboard(window, cx);
        let status = self.status_area(cx);
        let tabs = self.tabs(cx);
        let panel = self.tab_panel(cx);
        let dialog = self.dialog_layer(cx);
        let content = div()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme::panel())
            .text_color(theme::text())
            .font_family(theme::FONT)
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .justify_center()
                            .px(theme::S20)
                            .child(keyboard),
                    )
                    .child(status)
                    .child(div().flex_none().px(theme::S20).pb(theme::S8).child(tabs))
                    .child(panel),
            )
            .children(dialog);
        if !own_title_bar(window) {
            return content.into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                TitleBar::new()
                    .bg(theme::frame())
                    .border_color(theme::line())
                    .child(crate::texts::APP_NAME),
            )
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }
}
