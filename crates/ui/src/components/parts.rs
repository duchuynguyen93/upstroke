//! Small shared parts: icon, switch-stem glyph and text input.
//! Icon and input copied from duchuynguyen93/assay parts.rs (MIT).

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme;

pub type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// SVG icon by name (`icons/<name>.svg` in the app bundle).
pub fn icon(name: &str, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(size)
        .flex_none()
        .text_color(color)
}

/// A switch seen from above: dark housing with the cross stem in the sound's colour.
pub fn stem_glyph(color: Hsla) -> Div {
    let inset = (theme::STEM_BOX - theme::STEM_ARM) / 2.0;
    let mid = (theme::STEM_BOX - theme::STEM_BAR) / 2.0;
    div()
        .relative()
        .size(theme::STEM_BOX)
        .flex_none()
        .rounded(theme::R4)
        .bg(theme::housing())
        .child(
            div()
                .absolute()
                .left(mid)
                .top(inset)
                .w(theme::STEM_BAR)
                .h(theme::STEM_ARM)
                .bg(color),
        )
        .child(
            div()
                .absolute()
                .left(inset)
                .top(mid)
                .w(theme::STEM_ARM)
                .h(theme::STEM_BAR)
                .bg(color),
        )
}

/// Single-line text input.
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
}

impl TextField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Input::new(&self.state).cleanable(true)
    }
}
