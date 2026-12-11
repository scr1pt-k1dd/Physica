use std::sync::Arc;

use physica_core::{
    DataProvenance, ModelMetadata, ObservationSample, OdeModel, ParameterSet, PhysicsError, Result,
    RunMetadata, validate_state,
};
use physica_core::{SolverConfig, SolverDiagnostics, SolverMethod};
use physica_integrators::{
    AdaptiveConfig, AdaptiveRk45, Leapfrog, Rk4, SemiImplicitEuler, Stepper, VelocityVerlet,
};

const MAX_IN_MEMORY_OBSERVATIONS: usize = 100_000;
const MAX_OBSERVABLES_PER_SAMPLE: usize = 256;
const MAX_OBSERVATION_TEXT_BYTES: usize = 16 * 1024;
const MAX_RETAINED_BYTES: usize = 64 * 1024 * 1024;
const MAX_STATE_VARIABLES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RunState {
    Paused,
    Running,
    Completed,
    Failed,
}

#[derive(Clone, Debug)]
pub struct SimulationSnapshot {
    /// Changes whenever a run is reset or reconfigured, even if UI skips t=0.
    pub generation: u64,
    pub revision: u64,
    pub time_s: f64,
    pub state: Arc<[f64]>,
    pub model_metadata: Arc<ModelMetadata>,
    pub parameters: Arc<ParameterSet>,
    /// Latest observation only; intermediate snapshots may be coalesced by UI.
    pub latest_sample: Option<Arc<ObservationSample>>,
    pub observation_count: usize,
    pub run_state: RunState,
    pub status: Option<String>,
    pub metadata: RunMetadata,
    pub max_steps: Option<u64>,
    pub solver_diagnostics: SolverDiagnostics,
}

/// A consistent copy of retained scientific output at a worker command boundary.
/// It includes every accepted observation; presentation coalescing is irrelevant.
#[derive(Clone, Debug)]
pub struct RecordedRun {
    pub generation: u64,
    pub metadata: RunMetadata,
    pub parameters: ParameterSet,
    pub samples: Vec<ObservationSample>,
}

pub struct SimulationSession {
    model: Box<dyn OdeModel>,
    stepper: Box<dyn Stepper>,
    solver: SolverConfig,
    solver_diagnostics: SolverDiagnostics,
    state: Arc<[f64]>,
    time_s: f64,
    initial_time_s: f64,
    dt_s: f64,
    step_index: u64,
    revision: u64,
    generation: u64,
    max_steps: Option<u64>,
    run_state: RunState,
    status: Option<String>,
    observations: Vec<ObservationSample>,
    latest_observation: Option<Arc<ObservationSample>>,
    metadata: RunMetadata,
    model_metadata: Arc<ModelMetadata>,
    parameters: Arc<ParameterSet>,
    retained_bytes: usize,
}

impl SimulationSession {
    pub fn new(model: Box<dyn OdeModel>, dt_s: f64, max_steps: Option<u64>) -> Result<Self> {
        Self::new_with_solver(model, dt_s, max_steps, SolverConfig::default())
    }

