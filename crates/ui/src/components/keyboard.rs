//! The drawn keyboard: caps with a top face that sink and take the accent while pressed.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

/// One key, in key units from the top left.
#[derive(Clone, Debug)]
pub struct Cap {
    pub id: u16,
    pub label: SharedString,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub lit: bool,
}

type Press = Rc<dyn Fn(u16, &mut Window, &mut App)>;
type Release = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Keyboard {
    caps: Vec<Cap>,
    unit: f32,
    cols: f32,
    rows: f32,
    accent: Hsla,
    on_press: Option<Press>,
    on_release: Option<Release>,
}

impl Keyboard {
    pub fn new(caps: Vec<Cap>, unit: f32, cols: f32, rows: f32, accent: Hsla) -> Self {
        Self {
            caps,
            unit,
            cols,
            rows,
            accent,
            on_press: None,
            on_release: None,
        }
    }

    pub fn on_press(mut self, f: impl Fn(u16, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Called when the mouse button goes up anywhere; may be called several times per release.
    pub fn on_release(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_release = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Keyboard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (unit, accent) = (self.unit, self.accent);
        let (press, release) = (self.on_press, self.on_release);
        let caps = self.caps.into_iter().map(|cap| {
            let width = unit * cap.w - theme::CAP_GAP;
            let height = unit - theme::CAP_GAP;
            let sink = if cap.lit { theme::CAP_SINK } else { 0.0 };
            let (side, face, legend) = if cap.lit {
                (accent.opacity(0.55), accent, theme::panel())
            } else {
                (theme::cap_side(), theme::cap_top(), theme::text_muted())
            };
            let (down, up, up_out) = (press.clone(), release.clone(), release.clone());
            let id = cap.id;
            div()
                .id(("cap", usize::from(id)))
                .absolute()
                .left(px(unit * cap.x + theme::CAP_GAP / 2.0))
                .top(px(unit * cap.y + theme::CAP_GAP / 2.0 + sink))
                .w(px(width))
                .h(px(height - sink))
                .rounded(theme::R6)
                .bg(side)
                .border_b_2()
                .border_color(theme::cap_shade())
                .cursor_pointer()
                .when_some(down, |d, f| {
                    d.on_mouse_down(MouseButton::Left, move |_, w, cx| f(id, w, cx))
                })
                .when_some(up, |d, f| {
                    d.on_mouse_up(MouseButton::Left, move |_, w, cx| f(w, cx))
                })
                .when_some(up_out, |d, f| {
                    d.on_mouse_up_out(MouseButton::Left, move |_, w, cx| f(w, cx))
                })
                .child(
                    div()
                        .absolute()
                        .left(px(theme::CAP_SIDE))
                        .top(px(theme::CAP_SIDE_TOP))
                        .w(px(width - 2.0 * theme::CAP_SIDE))
                        .h(px(height - theme::CAP_SIDE_TOP - theme::CAP_SIDE_BOTTOM))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::R4)
                        .bg(face)
                        .text_role(Role::Legend)
                        .text_color(legend)
                        .child(cap.label),
                )
        });
        div()
            .flex_none()
            .p(px(theme::CASE_PAD))
            .rounded(theme::R12)
            .bg(theme::case())
            .child(
                div()
                    .relative()
                    .w(px(unit * self.cols))
                    .h(px(unit * self.rows))
                    .children(caps),
            )
    }
}
