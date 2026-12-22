//! Top row of the main area: the sound's name, save and reset, and the master switch.

use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{Button, Switch};

use crate::dialogs::DialogState;
use crate::texts;
use crate::view::MainView;

impl MainView {
    pub fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = texts::t();
        let m = self.model.read(cx);
        let entry = m.entry();
        let name = entry.as_ref().map_or_else(String::new, |e| e.name.clone());
        let accent = theme::stem(&m.stem());
        let modified = m.is_modified();
        let enabled = m.settings.enabled;
        let weak = cx.weak_entity();
        let (reset, power) = (self.model.clone(), self.model.clone());
        let (listen, compare) = (self.model.clone(), self.model.clone());
        let listening = m.listening();
        let comparing = m.compare.is_some();
        let playable = m.can_listen_test();
        let (listen_icon, listen_label) = if listening {
            ("square", t.listen_stop)
        } else {
            ("play", t.listen_start)
        };
        div()
            .h(theme::HEADER_H)
            .flex_none()
            .px(theme::S20)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S8)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_role(Role::Title)
                    .child(SharedString::from(name)),
            )
            .when(modified, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_none()
                        .gap(theme::S4)
                        .child(div().size(theme::DOT).rounded(theme::R_FULL).bg(accent))
                        .child(div().text_role(Role::Caption).child(t.modified)),
                )
            })
            .child(div().w(theme::S4))
            .child(
                Button::new("save-as", t.save_as)
                    .disabled(!modified)
                    .on_click(move |_, window, cx| {
                        let opened = weak.update(cx, |this, cx| {
                            this.open_dialog(DialogState::SaveAs, "", window, cx);
                        });
                        if opened.is_err() {
                            log::debug!("the view is gone");
                        }
                    }),
            )
            .child(
                Button::new("reset", t.reset)
                    .disabled(!modified)
                    .on_click(move |_, _, cx| reset.update(cx, |m, cx| m.reset_sound(cx))),
            )
            .child(
                Button::new("listen", listen_label)
                    .icon(listen_icon)
                    .disabled(!listening && !playable)
                    .on_click(move |_, _, cx| listen.update(cx, |m, cx| m.toggle_listening(cx))),
            )
            .child(
                // Also the way out when a banner hides the compare row.
                Button::new("compare", t.compare)
                    .disabled(!comparing && !playable)
                    .on_click(move |_, _, cx| compare.update(cx, |m, cx| m.toggle_compare(cx))),
            )
            .child(self.drag_area("drag-header", cx))
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_role(Role::Caption)
                    .child(if enabled { t.on } else { t.off }),
            )
            .child(
                Switch::new("enabled", enabled, accent)
                    .on_change(move |on, _, cx| power.update(cx, |m, cx| m.set_enabled(on, cx))),
            )
    }
}
