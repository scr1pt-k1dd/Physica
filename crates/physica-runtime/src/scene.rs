//! Dedicated scene worker and retained immutable observations. Authoring is never
//! mutated by rendering; tick candidates commit only after observation validation.
use crate::{CommandError, RunState};
use crossbeam_channel::{Receiver, Sender, TrySendError, bounded, select_biased, tick};
use physica_classical::CompiledScene2d;
use physica_core::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};
const MAX_RETAINED_BYTES: usize = 64 * 1024 * 1024;
#[derive(Clone, Debug)]
pub struct SceneSnapshot {
    pub generation: u64,
    pub revision: u64,
    pub time_s: f64,
    pub state: Arc<SceneState2d>,
    pub scene: Arc<Scene2d>,
    pub sample: Arc<ObservationSample>,
    pub run_state: RunState,
    pub diagnostics: SceneStepDiagnostics2d,
    pub observation_count: usize,
    pub status: Option<String>,
}
#[derive(Clone, Debug)]
pub struct RecordedSceneRun {
    pub scene: Scene2d,
    pub settings: SceneSolverSettings2d,
    pub dt_s: f64,
    pub samples: Vec<ObservationSample>,
    pub solver_id: String,
    pub solver_version: String,
    pub build_version: String,
}
#[derive(Clone, Debug)]
pub enum SceneCommand {
    Start,
    Pause,
    StepOnce,
    Reset,
    Activate {
        scene: Scene2d,
        settings: SceneSolverSettings2d,
        dt_s: f64,
        max_steps: Option<u64>,
    },
    ReadObservations(Sender<RecordedSceneRun>),
}
#[derive(Clone, Debug)]
pub enum SceneEvent {
    CommandFinished {
        request_id: u64,
        result: std::result::Result<(), String>,
    },
    Error(String),
}
pub struct SceneSession {
    model: CompiledScene2d,
    settings: SceneSolverSettings2d,
    dt_s: f64,
    max_steps: Option<u64>,
    state: Arc<SceneState2d>,
    sample: Arc<ObservationSample>,
    observations: Vec<ObservationSample>,
    diagnostics: SceneStepDiagnostics2d,
    step_index: u64,
    generation: u64,
    revision: u64,
    run_state: RunState,
    status: Option<String>,
    retained_bytes: usize,
}
impl SceneSession {
    pub fn new(
        scene: Scene2d,
        settings: SceneSolverSettings2d,
        dt_s: f64,
        max_steps: Option<u64>,
    ) -> Result<Self> {
        settings.validate()?;
        if !dt_s.is_finite() || dt_s <= 0.0 || max_steps == Some(0) {
            return Err(PhysicsError::InvalidTime(
                "scene run needs positive finite dt and optional positive step count".into(),
            ));
        }
        let model = CompiledScene2d::new(scene)?;
        let state = model.initial_state()?;
        model.validate_activation(&state, &settings)?;
        let sample = model.observe(0.0, &state)?;
        let retained_bytes = sample_bytes(&sample)?;
        Ok(Self {
            model,
            settings,
            dt_s,
            max_steps,
            state: Arc::new(state),
            sample: Arc::new(sample.clone()),
            observations: vec![sample],
            diagnostics: Default::default(),
            step_index: 0,
            generation: 0,
            revision: 0,
            run_state: RunState::Paused,
            status: None,
            retained_bytes,
        })
    }
    pub fn snapshot(&self) -> SceneSnapshot {
        SceneSnapshot {
            generation: self.generation,
            revision: self.revision,
            time_s: self.step_index as f64 * self.dt_s,
            state: self.state.clone(),
            scene: Arc::new(self.model.definition().clone()),
            sample: self.sample.clone(),
            run_state: self.run_state,
            diagnostics: self.diagnostics.clone(),
            observation_count: self.observations.len(),
            status: self.status.clone(),
        }
    }
    pub fn recorded_run(&self) -> RecordedSceneRun {
        RecordedSceneRun {
            scene: self.model.definition().clone(),
            settings: self.settings.clone(),
            dt_s: self.dt_s,
            samples: self.observations.clone(),
            solver_id: physica_integrators::SCENE_SOLVER_ID.into(),
            solver_version: physica_integrators::SCENE_SOLVER_VERSION.into(),
            build_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
    pub fn activate(
        &mut self,
        scene: Scene2d,
        settings: SceneSolverSettings2d,
        dt_s: f64,
        max_steps: Option<u64>,
    ) -> Result<()> {
        let mut candidate = Self::new(scene, settings, dt_s, max_steps)?;
        candidate.generation = self
            .generation
            .checked_add(1)
            .ok_or_else(|| PhysicsError::Model("scene generation overflow".into()))?;
        candidate.revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| PhysicsError::Model("scene revision overflow".into()))?;
        *self = candidate;
        Ok(())
    }
    pub fn step_once(&mut self) -> Result<()> {
        if self.run_state == RunState::Completed {
            return Err(PhysicsError::Model(
                "scene run completed; reset to step again".into(),
            ));
        }
        if self.run_state == RunState::Failed {
            return Err(PhysicsError::Model(
                "scene run failed; reset or activate a corrected scene".into(),
            ));
        }
        let next = self
            .step_index
            .checked_add(1)
            .ok_or_else(|| PhysicsError::InvalidTime("scene step counter overflow".into()))?;
        if next > 9_007_199_254_740_992 {
            return Err(PhysicsError::InvalidTime(
                "scene integer timestamp precision exhausted".into(),
            ));
        }
        let now = self.step_index as f64 * self.dt_s;
        let time = next as f64 * self.dt_s;
        if !time.is_finite() || time <= now {
            return Err(PhysicsError::InvalidTime(
                "scene timestamp does not advance".into(),
            ));
        }
        // Use the exact integer-index interval endpoint rather than cumulative time.
        let result = physica_integrators::step_scene(
            &self.model,
            &self.state,
            now,
            time - now,
            &self.settings,
        )?;
        let sample = self.model.observe(time, &result.state)?;
        let bytes = sample_bytes(&sample)?;
        if self.observations.len() >= 100_000
            || self
                .retained_bytes
                .checked_add(bytes)
                .is_none_or(|n| n > MAX_RETAINED_BYTES)
        {
            return Err(PhysicsError::Model(
                "scene recording budget exhausted; save/export and reset".into(),
            ));
        }
        let revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| PhysicsError::Model("scene revision overflow".into()))?;
        self.state = Arc::new(result.state);
        self.sample = Arc::new(sample.clone());
        self.observations.push(sample);
        self.diagnostics = result.diagnostics;
        self.step_index = next;
        self.revision = revision;
        self.retained_bytes += bytes;
        if self.max_steps.is_some_and(|n| next >= n) {
            self.run_state = RunState::Completed;
        }
        Ok(())
    }
    fn command(&mut self, command: SceneCommand) -> Result<()> {
        match command {
            SceneCommand::Start => {
                if matches!(self.run_state, RunState::Failed | RunState::Completed) {
                    return Err(PhysicsError::Model(
                        "reset completed/failed scene before Start".into(),
                    ));
                }
                self.run_state = RunState::Running;
                Ok(())
            }
            SceneCommand::Pause => {
                if self.run_state == RunState::Running {
                    self.run_state = RunState::Paused;
                }
                Ok(())
            }
            SceneCommand::StepOnce => self.step_once(),
            SceneCommand::Reset => self.activate(
                self.model.definition().clone(),
                self.settings.clone(),
                self.dt_s,
                self.max_steps,
            ),
            SceneCommand::Activate {
                scene,
                settings,
                dt_s,
                max_steps,
            } => self.activate(scene, settings, dt_s, max_steps),
            SceneCommand::ReadObservations(reply) => reply
                .try_send(self.recorded_run())
                .map_err(|_| PhysicsError::Model("scene recording receiver unavailable".into())),
        }
    }
}
fn sample_bytes(sample: &ObservationSample) -> Result<usize> {
    if sample.values.len() > 256
        || !sample.time_s.is_finite()
        || sample.values.iter().any(|v| !v.value_si.is_finite())
    {
        return Err(PhysicsError::Model("invalid scene observation".into()));
    }
    Ok(std::mem::size_of::<ObservationSample>()
        + sample
            .values
            .iter()
            .map(|v| std::mem::size_of::<Observable>() + v.id.len() + v.label.len() + v.unit.len())
            .sum::<usize>())
}
struct Request {
    id: u64,
    command: SceneCommand,
}
pub struct SceneRuntimeHandle {
    commands: Sender<Request>,
    next: AtomicU64,
    events: Receiver<SceneEvent>,
    snapshots: Receiver<SceneSnapshot>,
    shutdown: Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}
