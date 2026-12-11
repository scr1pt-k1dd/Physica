//! Complete built-in simulated recordings through authored files and workers.
#[path = "../src/catalog.rs"]
mod catalog;

use std::{path::PathBuf, time::Duration};

use physica_core::{DataProvenance, SolverMethod};
use physica_project::{load_supported, observations_csv_compact, save_atomic};
use physica_runtime::{RuntimeCommand, RuntimeEvent, spawn_runtime_with_solver};

struct TestDirectory(PathBuf);

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("experiment.physica"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn every_extended_template_edits_round_trips_and_exports_its_complete_worker_recording() {
    let directory = TestDirectory(
        std::env::temp_dir().join(format!("physica-mechanics-workflow-{}", std::process::id())),
    );
    std::fs::create_dir(&directory.0).expect("unique fixture directory");
    let supported = catalog::supported_metadata().expect("metadata");
    for experiment in catalog::Experiment::ALL {
        if matches!(
            experiment,
            catalog::Experiment::Pendulum
                | catalog::Experiment::Harmonic
                | catalog::Experiment::Damped
                | catalog::Experiment::Driven
        ) {
            continue;
        };
        let mut project = experiment.project().expect("template");
        if matches!(
            experiment,
            catalog::Experiment::Rotation(_)
                | catalog::Experiment::Gravity(_)
                | catalog::Experiment::Frame(_)
        ) {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/spatial")
                .join(format!("{}.physica", experiment.id()));
            let shipped = load_supported(&path, &supported).expect("shipped spatial project");
            assert_eq!(shipped, project, "shipped template drift");
            project = shipped;
        }
        assert_eq!(project.project_id, experiment.id());
        let model = catalog::model_for(&project.model_id, project.model_version).expect("model");
        let parameter = if project.parameters.get("mass").is_some() {
            "mass"
        } else if project.parameters.get("gravity").is_some() {
            "gravity"
        } else if project.parameters.get("mass_1").is_some() {
            "mass_1"
        } else if project.parameters.get("inertia").is_some() {
            "inertia"
        } else {
            "initial_omega_3"
        };
        let edited = project
            .parameters
            .get(parameter)
            .expect("editable parameter")
            * 1.01;
        project
            .parameters
            .set_from_metadata(model.metadata(), parameter, edited)
            .expect("edit");
        let path = directory.0.join("experiment.physica");
        save_atomic(&path, &project, model.metadata()).expect("save");
        let loaded = load_supported(&path, &supported).expect("reopen");
        assert_eq!(loaded, project);
        let model = model
            .with_parameters(loaded.parameters.clone())
            .expect("edited model");
        let worker =
            spawn_runtime_with_solver(model, loaded.dt_s, loaded.max_steps, loaded.solver.clone())
                .expect("worker");
        let steps = loaded.max_steps.expect("bounded built-in run");
        for index in 0..steps {
            let id = worker
                .try_command(RuntimeCommand::StepOnce)
                .expect("queue step");
            let event = worker
                .events()
                .recv_timeout(Duration::from_secs(2))
                .expect("ack");
            assert!(
                matches!(&event,RuntimeEvent::CommandFinished {request_id,result:Ok(())} if *request_id==id),
                "{} step {} failed: {:?}",
                experiment.title(),
                index + 1,
                event
            );
        }
        let (sender, receiver) = crossbeam_channel::bounded(1);
        let id = worker
            .try_command(RuntimeCommand::ReadObservations(sender))
            .expect("recording");
        assert!(
            matches!(worker.events().recv_timeout(Duration::from_secs(2)).expect("ack"),
            RuntimeEvent::CommandFinished { request_id, result: Ok(()) } if request_id == id)
        );
        let recording = receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("complete recording");
        assert_eq!(recording.parameters, loaded.parameters);
        assert_eq!(recording.samples.len(), steps as usize + 1);
        assert_eq!(recording.metadata.solver_config, loaded.solver);
        let mut row_count = 0;
        for (index, sample) in recording.samples.iter().enumerate() {
            assert_eq!(sample.time_s, index as f64 * loaded.dt_s);
            assert_eq!(sample.provenance, DataProvenance::Simulated);
            assert!(sample.values.iter().all(|value| value.value_si.is_finite()));
            row_count += sample.values.len();
        }
        let csv = String::from_utf8(
            observations_csv_compact(
                &recording.metadata,
                &recording.parameters,
                &recording.samples,
            )
            .expect("export complete CSV"),
        )
        .expect("UTF8");
        assert_eq!(csv.lines().count(), row_count + 1);
        assert!(csv.contains("solver_config_json"));
        assert!(csv.contains(&format!("\"{}\"", loaded.model_id)));
        assert!(csv.contains("\"simulated\""));
        worker.shutdown();
    }
}

#[test]
fn every_extended_model_runs_all_applicable_methods_and_rejects_incompatible_ones() {
    for experiment in catalog::Experiment::ALL {
        if matches!(
            experiment,
            catalog::Experiment::Pendulum
                | catalog::Experiment::Harmonic
                | catalog::Experiment::Damped
                | catalog::Experiment::Driven
        ) {
            continue;
        };
        let project = experiment.project().expect("template");
        for method in SolverMethod::ALL {
            let model =
                catalog::model_for(&project.model_id, project.model_version).expect("model");
            let supported = physica_runtime::solver_is_supported(&*model, method);
            let session = physica_runtime::SimulationSession::new_with_solver(
                model,
                project.dt_s,
                Some(100),
                physica_core::SolverConfig {
                    method,
                    ..Default::default()
                },
            );
            if supported {
                let mut session = session.expect("applicable solver");
                for _ in 0..100 {
                    session.step_once().expect("finite accepted step");
                }
                assert_eq!(session.snapshot().metadata.solver_config.method, method);
            } else {
                assert!(session.is_err());
            }
        }
    }
}
