//! Upstroke design system: role-based tokens and shared components.
//!
//! Every colour, text size, radius and spacing lives in [`theme`]; components are `RenderOnce`
//! and take explicit input, never app state.
//! Pattern copied from duchuynguyen93/assay crates/ui (MIT).

pub mod components;
pub mod theme;

pub use components::*;