    pub fn new_with_solver(
        model: Box<dyn OdeModel>,
        dt_s: f64,
        max_steps: Option<u64>,
        solver: SolverConfig,
    ) -> Result<Self> {
        let stepper = make_stepper(&*model, &solver)?;
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return Err(PhysicsError::InvalidTime(
                "fixed step must be finite and positive".into(),
            ));
        }
        if max_steps == Some(0) {
            return Err(PhysicsError::InvalidTime(
                "step limit must be positive".into(),
            ));
        }
        if model.metadata().state.len() > MAX_STATE_VARIABLES {
            return Err(PhysicsError::InvalidState(
                "state exceeds 4096-variable limit".into(),
            ));
        }
        model.metadata().validate_parameters(model.parameters())?;
        let state = model.initial_state()?;
        validate_state(model.metadata().state.len(), &state)?;
        let model_metadata = Arc::new(model.metadata().clone());
        let parameters = Arc::new(model.parameters().clone());
        let metadata = RunMetadata {
            model_id: model.metadata().id.clone(),
            model_version: model.metadata().version,
            solver_id: stepper.id().into(),
            solver_config: solver.clone(),
            solver_version: stepper.version().into(),
            dt_s,
            build_version: env!("CARGO_PKG_VERSION").into(),
            provenance: DataProvenance::Simulated,
        };
        let mut session = Self {
            model,
            stepper,
            solver,
            solver_diagnostics: SolverDiagnostics::default(),
            state: Arc::from(state),
            time_s: 0.0,
            initial_time_s: 0.0,
            dt_s,
            step_index: 0,
            revision: 0,
            generation: 0,
            max_steps,
            run_state: RunState::Paused,
            status: None,
            observations: Vec::new(),
            latest_observation: None,
            metadata,
            model_metadata,
            parameters,
            retained_bytes: 0,
        };
        let sample = session.make_observation(session.time_s, &session.state)?;
        session.push_observation(sample)?;
        Ok(session)
    }

    pub fn state(&self) -> RunState {
        self.run_state
    }
    pub fn time_s(&self) -> f64 {
        self.time_s
    }
    pub fn step_index(&self) -> u64 {
        self.step_index
    }
    pub fn dt_s(&self) -> f64 {
        self.dt_s
    }
    pub fn observations(&self) -> &[ObservationSample] {
        &self.observations
    }

    pub fn recorded_run(&self) -> RecordedRun {
        RecordedRun {
            generation: self.generation,
            metadata: self.metadata.clone(),
            parameters: (*self.parameters).clone(),
            samples: self.observations.clone(),
        }
    }

    pub fn fail(&mut self, message: impl Into<String>) {
        self.run_state = RunState::Failed;
        self.status = Some(message.into());
    }

    pub fn start(&mut self) -> Result<()> {
        if matches!(self.run_state, RunState::Completed | RunState::Failed) {
            return Err(PhysicsError::Model(
                "reset a completed or failed run before starting".into(),
            ));
        }
        self.run_state = RunState::Running;
        self.status = None;
        Ok(())
    }

    pub fn pause(&mut self) {
        if self.run_state == RunState::Running {
            self.run_state = RunState::Paused;
        }
    }

    pub fn step_once(&mut self) -> Result<()> {
        if self.run_state == RunState::Completed || self.run_state == RunState::Failed {
            return Err(PhysicsError::Model(
                "cannot step a completed or failed run; reset it first".into(),
            ));
        }
        self.advance_one()
    }

    pub fn reset(&mut self) -> Result<()> {
        let state = self.model.initial_state()?;
        validate_state(self.model.metadata().state.len(), &state)?;
        let sample = self.make_observation(self.initial_time_s, &state)?;
        self.state = Arc::from(state);
        self.time_s = self.initial_time_s;
        self.step_index = 0;
        self.revision = self.revision.saturating_add(1);
        self.generation = self.generation.saturating_add(1);
        self.run_state = RunState::Paused;
        self.status = None;
        self.solver_diagnostics = SolverDiagnostics::default();
        self.observations.clear();
        self.retained_bytes = 0;
        self.push_observation(sample)
    }

    pub fn update_parameters(&mut self, parameters: physica_core::ParameterSet) -> Result<()> {
        let new_model = self.model.with_parameters(parameters)?;
        if new_model.metadata() != self.model.metadata() {
            return Err(PhysicsError::Model(
                "parameter updates must preserve the model schema".into(),
            ));
        }
        make_stepper(&*new_model, &self.solver)?;
        new_model
            .metadata()
            .validate_parameters(new_model.parameters())?;
        let state = new_model.initial_state()?;
        validate_state(new_model.metadata().state.len(), &state)?;
        let sample = new_model.observe(self.initial_time_s, &state)?;
        let sample = validate_observation(self.initial_time_s, sample)?;
        let sample = Arc::new(sample);
        self.parameters = Arc::new(new_model.parameters().clone());
        self.model_metadata = Arc::new(new_model.metadata().clone());
        self.model = new_model;
        self.state = Arc::from(state);
        self.time_s = self.initial_time_s;
        self.step_index = 0;
        self.revision = self.revision.saturating_add(1);
        self.generation = self.generation.saturating_add(1);
        self.run_state = RunState::Paused;
        self.status = None;
        self.solver_diagnostics = SolverDiagnostics::default();
        self.observations.clear();
        self.retained_bytes = observation_bytes(&sample);
        self.latest_observation = Some(Arc::clone(&sample));
        self.observations.push((*sample).clone());
        Ok(())
    }

    pub fn configure(
        &mut self,
        parameters: ParameterSet,
        dt_s: f64,
        max_steps: Option<u64>,
    ) -> Result<()> {
        self.configure_with_solver(parameters, dt_s, max_steps, self.solver.clone())
    }

    /// Build and validate a complete candidate before replacing the active run.
    pub fn configure_with_solver(
        &mut self,
        parameters: ParameterSet,
        dt_s: f64,
        max_steps: Option<u64>,
        solver: SolverConfig,
    ) -> Result<()> {
        let model = self.model.with_parameters(parameters)?;
        if model.metadata() != self.model.metadata() {
            return Err(PhysicsError::Model(
                "configuration must preserve the model schema".into(),
            ));
        }
        let mut candidate = Self::new_with_solver(model, dt_s, max_steps, solver)?;
        candidate.generation = self.generation.saturating_add(1);
        candidate.revision = self.revision.saturating_add(1);
        *self = candidate;
        Ok(())
    }

    pub fn snapshot(&self) -> SimulationSnapshot {
        SimulationSnapshot {
            generation: self.generation,
            revision: self.revision,
            time_s: self.time_s,
            state: Arc::clone(&self.state),
            model_metadata: Arc::clone(&self.model_metadata),
            parameters: Arc::clone(&self.parameters),
            latest_sample: self.latest_observation.clone(),
            observation_count: self.observations.len(),
            run_state: self.run_state,
            status: self.status.clone(),
            metadata: self.metadata.clone(),
            max_steps: self.max_steps,
            solver_diagnostics: self.solver_diagnostics.clone(),
        }
    }

    fn advance_one(&mut self) -> Result<()> {
        if self.observations.len() >= MAX_IN_MEMORY_OBSERVATIONS {
            let error = PhysicsError::Model(format!(
                "in-memory scientific output limit ({MAX_IN_MEMORY_OBSERVATIONS} samples) reached; export or reset before continuing"
            ));
            self.fail(error.to_string());
            return Err(error);
        }
        if self.max_steps.is_some_and(|max| self.step_index >= max) {
            self.run_state = RunState::Completed;
            return Ok(());
        }
        // Derive time from the integer tick, never accumulated additions.
        let next_index = self
            .step_index
            .checked_add(1)
            .ok_or_else(|| PhysicsError::InvalidTime("step counter exhausted".into()))?;
        let start_time = self.initial_time_s + self.step_index as f64 * self.dt_s;
        let next_time = self.initial_time_s + next_index as f64 * self.dt_s;
        if !next_time.is_finite() || next_time <= start_time {
            return Err(PhysicsError::InvalidTime(
                "step does not advance finite representable simulation time".into(),
            ));
        }
        let (result, diagnostics) = if self.solver.method == SolverMethod::AdaptiveRk45 {
            let adaptive = adaptive_stepper(&self.solver)?;
            let result = adaptive.advance_with_diagnostics(
                &*self.model,
                start_time,
                &self.state,
                next_time - start_time,
            )?;
            let diagnostics = SolverDiagnostics {
                derivative_evaluations: result.step.diagnostics.derivative_evaluations,
                accepted_substeps: result.diagnostics.accepted_substeps,
                rejected_substeps: result.diagnostics.rejected_substeps,
                scaled_local_error: Some(result.diagnostics.max_scaled_error),
            };
            (result.step, diagnostics)
        } else {
            let result = self.stepper.advance(
                &*self.model,
                start_time,
                &self.state,
                next_time - start_time,
            )?;
            let diagnostics = SolverDiagnostics {
                derivative_evaluations: result.diagnostics.derivative_evaluations,
                accepted_substeps: 1,
                ..Default::default()
            };
            (result, diagnostics)
        };
        let sample = self.make_observation(next_time, &result.state)?;
        self.check_observation_budget(&sample)?;
        self.solver_diagnostics = diagnostics;
        self.state = Arc::from(result.state);
        self.step_index = next_index;
        self.time_s = next_time;
        self.revision = self.revision.saturating_add(1);
        self.push_observation(sample)?;
        if self.max_steps.is_some_and(|max| self.step_index >= max) {
            self.run_state = RunState::Completed;
        }
        Ok(())
    }

    fn make_observation(&self, time_s: f64, state: &[f64]) -> Result<ObservationSample> {
        let values = self.model.observe(time_s, state)?;
        validate_observation(time_s, values)
    }

    fn push_observation(&mut self, sample: ObservationSample) -> Result<()> {
        self.check_observation_budget(&sample)?;
        self.retained_bytes += observation_bytes(&sample);
        self.latest_observation = Some(Arc::new(sample.clone()));
        self.observations.push(sample);
        Ok(())
    }

    fn check_observation_budget(&self, sample: &ObservationSample) -> Result<()> {
        if self.observations.len() >= MAX_IN_MEMORY_OBSERVATIONS {
            return Err(PhysicsError::Model(format!(
                "in-memory scientific output limit ({MAX_IN_MEMORY_OBSERVATIONS} samples) reached"
            )));
        }
        if self
            .retained_bytes
            .saturating_add(observation_bytes(sample))
            > MAX_RETAINED_BYTES
        {
            return Err(PhysicsError::Model(
                "scientific output reached the 64 MiB retained-data budget; export and reset"
                    .into(),
            ));
        }
        Ok(())
    }
}

