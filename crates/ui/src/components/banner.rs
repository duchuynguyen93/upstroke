//! Notice with an icon and up to two actions. Adapted from duchuynguyen93/timbre banner.rs (MIT).

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::button::{Button, ButtonKind};
use super::parts::{Handler, icon};
use crate::theme::{self, Role, StyledExt};

#[derive(IntoElement)]
pub struct Banner {
    text: SharedString,
    actions: Vec<(SharedString, Handler)>,
}

impl Banner {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            actions: Vec::new(),
        }
    }

    /// The first action added is the primary one.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.actions.push((label.into(), Box::new(f)));
        self
    }
}

impl RenderOnce for Banner {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .min_h(theme::BANNER_MIN_H)
            .px(theme::S12)
            .py(theme::S8)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S12)
            .rounded(theme::R8)
            .border_1()
            .border_color(theme::warn())
            .child(icon("triangle-alert", theme::ICON_M, theme::warn()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_role(Role::Body)
                    .child(self.text),
            )
            .children(self.actions.into_iter().enumerate().map(|(i, (label, f))| {
                Button::new(("banner-action", i), label)
                    .kind(if i == 0 {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    })
                    .on_click(f)
            }))
    }
}
