//! Shared components. Each is a `RenderOnce` taking explicit input; none reads app state.

mod banner;
mod button;
mod chip;
mod dialog;
mod field_row;
mod keyboard;
mod param_slider;
mod parts;
mod segmented;
mod switch;

pub use banner::Banner;
pub use button::{Button, ButtonKind, IconButton};
pub use chip::Chip;
pub use dialog::{Dialog, DialogButtons};
pub use field_row::FieldRow;
pub use keyboard::{Cap, Keyboard};
pub use param_slider::ParamSlider;
pub use parts::{Handler, TextField, icon, stem_glyph};
pub use segmented::Segmented;
pub use switch::Switch;
