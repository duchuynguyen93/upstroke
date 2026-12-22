//! Segmented control (pick one of a few). Adapted from duchuynguyen93/assay segmented.rs (MIT).

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Segmented {
    id: &'static str,
    options: Vec<SharedString>,
    selected: usize,
    on_select: Option<SelectHandler>,
}

impl Segmented {
    pub fn new(id: &'static str, options: Vec<SharedString>, selected: usize) -> Self {
        Self {
            id,
            options,
            selected,
            on_select: None,
        }
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S2)
            .p(theme::S2)
            .rounded(theme::R8)
            .bg(theme::frame())
            .children(self.options.into_iter().enumerate().map(|(i, label)| {
                let sel = i == self.selected;
                let handler = self.on_select.clone();
                div()
                    .id((self.id, i))
                    .flex_1()
                    .h(theme::H24)
                    .px(theme::S4)
                    .border_1()
                    .border_color(theme::frame())
                    .tab_index(0)
                    .focus_visible(|s| s.border_color(theme::text()))
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::R6)
                    .text_role(Role::Body)
                    .cursor_pointer()
                    .when(sel, |d| {
                        d.bg(theme::selected())
                            .border_color(theme::line_strong())
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!sel, |d| {
                        d.text_color(theme::text_muted())
                            .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
                    })
                    .when_some(handler, |d, h| {
                        d.on_click(move |_, window, cx| h(i, window, cx))
                    })
                    .child(label)
            }))
    }
}