/// A method is applicable only when the model explicitly declares its layout.
pub fn solver_is_supported(model: &dyn OdeModel, method: SolverMethod) -> bool {
    match method {
        SolverMethod::Rk4 | SolverMethod::AdaptiveRk45 => true,
        SolverMethod::SemiImplicitEuler => model.mechanical_system().is_some_and(|system| {
            system.degrees_of_freedom > 0
                && system.degrees_of_freedom.checked_mul(2) == Some(model.metadata().state.len())
        }),
        SolverMethod::VelocityVerlet | SolverMethod::Leapfrog => {
            model.mechanical_system().is_some_and(|system| {
                system.velocity_independent
                    && system.degrees_of_freedom > 0
                    && system.degrees_of_freedom.checked_mul(2)
                        == Some(model.metadata().state.len())
            })
        }
    }
}

fn adaptive_stepper(solver: &SolverConfig) -> Result<AdaptiveRk45> {
    AdaptiveRk45::new(AdaptiveConfig {
        rtol: solver.relative_tolerance,
        atol: solver.absolute_tolerance,
        component_atol: solver.component_tolerances.clone(),
        ..Default::default()
    })
}

fn make_stepper(model: &dyn OdeModel, solver: &SolverConfig) -> Result<Box<dyn Stepper>> {
    solver.validate(model.metadata().state.len())?;
    if !solver_is_supported(model, solver.method) {
        return Err(PhysicsError::Model(format!(
            "{} is not applicable to {} with these parameters",
            solver.method.label(),
            model.metadata().title
        )));
    }
    Ok(match solver.method {
        SolverMethod::Rk4 => Box::new(Rk4),
        SolverMethod::SemiImplicitEuler => Box::new(SemiImplicitEuler),
        SolverMethod::VelocityVerlet => Box::new(VelocityVerlet),
        SolverMethod::Leapfrog => Box::new(Leapfrog),
        SolverMethod::AdaptiveRk45 => Box::new(adaptive_stepper(solver)?),
    })
}

