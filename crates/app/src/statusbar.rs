//! Under the keyboard: state and latency, or the permission banner, then any notes.

use std::sync::atomic::Ordering;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_engine::State;
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{Banner, IconButton, icon};

use crate::latency::{self, Warning};
use crate::model::Model;
use crate::texts;
use crate::view::MainView;

/// What the status strip says, with its dot colour.
fn state(m: &Model) -> (&'static str, Hsla) {
    let t = texts::t();
    if matches!(m.status.state, State::Failed(_)) || m.bank_error.is_some() {
        (t.st_error, theme::danger())
    } else if !m.permission {
        (t.st_no_permission, theme::warn())
    } else if !m.settings.enabled {
        (t.st_off, theme::text_disabled())
    } else if m.shared.muted.load(Ordering::Relaxed) {
        (t.st_muted, theme::warn())
    } else {
        match m.status.state {
            State::Sleeping => (t.st_sleeping, theme::text_muted()),
            State::Starting => (t.st_starting, theme::text_muted()),
            State::Running | State::Failed(_) => (t.st_ready, theme::ok()),
        }
    }
}

fn note(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .text_role(Role::Caption)
        .text_color(color)
        .child(text.into())
}

fn status_strip(m: &Model) -> Div {
    let (label, color) = state(m);
    let l = latency::latency(&m.status, &m.facts);
    let detail: SharedString = texts::latency_detail(
        &texts::millis(l.pickup_ms),
        &texts::millis(l.buffer_ms),
        &texts::millis(l.hardware_ms),
        m.status.xruns,
    )
    .into();
    let device = m
        .status
        .device
        .as_ref()
        .map_or_else(String::new, |d| d.name.clone());
    div()
        .h(theme::STATUS_H)
        .flex()
        .flex_row()
        .items_center()
        .gap(theme::S8)
        .child(div().size(theme::DOT).rounded(theme::R_FULL).bg(color))
        .child(div().flex_none().text_role(Role::Body).child(label))
        .child(div().w(theme::S8))
        .child(
            div()
                .id("latency")
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme::S4)
                .text_role(Role::Body)
                .text_color(theme::text_muted())
                .child(SharedString::from(texts::key_to_speaker(l.total_ms())))
                .child(icon("info", theme::ICON_S, theme::text_muted()))
                .tooltip(move |window, cx| Tooltip::new(detail.clone()).build(window, cx)),
        )
        .child(div().flex_1())
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_role(Role::Caption)
                .child(SharedString::from(device)),
        )
}

impl MainView {
    pub fn status_area(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = texts::t();
        let m = self.model.read(cx);

        let top = if !m.permission {
            let allow = self.model.clone();
            Banner::new(t.perm_text)
                .action(t.perm_allow, move |_, _, cx| {
                    allow.update(cx, |m, _| m.request_permission());
                })
                .into_any_element()
        } else if m.listen_error.is_some() {
            let restart = self.model.clone();
            Banner::new(t.restart_text)
                .action(t.restart, move |_, _, cx| {
                    restart.update(cx, |m, cx| m.restart(cx));
                })
                .into_any_element()
        } else {
            status_strip(m).into_any_element()
        };

        let mut notes = Vec::new();
        if let Some(w) = latency::warning(m.facts.transport) {
            let text = match w {
                Warning::Wireless => t.warn_wireless,
                Warning::Virtual => t.warn_virtual,
            };
            notes.push(note(text, theme::warn()).into_any_element());
        }
        if m.secure_note {
            notes.push(note(t.secure_note, theme::text_muted()).into_any_element());
        }
        if let State::Failed(reason) = &m.status.state {
            notes.push(note(reason.clone(), theme::danger()).into_any_element());
        }
        if let Some(reason) = &m.bank_error {
            notes.push(note(texts::sound_failed(reason), theme::danger()).into_any_element());
        }
        if let Some(reason) = &m.import_error {
            let model = self.model.clone();
            notes.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme::S8)
                    .child(note(texts::import_failed(reason), theme::danger()))
                    .child(IconButton::new("dismiss-import", "x", t.dismiss).on_click(
                        move |_, _, cx| model.update(cx, |m, cx| m.dismiss_import_error(cx)),
                    ))
                    .into_any_element(),
            );
        }
        div()
            .flex_none()
            .px(theme::S20)
            .py(theme::S8)
            .flex()
            .flex_col()
            .gap(theme::S4)
            .child(top)
            .children(notes)
    }
}
