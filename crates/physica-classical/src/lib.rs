//! Classical mechanics models, independent of GUI, rendering, and runtime.
#![forbid(unsafe_code)]

mod frames;
mod gravity;
mod mechanics;
mod oscillator;
mod pendulum;
mod rotation;
mod scene;

pub use frames::{FrameExperiment, FrameModel};
pub use gravity::{GravityExperiment, GravityModel};
pub use mechanics::{MechanicsExperiment, MechanicsModel};
pub use oscillator::{OscillatorModel, OscillatorParameters};
pub use pendulum::{PendulumModel, PendulumParameters};

pub use rotation::{RotationExperiment, RotationModel};

pub use scene::CompiledScene2d;