fn validate_observation(
    time_s: f64,
    values: Vec<physica_core::Observable>,
) -> Result<ObservationSample> {
    if !time_s.is_finite() {
        return Err(PhysicsError::InvalidTime(
            "observation time is non-finite".into(),
        ));
    }
    if values.len() > MAX_OBSERVABLES_PER_SAMPLE {
        return Err(PhysicsError::Model(format!(
            "model emitted more than {MAX_OBSERVABLES_PER_SAMPLE} observables in one sample"
        )));
    }
    let mut text_bytes = 0usize;
    let mut ids = std::collections::BTreeSet::new();
    for value in &values {
        if !ids.insert(&value.id) {
            return Err(PhysicsError::InvalidState(
                "duplicate observation ID".into(),
            ));
        }
        text_bytes = text_bytes
            .saturating_add(value.id.len())
            .saturating_add(value.label.len())
            .saturating_add(value.unit.len());
        if !value.value_si.is_finite() || value.id.is_empty() || value.unit.is_empty() {
            return Err(PhysicsError::InvalidState(
                "model returned invalid observation metadata".into(),
            ));
        }
    }
    if text_bytes > MAX_OBSERVATION_TEXT_BYTES {
        return Err(PhysicsError::Model(
            "observation metadata exceeds memory limit".into(),
        ));
    }
    let sample = ObservationSample {
        time_s,
        values,
        provenance: DataProvenance::Simulated,
    };
    if observation_bytes(&sample) > MAX_RETAINED_BYTES {
        return Err(PhysicsError::Model(
            "initial observation exceeds the 64 MiB retained-data budget".into(),
        ));
    }
    Ok(sample)
}

