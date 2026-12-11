//! Headless scientific domain contracts shared by Physica crates.
#![forbid(unsafe_code)]

mod error;
mod model;
mod observation;
mod scene;
mod scene_dynamics;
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

pub use scene_dynamics::{
    SceneBodyState2d, SceneConstraintKind2d, SceneConstraintRow2d, SceneDynamics2d,
    SceneJacobian2d, SceneJacobianBody2d, SceneMass2d, SceneRowId2d, SceneRowImpulse2d,
    SceneSolverSettings2d, SceneState2d, SceneStepDiagnostics2d, SceneStepResult2d, SceneWrench2d,
};
