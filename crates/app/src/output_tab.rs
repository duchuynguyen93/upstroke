//! The Output tab: volume, device, latency, system options and the about block.

use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{Button, FieldRow, Segmented, Switch, icon};

use crate::dialogs::DialogState;
use crate::knobs::Knob;
use crate::model::Model;
use crate::settings::{IDLE_CHOICES, LangPref, LatencyPref, ThemePref};
use crate::tabs::{selector, two_columns};
use crate::texts;
use crate::view::MainView;

pub fn view(view: &MainView, cx: &mut Context<MainView>) -> AnyElement {
    let left = vec![
        view.slider(Knob::Volume, cx).into_any_element(),
        latency(view, cx),
        idle(view, cx),
        devices(view, cx),
    ];
    let right = vec![toggles(view, cx), appearance(view, cx)];
    div()
        .flex()
        .flex_col()
        .gap(theme::S16)
        .child(two_columns(left, right))
        .child(about(view.model.clone(), cx))
        .into_any_element()
}

fn latency(view: &MainView, cx: &App) -> AnyElement {
    let t = texts::t();
    let current = view.model.read(cx).settings.latency;
    let model = view.model.clone();
    let control = Segmented::new(
        "latency",
        vec![
            t.lat_realtime.into(),
            t.lat_balanced.into(),
            t.lat_saver.into(),
        ],
        LatencyPref::ALL
            .iter()
            .position(|x| *x == current)
            .unwrap_or(0),
    )
    .on_select(move |i, _, cx| {
        model.update(cx, |m, cx| m.set_latency(LatencyPref::ALL[i], cx));
    });
    selector(t.latency_mode, control).into_any_element()
}

fn idle(view: &MainView, cx: &App) -> AnyElement {
    let t = texts::t();
    let current = view.model.read(cx).settings.idle_sleep;
    let model = view.model.clone();
    let control = Segmented::new(
        "idle",
        vec![
            t.idle_15s.into(),
            t.idle_1m.into(),
            t.idle_5m.into(),
            t.idle_never.into(),
        ],
        IDLE_CHOICES.iter().position(|x| *x == current).unwrap_or(1),
    )
    .on_select(move |i, _, cx| {
        model.update(cx, |m, cx| m.set_idle_sleep(IDLE_CHOICES[i], cx));
    });
    selector(t.idle, control)
        .child(div().text_role(Role::Caption).child(t.idle_hint))
        .into_any_element()
}

fn devices(view: &MainView, cx: &App) -> AnyElement {
    let t = texts::t();
    let m = view.model.read(cx);
    let chosen = m.settings.output.clone();
    let mut options = vec![(None, t.device_default.to_owned())];
    options.extend(
        m.devices
            .iter()
            .map(|d| (Some(d.id.clone()), d.name.clone())),
    );
    let accent = theme::stem(&m.stem());
    let rows = options.into_iter().enumerate().map(|(i, (id, name))| {
        let selected = id == chosen;
        let model = view.model.clone();
        div()
            .id(("device", i))
            .h(theme::H28)
            .px(theme::S8)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S8)
            .rounded(theme::R6)
            .cursor_pointer()
            .tab_index(0)
            .hover(|s| s.bg(theme::hover()))
            .when(selected, |d| d.bg(theme::selected()))
            .on_click(move |_, _, cx| {
                let id = id.clone();
                model.update(cx, |m, cx| m.set_output(id, cx));
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_role(Role::Body)
                    .child(SharedString::from(name)),
            )
            .when(selected, |d| d.child(icon("check", theme::ICON_S, accent)))
    });
    selector(t.device, div().flex().flex_col().children(rows)).into_any_element()
}

fn toggle(
    view: &MainView,
    id: &'static str,
    on: bool,
    accent: Hsla,
    set: fn(&mut Model, bool, &mut Context<Model>),
) -> Switch {
    let model = view.model.clone();
    Switch::new(id, on, accent).on_change(move |v, _, cx| model.update(cx, |m, cx| set(m, v, cx)))
}

fn toggles(view: &MainView, cx: &App) -> AnyElement {
    let t = texts::t();
    let m = view.model.read(cx);
    let accent = theme::stem(&m.stem());
    let usable = m.bundled || m.demo;
    let autostart =
        toggle(view, "autostart", m.autostart, accent, Model::set_autostart).disabled(!usable);
    let mut autostart = FieldRow::new(t.autostart, autostart);
    if !usable {
        autostart = autostart.hint(t.autostart_unbundled);
    }
    let quiet = toggle(
        view,
        "quiet-mic",
        m.settings.quiet_on_mic,
        accent,
        Model::set_quiet_on_mic,
    );
    // Only macOS has a Dock.
    let dock = cfg!(target_os = "macos").then(|| {
        let switch = toggle(
            view,
            "hide-dock",
            m.settings.hide_dock,
            accent,
            Model::set_hide_dock,
        );
        FieldRow::new(t.hide_dock, switch)
    });
    div()
        .flex()
        .flex_col()
        .gap(theme::S4)
        .child(FieldRow::new(t.quiet_mic, quiet))
        .child(autostart)
        .children(dock)
        .into_any_element()
}

fn appearance(view: &MainView, cx: &App) -> AnyElement {
    let t = texts::t();
    let settings = &view.model.read(cx).settings;
    let (language, scheme) = (settings.language, settings.theme);
    let model = view.model.clone();
    let languages = Segmented::new(
        "language",
        vec![t.auto.into(), texts::LANG_VI.into(), texts::LANG_EN.into()],
        LangPref::ALL
            .iter()
            .position(|x| *x == language)
            .unwrap_or(0),
    )
    .on_select(move |i, _, cx| {
        model.update(cx, |m, cx| m.set_language(LangPref::ALL[i], cx));
    });
    let model = view.model.clone();
    let themes = Segmented::new(
        "theme",
        vec![t.auto.into(), t.dark.into(), t.light.into()],
        ThemePref::ALL
            .iter()
            .position(|x| *x == scheme)
            .unwrap_or(0),
    )
    .on_select(move |i, window, cx| {
        model.update(cx, |m, cx| m.set_theme(ThemePref::ALL[i], window, cx));
    });
    div()
        .flex()
        .flex_col()
        .gap(theme::S12)
        .child(selector(t.language, languages))
        .child(selector(t.theme, themes))
        .into_any_element()
}

fn about(model: Entity<Model>, cx: &mut Context<MainView>) -> impl IntoElement + use<> {
    let t = texts::t();
    let weak = cx.weak_entity();
    div()
        .pt(theme::S12)
        .border_t_1()
        .border_color(theme::line())
        .flex()
        .flex_row()
        .items_center()
        .gap(theme::S16)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(theme::S2)
                .child(div().text_role(Role::Section).child(t.about))
                .child(
                    div()
                        .text_role(Role::Body)
                        .child(SharedString::from(texts::about_version(env!(
                            "CARGO_PKG_VERSION"
                        )))),
                )
                .child(div().text_role(Role::Caption).child(t.attribution)),
        )
        .child(
            Button::new("guide", t.guide_faq)
                .on_click(move |_, _, cx| model.update(cx, |m, cx| m.open_guide(false, cx))),
        )
        .child(
            Button::new("licences", t.licences).on_click(move |_, window, cx| {
                let opened = weak.update(cx, |this, cx| {
                    this.open_dialog(DialogState::Licences, "", window, cx);
                });
                if opened.is_err() {
                    log::debug!("the view is gone");
                }
            }),
        )
}
