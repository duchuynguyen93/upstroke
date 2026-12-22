//! A choice that carries a long name: it shrinks and truncates (a hint does not). Filled with a colour when it is
//! the one in use; without a click handler it is a hint.

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::parts::Handler;
use crate::theme::{self, Role, StyledExt};

#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    fill: Option<Hsla>,
    on_click: Option<Handler>,
}

impl Chip {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            fill: None,
            on_click: None,
        }
    }

    pub fn filled(mut self, color: Option<Hsla>) -> Self {
        self.fill = color;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let hint = self.on_click.is_none();
        let (bg, fg, border) = match self.fill {
            Some(color) => (color, theme::panel(), color),
            None if hint => (theme::panel(), theme::text_muted(), theme::line()),
            None => (theme::control(), theme::text(), theme::line_strong()),
        };
        let filled = self.fill.is_some();
        let el = div()
            .id(self.id)
            .h(theme::H28)
            .px(theme::S12)
            .min_w_0()
            // A hint is read whole; the names beside it give way.
            .when(hint, |d| d.flex_none())
            .flex()
            .items_center()
            .rounded(theme::R6)
            .border_1()
            .border_color(border)
            .bg(bg)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_role(Role::Body)
                    .text_color(fg)
                    .when(filled, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(self.label),
            );
        match self.on_click {
            Some(handler) => el
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|s| s.border_color(theme::text()))
                .when(!filled, |d| d.hover(|s| s.bg(theme::hover())))
                .on_click(handler),
            None => el,
        }
    }
}
