//! Headless scientific domain contracts shared by Physica crates.
#![forbid(unsafe_code)]

mod error;
mod model;
mod observation;
mod solver;
mod units;

pub use error::{PhysicsError, Result};
pub use model::{
    MechanicalSystem, ModelMetadata, ModelParameter, OdeModel, ParameterSet, ParameterValue,
    StateVariable, validate_state, validate_time,
};
pub use observation::{DataProvenance, Observable, ObservationSample, RunMetadata};
pub use units::Dimension;

pub use solver::{SolverConfig, SolverDiagnostics, SolverMethod};
