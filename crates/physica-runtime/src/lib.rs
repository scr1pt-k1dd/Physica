//! Headless fixed-step run state and worker commands.
#![forbid(unsafe_code)]

mod scene;
mod session;
mod worker;

pub use session::{
    RecordedRun, RunState, SimulationSession, SimulationSnapshot, solver_is_supported,
};
pub use worker::{
    CommandError, RuntimeCommand, RuntimeEvent, RuntimeHandle, spawn_runtime,
    spawn_runtime_with_solver,
};

pub use scene::{
    RecordedSceneRun, SceneCommand, SceneEvent, SceneRuntimeHandle, SceneSession, SceneSnapshot,
    spawn_scene_runtime,
};