fn observation_bytes(sample: &ObservationSample) -> usize {
    std::mem::size_of::<ObservationSample>()
        + sample.values.capacity() * std::mem::size_of::<physica_core::Observable>()
        + sample
            .values
            .iter()
            .map(|v| v.id.capacity() + v.label.capacity() + v.unit.capacity())
            .sum::<usize>()
}

#[cfg(test)]
mod tests {
    use approx::assert_abs_diff_eq;
    use physica_classical::{PendulumModel, PendulumParameters};

    use super::{RunState, SimulationSession};

    #[test]
    fn paused_single_step_advances_exactly_one_fixed_tick() {
        let model = PendulumModel::new(PendulumParameters::default()).expect("model");
        let mut session = SimulationSession::new(Box::new(model), 0.01, None).expect("session");
        assert_eq!(session.state(), RunState::Paused);
        session.step_once().expect("one step");
        assert_eq!(session.step_index(), 1);
        assert_abs_diff_eq!(session.time_s(), 0.01, epsilon = 1e-15);
        assert_eq!(session.snapshot().observation_count, 2);
    }

    #[test]
    fn run_completes_at_declared_step_limit() {
        let model = PendulumModel::new(PendulumParameters::default()).expect("model");
        let mut session = SimulationSession::new(Box::new(model), 0.01, Some(2)).expect("session");
        session.start().expect("start");
        session.step_once().expect("first");
        assert_eq!(session.state(), RunState::Running);
        session.step_once().expect("second");
        assert_eq!(session.state(), RunState::Completed);
        assert!(session.step_once().is_err());
    }

