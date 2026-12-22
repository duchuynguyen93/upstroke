//! One parameter: label, slider, value; a dot when changed from the sound's own value.
//! Adapted from duchuynguyen93/timbre param_slider.rs (MIT). Double-click the value to reset.

use std::rc::Rc;

use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

type Reset = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ParamSlider {
    id: usize,
    label: SharedString,
    value: SharedString,
    state: Entity<SliderState>,
    accent: Hsla,
    modified: bool,
    reset: Option<(SharedString, Reset)>,
}

impl ParamSlider {
    pub fn new(
        id: usize,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        state: &Entity<SliderState>,
        accent: Hsla,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            value: value.into(),
            state: state.clone(),
            accent,
            modified: false,
            reset: None,
        }
    }

    pub fn modified(mut self, modified: bool) -> Self {
        self.modified = modified;
        self
    }

    /// `hint` is the tooltip of the value; `f` runs on a double-click.
    pub fn on_reset(
        mut self,
        hint: impl Into<SharedString>,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.reset = Some((hint.into(), Rc::new(f)));
        self
    }
}

impl RenderOnce for ParamSlider {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let accent = self.accent;
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme::S8)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme::S6)
                            .child(div().text_role(Role::Body).child(self.label))
                            .when(self.modified, |d| {
                                d.child(div().size(theme::DOT).rounded(theme::R_FULL).bg(accent))
                            }),
                    )
                    .child(
                        div()
                            .id(("value", self.id))
                            .w(theme::VALUE_W)
                            .flex()
                            .justify_end()
                            .text_role(Role::Mono)
                            .when_some(self.reset, |d, (hint, f)| {
                                d.cursor_pointer()
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(hint.clone()).build(window, cx)
                                    })
                                    .on_click(move |ev, window, cx| {
                                        if ev.click_count() >= 2 {
                                            f(window, cx);
                                        }
                                    })
                            })
                            .child(self.value),
                    ),
            )
            .child(
                Slider::new(&self.state)
                    .bg(accent)
                    .text_color(theme::thumb()),
            )
    }
}
