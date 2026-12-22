//! Everything about how a key sounds, with no operating-system or GUI dependency.

pub mod keys;
pub mod mixer;
pub mod pack;
pub mod params;
pub mod presets;
pub mod synth;

pub use keys::{Key, KeyClass, KeyShape, LAYOUT};
pub use mixer::Mixer;
pub use params::{CapMaterial, Mix, PlateMaterial, Sound, Source, SwitchKind, Timbre};
pub use synth::{Bank, Clip};
