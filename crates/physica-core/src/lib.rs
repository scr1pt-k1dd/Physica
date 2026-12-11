//! Headless scientific domain contracts shared by Physica crates.
#![forbid(unsafe_code)]

mod error;
mod model;
mod observation;
mod scene;
mod solver;
mod units;

pub use error::{PhysicsError, Result};
pub use model::{
    MechanicalSystem, ModelMetadata, ModelParameter, OdeModel, ParameterSet, ParameterValue,
    StateVariable, validate_state, validate_time,
};
pub use observation::{DataProvenance, Observable, ObservationSample, RunMetadata};
pub use scene::{
    Anchor2d, AppliedForce2d, Body2d, BodyKind2d, BodyMotion2d, ContactSettings2d, EntityId,
    Link2d, LinkKind2d, Scene2d,
};
pub use units::Dimension;

pub use solver::{SolverConfig, SolverDiagnostics, SolverMethod};
