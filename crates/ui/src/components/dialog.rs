//! Dialog: veil and panel, buttons at the bottom right (cancel, then the action). Esc cancels,
//! Enter acts. Adapted from duchuynguyen93/timbre dialog.rs (MIT).

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::button::{Button, ButtonKind};
use crate::theme::{self, Role, StyledExt};

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct DialogButtons {
    cancel_label: SharedString,
    on_cancel: Action,
    action: Option<(SharedString, Action, ButtonKind)>,
}

impl DialogButtons {
    pub fn new(
        cancel_label: impl Into<SharedString>,
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            cancel_label: cancel_label.into(),
            on_cancel: Rc::new(on_cancel),
            action: None,
        }
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(f), ButtonKind::Primary));
        self
    }

    /// The action destroys something.
    pub fn danger(mut self) -> Self {
        if let Some((_, _, kind)) = &mut self.action {
            *kind = ButtonKind::Danger;
        }
        self
    }
}

#[derive(IntoElement)]
pub struct Dialog {
    title: SharedString,
    width: Pixels,
    focus: Option<FocusHandle>,
    buttons: DialogButtons,
    children: Vec<AnyElement>,
}

impl Dialog {
    pub fn new(title: impl Into<SharedString>, buttons: DialogButtons) -> Self {
        Self {
            title: title.into(),
            width: theme::DIALOG_W,
            focus: None,
            buttons,
            children: Vec::new(),
        }
    }

    pub fn wide(mut self) -> Self {
        self.width = theme::DIALOG_W_WIDE;
        self
    }

    /// Catches Esc and Enter when no input has the focus.
    pub fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Dialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let b = self.buttons;
        let cancel_key = Rc::clone(&b.on_cancel);
        let action_key = b.action.as_ref().map(|a| Rc::clone(&a.1));
        let cancel_click = b.on_cancel;
        let panel = div()
            .id("dialog-panel")
            .w(self.width)
            .p(theme::S20)
            .flex()
            .flex_col()
            .gap(theme::S12)
            .rounded(theme::R12)
            .bg(theme::overlay())
            .border_1()
            .border_color(theme::line_strong())
            .shadow(theme::elev_float())
            .when_some(self.focus, |d, f| d.track_focus(&f))
            .on_key_down(move |ev, window, cx| match ev.keystroke.key.as_str() {
                "escape" => cancel_key(window, cx),
                "enter" => {
                    if let Some(f) = &action_key {
                        f(window, cx);
                    }
                }
                _ => {}
            })
            .child(div().text_role(Role::Title).child(self.title))
            .children(self.children)
            .child(
                div()
                    .mt(theme::S8)
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(theme::S8)
                    .child(
                        Button::new("dialog-cancel", b.cancel_label)
                            .on_click(move |_, w, cx| cancel_click(w, cx)),
                    )
                    .when_some(b.action, |d, (label, f, kind)| {
                        d.child(
                            Button::new("dialog-action", label)
                                .kind(kind)
                                .on_click(move |_, w, cx| f(w, cx)),
                        )
                    }),
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::veil().opacity(0.72))
            .child(panel)
    }
}
