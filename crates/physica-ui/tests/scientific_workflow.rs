//! End-to-end scientific workflow independent of a display or graphics device.
use physica_classical::{PendulumModel, PendulumParameters};
use physica_core::{DataProvenance, OdeModel};
use physica_project::{PhysicaProject, from_json, observations_csv, to_json};
use physica_runtime::{RuntimeCommand, RuntimeEvent, SimulationSession, spawn_runtime};
use std::time::Duration;

#[test]
fn saved_project_replays_all_observations_and_exports_full_worker_recording() {
    let model = PendulumModel::new(PendulumParameters {
        initial_angle_rad: 1.0,
        length_m: 2.0,
        ..Default::default()
    })
    .expect("model");
    let project = PhysicaProject {
        format: "physica".into(),
        schema_version: physica_project::CURRENT_SCHEMA_VERSION,
        project_id: "replay-reference".into(),
        title: "Simulated pendulum replay".into(),
        description: "Fixed finite horizon".into(),
        model_id: model.metadata().id.clone(),
        model_version: model.metadata().version,
        parameters: model.parameters().clone(),
        solver: Default::default(),
        dt_s: 0.005,
        max_steps: Some(100),
        data_provenance: DataProvenance::Simulated,
    };
    let saved = to_json(&project, model.metadata()).expect("save JSON");
    let loaded = from_json(&saved, model.metadata()).expect("reopen project");
    let replay_model = model
        .with_parameters(loaded.parameters.clone())
        .expect("recreate");
    let mut reference = SimulationSession::new(Box::new(model), project.dt_s, project.max_steps)
        .expect("reference");
    let worker = spawn_runtime(replay_model, loaded.dt_s, loaded.max_steps).expect("replay worker");
    // Consume command acknowledgements, intentionally never consume snapshots:
    // this forces visual coalescing while retaining every scientific sample.
    for _ in 0..100 {
        reference.step_once().expect("reference step");
        let id = worker
            .try_command(RuntimeCommand::StepOnce)
            .expect("queue step");
        assert!(
            matches!(worker.events().recv_timeout(Duration::from_secs(2)).expect("ack"),
            RuntimeEvent::CommandFinished {request_id, result: Ok(())} if request_id == id)
        );
    }
    let (tx, rx) = crossbeam_channel::bounded(1);
    worker
        .try_command(RuntimeCommand::ReadObservations(tx))
        .expect("record request");
    let recording = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("full output");
    assert_eq!(recording.samples, reference.observations());
    assert_eq!(recording.samples.len(), 101);
    assert_eq!(recording.samples.last().expect("last").time_s, 0.5);
    let csv = observations_csv(
        &recording.metadata,
        &recording.parameters,
        &recording.samples,
    )
    .expect("CSV");
    let text = String::from_utf8(csv).expect("UTF8");
    // Header plus six variables per observation, including the model-published
    // analytical linearized reference and the initial sample.
    assert_eq!(text.lines().count(), 1 + 101 * 6);
    assert!(text.contains("\"0.5\",\"angle\""));
    assert!(text.contains("\"0.5\",\"small_angle_reference\""));
    assert!(
        text.lines()
            .skip(1)
            .all(|row| row.contains("\"simulated\""))
    );
    worker.shutdown();
}
