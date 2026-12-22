//! Save as, rename, delete and licences.

use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{Dialog, DialogButtons, TextField};

use crate::texts;
use crate::view::MainView;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogState {
    SaveAs,
    Rename(u64),
    /// Id and name of the sound.
    Delete(u64, String),
    Licences,
}

/// The licence file without its Markdown heading marks; headings are set apart by weight.
fn licence_lines() -> impl Iterator<Item = Div> {
    texts::LICENCES.lines().map(|line| {
        let title = line.trim_start_matches('#');
        if title.len() < line.len() {
            div().text_role(Role::Section).child(title.trim_start())
        } else if line.is_empty() {
            div().h(theme::S8)
        } else {
            div().child(line)
        }
    })
}

impl MainView {
    pub fn open_dialog(
        &mut self,
        dialog: DialogState,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match dialog {
            DialogState::SaveAs | DialogState::Rename(_) => {
                let name = name.to_owned();
                self.name_input.update(cx, |input, cx| {
                    input.set_value(name, window, cx);
                    input.focus(window, cx);
                });
            }
            DialogState::Delete(..) | DialogState::Licences => {
                self.dialog_focus.focus(window, cx);
            }
        }
        self.dialog = Some(dialog);
        cx.notify();
    }

    pub fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    pub fn confirm_dialog(&mut self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().to_string();
        match self.dialog.clone() {
            // An empty name keeps the dialog open.
            Some(DialogState::SaveAs | DialogState::Rename(_)) if name.trim().is_empty() => return,
            Some(DialogState::SaveAs) => self.model.update(cx, |m, cx| m.save_as(&name, cx)),
            Some(DialogState::Rename(id)) => {
                self.model
                    .update(cx, |m, cx| m.rename_custom(id, &name, cx));
            }
            Some(DialogState::Delete(id, _)) => {
                self.model.update(cx, |m, cx| m.delete_custom(id, cx));
            }
            Some(DialogState::Licences) | None => {}
        }
        self.close_dialog(cx);
    }

    pub fn dialog_layer(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let t = texts::t();
        let state = self.dialog.clone()?;
        let cancel = cx.weak_entity();
        let action = cancel.clone();
        let on_cancel = move |_: &mut Window, cx: &mut App| {
            if cancel.update(cx, |this, cx| this.close_dialog(cx)).is_err() {
                log::debug!("the view is gone");
            }
        };
        let on_action = move |_: &mut Window, cx: &mut App| {
            if action
                .update(cx, |this, cx| this.confirm_dialog(cx))
                .is_err()
            {
                log::debug!("the view is gone");
            }
        };
        let name_field = || {
            div()
                .flex()
                .flex_col()
                .gap(theme::S4)
                .child(div().text_role(Role::Caption).child(t.dlg_name))
                .child(TextField::new(&self.name_input))
        };
        Some(match state {
            DialogState::SaveAs => Dialog::new(
                t.dlg_save_title,
                DialogButtons::new(t.cancel, on_cancel).action(t.dlg_save, on_action),
            )
            .child(name_field()),
            DialogState::Rename(_) => Dialog::new(
                t.dlg_rename_title,
                DialogButtons::new(t.cancel, on_cancel).action(t.rename, on_action),
            )
            .child(name_field()),
            DialogState::Delete(_, name) => Dialog::new(
                t.dlg_delete_title,
                DialogButtons::new(t.cancel, on_cancel)
                    .action(t.delete, on_action)
                    .danger(),
            )
            .focus(&self.dialog_focus)
            .child(
                div()
                    .text_role(Role::Body)
                    .child(SharedString::from(texts::confirm_delete(&name))),
            ),
            DialogState::Licences => {
                Dialog::new(t.licences, DialogButtons::new(t.close, on_cancel))
                    .wide()
                    .focus(&self.dialog_focus)
                    .child(
                        div()
                            .id("licences-text")
                            .h(theme::LICENCES_H)
                            .overflow_y_scroll()
                            .text_role(Role::Caption)
                            .children(licence_lines()),
                    )
            }
        })
    }
}
