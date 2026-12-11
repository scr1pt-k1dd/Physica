use std::{
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

use crossbeam_channel::{Receiver, Sender, TrySendError, bounded, select_biased, tick};
use physica_core::{OdeModel, ParameterSet};

use crate::{RecordedRun, RunState, SimulationSession, SimulationSnapshot};

#[derive(Clone, Debug)]
pub enum RuntimeCommand {
    Start,
    Pause,
    StepOnce,
    Reset,
    SetParameters(ParameterSet),
    SetConfiguration {
        parameters: ParameterSet,
        dt_s: f64,
        max_steps: Option<u64>,
    },
    SetSolverConfiguration {
        parameters: ParameterSet,
        dt_s: f64,
        max_steps: Option<u64>,
        solver: physica_core::SolverConfig,
    },
    /// Return all retained scientific samples, including those skipped by UI.
    ReadObservations(Sender<RecordedRun>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandError {
    Busy,
    Closed,
}

#[derive(Clone, Debug)]
pub enum RuntimeEvent {
    CommandFinished {
        request_id: u64,
        result: Result<(), String>,
    },
    Error(String),
    Stopped,
}

pub struct RuntimeHandle {
    commands: Sender<CommandRequest>,
    next_request: AtomicU64,
    events: Receiver<RuntimeEvent>,
    snapshots: Receiver<SimulationSnapshot>,
    shutdown: Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}

struct CommandRequest {
    id: u64,
    command: RuntimeCommand,
}

impl RuntimeHandle {
    pub fn try_command(&self, command: RuntimeCommand) -> Result<u64, CommandError> {
        let id = self.next_request.fetch_add(1, Ordering::Relaxed);
        match self.commands.try_send(CommandRequest { id, command }) {
            Ok(()) => Ok(id),
            Err(TrySendError::Full(_)) => Err(CommandError::Busy),
            Err(TrySendError::Disconnected(_)) => Err(CommandError::Closed),
        }
    }

    pub fn events(&self) -> &Receiver<RuntimeEvent> {
        &self.events
    }
    pub fn snapshots(&self) -> &Receiver<SimulationSnapshot> {
        &self.snapshots
    }

    pub fn shutdown(mut self) {
        self.shutdown_inner();
    }

    fn shutdown_inner(&mut self) {
        // Shutdown has its own best-effort route; never block the UI on a full queue.
        let _ = self.shutdown.try_send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for RuntimeHandle {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}

pub fn spawn_runtime(
    model: Box<dyn OdeModel>,
    dt_s: f64,
    max_steps: Option<u64>,
) -> physica_core::Result<RuntimeHandle> {
    spawn_runtime_with_solver(model, dt_s, max_steps, Default::default())
}

pub fn spawn_runtime_with_solver(
    model: Box<dyn OdeModel>,
    dt_s: f64,
    max_steps: Option<u64>,
    solver: physica_core::SolverConfig,
) -> physica_core::Result<RuntimeHandle> {
    let session = SimulationSession::new_with_solver(model, dt_s, max_steps, solver)?;
    let (commands_tx, commands_rx) = bounded(32);
    // Presentation may coalesce stale snapshots. Scientific observations remain
    // owned by the session and are not dropped because the UI is behind.
    let (snapshots_tx, snapshots_rx) = bounded(1);
    let snapshot_drain = snapshots_rx.clone();
    let (events_tx, events_rx) = bounded(32);
    let (shutdown_tx, shutdown_rx) = bounded(1);
    let thread = thread::Builder::new()
        .name("physica-simulation".into())
        .spawn(move || {
            worker_loop(
                session,
                commands_rx,
                snapshots_tx,
                snapshot_drain,
                events_tx,
                shutdown_rx,
            )
        })
        .map_err(|error| {
            physica_core::PhysicsError::Model(format!("cannot start simulation worker: {error}"))
        })?;
    Ok(RuntimeHandle {
        commands: commands_tx,
        next_request: AtomicU64::new(1),
        events: events_rx,
        snapshots: snapshots_rx,
        shutdown: shutdown_tx,
        thread: Some(thread),
    })
}

fn worker_loop(
    mut session: SimulationSession,
    commands: Receiver<CommandRequest>,
    snapshots: Sender<SimulationSnapshot>,
    snapshot_drain: Receiver<SimulationSnapshot>,
    events: Sender<RuntimeEvent>,
    shutdown: Receiver<()>,
) {
    let timer = tick(Duration::from_millis(8));
    publish_latest(&snapshots, &snapshot_drain, session.snapshot());
    loop {
        select_biased! {
            recv(shutdown) -> _ => break,
            recv(commands) -> request => match request {
                Err(_) => break,
                Ok(request) => {
                    let result = apply_command(&mut session, request.command).map_err(|e| e.to_string());
                    if !send_reliable_event(&events, &shutdown, RuntimeEvent::CommandFinished {
                        request_id: request.id, result
                    }) { break; }
                }
            },
            recv(timer) -> _ => {
                if session.state() == RunState::Running
                    && let Err(error) = session.step_once()
                {
                    session.fail(error.to_string());
                    if !send_reliable_event(&events, &shutdown, RuntimeEvent::Error(error.to_string())) { break; }
                }
            }
        }
        publish_latest(&snapshots, &snapshot_drain, session.snapshot());
    }
    // Never wait for UI consumption while shutting down. The caller can also
    // observe thread termination by joining RuntimeHandle.
    let _ = events.try_send(RuntimeEvent::Stopped);
}

fn apply_command(
    session: &mut SimulationSession,
    command: RuntimeCommand,
) -> physica_core::Result<()> {
    match command {
        RuntimeCommand::Start => session.start(),
        RuntimeCommand::Pause => {
            session.pause();
            Ok(())
        }
        RuntimeCommand::StepOnce => session.step_once(),
        RuntimeCommand::Reset => session.reset(),
        RuntimeCommand::SetParameters(parameters) => session.update_parameters(parameters),
        RuntimeCommand::SetConfiguration {
            parameters,
            dt_s,
            max_steps,
        } => session.configure(parameters, dt_s, max_steps),
        RuntimeCommand::SetSolverConfiguration {
            parameters,
            dt_s,
            max_steps,
            solver,
        } => session.configure_with_solver(parameters, dt_s, max_steps, solver),
        RuntimeCommand::ReadObservations(reply) => {
            reply.try_send(session.recorded_run()).map_err(|_| {
                physica_core::PhysicsError::Model("observation receiver unavailable".into())
            })
        }
    }
}

fn publish_latest(
    snapshots: &Sender<SimulationSnapshot>,
    drain: &Receiver<SimulationSnapshot>,
    snapshot: SimulationSnapshot,
) {
    match snapshots.try_send(snapshot) {
        Ok(()) => {}
        Err(TrySendError::Full(snapshot)) => {
            let _ = drain.try_recv();
            let _ = snapshots.try_send(snapshot);
        }
        Err(TrySendError::Disconnected(_)) => {}
    }
}

/// Reliable event delivery applies backpressure to the worker, but polls the
/// independent shutdown channel so a disconnected UI cannot deadlock join.
fn send_reliable_event(
    events: &Sender<RuntimeEvent>,
    shutdown: &Receiver<()>,
    event: RuntimeEvent,
) -> bool {
    loop {
        select_biased! {
            recv(shutdown) -> _ => return false,
            send(events, event.clone()) -> result => return result.is_ok(),
            default(Duration::from_millis(25)) => {},
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_classical::PendulumModel;

    #[test]
    fn commands_are_correlated_and_rejected_start_is_reported() {
        let model = PendulumModel::new(Default::default()).expect("model");
        let handle = spawn_runtime(Box::new(model), 0.01, Some(1)).expect("worker");
        let step = handle
            .try_command(RuntimeCommand::StepOnce)
            .expect("queued");
        let start = handle.try_command(RuntimeCommand::Start).expect("queued");
        for (id, success) in [(step, true), (start, false)] {
            let event = handle
                .events
                .recv_timeout(Duration::from_secs(2))
                .expect("completion");
            match event {
                RuntimeEvent::CommandFinished { request_id, result } => {
                    assert_eq!(request_id, id);
                    assert_eq!(result.is_ok(), success);
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        handle.shutdown();
    }

    #[test]
    fn shutdown_interrupts_full_event_queue() {
        let model = PendulumModel::new(Default::default()).expect("model");
        let handle = spawn_runtime(Box::new(model), 0.01, None).expect("worker");
        // Establish fullness explicitly; a burst alone can fail to schedule
        // the worker before shutdown and never exercise event backpressure.
        for _ in 0..32 {
            loop {
                match handle.try_command(RuntimeCommand::Pause) {
                    Ok(_) => break,
                    Err(CommandError::Busy) => thread::yield_now(),
                    other => panic!("unexpected {other:?}"),
                }
            }
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while handle.events.len() < 32 && std::time::Instant::now() < deadline {
            thread::yield_now();
        }
        assert_eq!(handle.events.len(), 32);
        handle
            .try_command(RuntimeCommand::Pause)
            .expect("command behind full events");
        let (done_tx, done_rx) = bounded(1);
        thread::spawn(move || {
            handle.shutdown();
            let _ = done_tx.send(());
        });
        done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("bounded shutdown");
    }
}