impl SceneRuntimeHandle {
    pub fn try_command(&self, command: SceneCommand) -> std::result::Result<u64, CommandError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        match self.commands.try_send(Request { id, command }) {
            Ok(()) => Ok(id),
            Err(TrySendError::Full(_)) => Err(CommandError::Busy),
            Err(TrySendError::Disconnected(_)) => Err(CommandError::Closed),
        }
    }
    pub fn snapshots(&self) -> &Receiver<SceneSnapshot> {
        &self.snapshots
    }
    pub fn events(&self) -> &Receiver<SceneEvent> {
        &self.events
    }
}
impl Drop for SceneRuntimeHandle {
    fn drop(&mut self) {
        let _ = self.shutdown.try_send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
pub fn spawn_scene_runtime(
    scene: Scene2d,
    settings: SceneSolverSettings2d,
    dt_s: f64,
    max_steps: Option<u64>,
) -> Result<SceneRuntimeHandle> {
    let mut session = SceneSession::new(scene, settings, dt_s, max_steps)?;
    let (tx, rx) = bounded::<Request>(32);
    let (stx, srx) = bounded(1);
    let drain = srx.clone();
    let (etx, erx) = bounded(32);
    let (quit, quitrx) = bounded(1);
    let handle=thread::Builder::new().name("physica-scene-simulation".into()).spawn(move||{
  let timer=tick(Duration::from_millis(8));publish(&stx,&drain,session.snapshot());
  loop{select_biased!{
   recv(quitrx)->_=>break,
   recv(rx)->request=>{let Ok(request)=request else{break};let result=session.command(request.command).map_err(|e|e.to_string());if !event(&etx,&quitrx,SceneEvent::CommandFinished{request_id:request.id,result}){break;}},
   recv(timer)->_=>if session.run_state==RunState::Running && let Err(e)=session.step_once(){session.run_state=RunState::Failed;session.status=Some(e.to_string());if !event(&etx,&quitrx,SceneEvent::Error(e.to_string())){break;}}
  }publish(&stx,&drain,session.snapshot());}
 }).map_err(|e|PhysicsError::Model(format!("cannot start scene worker: {e}")))?;
    Ok(SceneRuntimeHandle {
        commands: tx,
        next: AtomicU64::new(1),
        events: erx,
        snapshots: srx,
        shutdown: quit,
        thread: Some(handle),
    })
}
fn publish(tx: &Sender<SceneSnapshot>, drain: &Receiver<SceneSnapshot>, snapshot: SceneSnapshot) {
    if let Err(TrySendError::Full(snapshot)) = tx.try_send(snapshot) {
        let _ = drain.try_recv();
        let _ = tx.try_send(snapshot);
    }
}
fn event(tx: &Sender<SceneEvent>, quit: &Receiver<()>, value: SceneEvent) -> bool {
    select_biased! {recv(quit)->_=>false,send(tx,value)->r=>r.is_ok()}
}
