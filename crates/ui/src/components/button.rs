//! Buttons. Adapted from duchuynguyen93/assay button.rs (MIT). Keyboard focus shows a ring.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::parts::{Handler, icon};
use crate::theme::{self, Role, StyledExt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    icon: Option<SharedString>,
    height: Pixels,
    disabled: bool,
    on_click: Option<Handler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: ButtonKind::Secondary,
            icon: None,
            height: theme::H28,
            disabled: false,
            on_click: None,
        }
    }

    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (bg, fg, border) = if self.disabled {
            (theme::panel(), theme::text_disabled(), theme::line())
        } else {
            match self.kind {
                ButtonKind::Primary => (theme::text(), theme::panel(), theme::text()),
                ButtonKind::Secondary => (theme::control(), theme::text(), theme::line_strong()),
                ButtonKind::Danger => (theme::control(), theme::danger(), theme::danger()),
            }
        };
        let solid = self.kind == ButtonKind::Primary;
        let enabled = !self.disabled;
        let mut el = div()
            .id(self.id)
            .h(self.height)
            .px(theme::S12)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(theme::S6)
            .flex_none()
            .rounded(theme::R6)
            .border_1()
            .border_color(border)
            .bg(bg)
            .when(enabled, |d| {
                d.cursor_pointer()
                    .tab_index(0)
                    .focus_visible(|s| s.border_color(theme::text()))
                    .hover(move |s| if solid { s } else { s.bg(theme::hover()) })
                    .active(move |s| if solid { s } else { s.bg(theme::pressed()) })
            });
        if let (Some(handler), true) = (self.on_click, enabled) {
            el = el.on_click(handler);
        }
        el.when_some(self.icon, |d, name| d.child(icon(&name, theme::ICON_S, fg)))
            .child(
                div()
                    .text_role(Role::Body)
                    .text_color(fg)
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .child(self.label),
            )
    }
}

/// Small icon-only button with a tooltip.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    name: SharedString,
    tooltip: SharedString,
    on_click: Option<Handler>,
}

impl IconButton {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        tooltip: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tooltip: tooltip.into(),
            on_click: None,
        }
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tip = self.tooltip;
        let el = div()
            .id(self.id)
            .size(theme::H24)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(theme::R4)
            .cursor_pointer()
            .tab_index(0)
            .hover(|s| s.bg(theme::hover()))
            .active(|s| s.bg(theme::pressed()))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .child(icon(&self.name, theme::ICON_S, theme::text_muted()));
        match self.on_click {
            Some(h) => el.on_click(h),
            None => el,
        }
    }
}