    #[test]
    fn invalid_reconfiguration_preserves_state_and_history() {
        use physica_core::OdeModel;
        let model = PendulumModel::new(Default::default()).expect("model");
        let mut invalid = model.parameters().clone();
        invalid
            .set_from_metadata(model.metadata(), "bob_mass", f64::MAX)
            .expect("finite parameter");
        let mut session = SimulationSession::new(Box::new(model), 0.01, None).expect("session");
        session.step_once().expect("step");
        let before = session.snapshot();
        let history = session.observations().to_vec();
        assert!(session.configure(invalid, 0.02, Some(10)).is_err());
        let after = session.snapshot();
        assert_eq!(after.state, before.state);
        assert_eq!(after.parameters, before.parameters);
        assert_eq!(after.time_s, before.time_s);
        assert_eq!(after.revision, before.revision);
        assert_eq!(after.generation, before.generation);
        assert_eq!(after.metadata, before.metadata);
        assert_eq!(session.observations(), history);
    }

    #[test]
    fn generation_identifies_reset_and_state_storage_is_shared() {
        let model = PendulumModel::new(Default::default()).expect("model");
        let mut session = SimulationSession::new(Box::new(model), 0.01, None).expect("session");
        let first = session.snapshot();
        let duplicate = session.snapshot();
        assert!(std::sync::Arc::ptr_eq(&first.state, &duplicate.state));
        session.reset().expect("reset");
        assert_ne!(session.snapshot().generation, first.generation);
    }

    #[test]
    fn oversized_capacity_reconfiguration_and_reset_are_transactional() {
        use physica_core::{ModelMetadata, Observable, OdeModel, ParameterSet};
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        struct ReservedOutput {
            inner: PendulumModel,
            reserve: Arc<AtomicBool>,
        }
        impl OdeModel for ReservedOutput {
            fn metadata(&self) -> &ModelMetadata {
                self.inner.metadata()
            }
            fn parameters(&self) -> &ParameterSet {
                self.inner.parameters()
            }
            fn with_parameters(
                &self,
                parameters: ParameterSet,
            ) -> physica_core::Result<Box<dyn OdeModel>> {
                let p = self.inner.parameters_typed();
                let inner = PendulumModel::new(PendulumParameters {
                    length_m: parameters.get("length").unwrap_or(p.length_m),
                    ..p
                })?;
                Ok(Box::new(Self {
                    inner,
                    reserve: self.reserve.clone(),
                }))
            }
            fn initial_state(&self) -> physica_core::Result<Vec<f64>> {
                self.inner.initial_state()
            }
            fn derivative(&self, t: f64, y: &[f64], out: &mut [f64]) -> physica_core::Result<()> {
                self.inner.derivative(t, y, out)
            }
            fn observe(&self, t: f64, y: &[f64]) -> physica_core::Result<Vec<Observable>> {
                let mut values = self.inner.observe(t, y)?;
                if self.reserve.load(Ordering::Relaxed) {
                    let mut label = String::with_capacity(65 * 1024 * 1024);
                    label.push('x');
                    values[0].label = label;
                }
                Ok(values)
            }
        }
        let reserve = Arc::new(AtomicBool::new(false));
        let model = ReservedOutput {
            inner: PendulumModel::new(Default::default()).expect("model"),
            reserve: reserve.clone(),
        };
        let mut session = SimulationSession::new(Box::new(model), 0.01, None).expect("session");
        session.step_once().expect("step");
        let before = session.snapshot();
        let history = session.observations().to_vec();
        reserve.store(true, Ordering::Relaxed);
        assert!(
            session
                .update_parameters((*before.parameters).clone())
                .is_err()
        );
        assert!(session.reset().is_err());
        assert!(session.step_once().is_err());
        let after = session.snapshot();
        assert_eq!(after.generation, before.generation);
        assert_eq!(after.revision, before.revision);
        assert_eq!(after.time_s, before.time_s);
        assert_eq!(after.state, before.state);
        assert_eq!(after.latest_sample, before.latest_sample);
        assert_eq!(session.observations(), history);
    }
}
