//! Under the keyboard: state and latency, or the permission banner, then any notes.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_engine::State;
use upstroke_sound::Bank;
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{Banner, Button, Chip, IconButton, Switch, icon};

use crate::catalog;
use crate::compare::{Compare, Side};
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
                .child(SharedString::from(match (l.total_ms(), l.app_ms()) {
                    (None, Some(ms)) => texts::app_delay(ms),
                    (total, _) => texts::key_to_speaker(total),
                }))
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

/// Takes the place of the status strip, at the same height, while comparing.
fn compare_row(m: &Model, compare: &Compare<Arc<Bank>>, model: &Entity<Model>) -> Div {
    let t = texts::t();
    let chip = |side: Side, id: &'static str, letter: &str| {
        let entry = compare
            .slot(side)
            .and_then(|s| catalog::find(&m.settings, &s.selection));
        match entry {
            Some(entry) => {
                let model = model.clone();
                Chip::new(id, texts::compare_side(letter, &entry.name))
                    .filled((compare.active() == side).then(|| theme::stem(&entry.stem)))
                    .on_click(move |_, _, cx| model.update(cx, |m, cx| m.switch_side(side, cx)))
            }
            None => Chip::new(id, t.compare_pick_b),
        }
    };
    let (alternate, end) = (model.clone(), model.clone());
    div()
        .h(theme::STATUS_H)
        .flex()
        .flex_row()
        .items_center()
        .gap(theme::S8)
        .child(chip(Side::A, "side-a", "A"))
        .child(chip(Side::B, "side-b", "B"))
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_role(Role::Caption)
                .child(t.compare_alternate),
        )
        .child(
            Switch::new("alternate", compare.alternate, theme::stem(&m.stem()))
                .on_change(move |on, _, cx| alternate.update(cx, |m, cx| m.set_alternate(on, cx))),
        )
        .child(
            IconButton::new("end-compare", "x", t.compare_end)
                .on_click(move |_, _, cx| end.update(cx, |m, cx| m.end_compare(cx))),
        )
}

impl MainView {
    pub fn status_area(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = texts::t();
        let m = self.model.read(cx);

        let top = if !m.permission {
            let allow = self.model.clone();
            let (text, button) = if cfg!(target_os = "linux") {
                (t.perm_text_linux, t.perm_copy)
            } else {
                (t.perm_text, t.perm_allow)
            };
            Banner::new(text)
                .action(button, move |_, _, cx| {
                    allow.update(cx, |m, cx| m.request_permission(cx));
                })
                .into_any_element()
        } else if m.listen_error.is_some() {
            let restart = self.model.clone();
            Banner::new(t.restart_text)
                .action(t.restart, move |_, _, cx| {
                    restart.update(cx, |m, cx| m.restart(cx));
                })
                .into_any_element()
        } else if let Some(compare) = &m.compare {
            compare_row(m, compare, &self.model).into_any_element()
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
            let guide = self.model.clone();
            notes.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme::S8)
                    .child(note(texts::import_failed(reason), theme::danger()).min_w_0())
                    .child(
                        Button::new("import-guide", t.guide).on_click(move |_, _, cx| {
                            guide.update(cx, |m, cx| m.open_guide(true, cx))
                        }),
                    )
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
