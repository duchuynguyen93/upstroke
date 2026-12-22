//! On/off switch. Adapted from duchuynguyen93/timbre switch.rs (MIT).

use gpui_kit::base::Disableable;
use gpui_kit::component::switch::Switch as InnerSwitch;
use gpui_kit::prelude::*;
use gpui_kit::*;

type ChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    color: Hsla,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, checked: bool, color: Hsla) -> Self {
        Self {
            id: id.into(),
            checked,
            color,
            disabled: false,
            on_change: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut s = InnerSwitch::new(self.id)
            .checked(self.checked)
            .disabled(self.disabled)
            .color(self.color);
        if let Some(f) = self.on_change {
            s = s.on_change(move |v, w, cx| f(*v, w, cx));
        }
        s
    }
}
