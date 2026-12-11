use physica_classical::{MechanicsExperiment, MechanicsModel};
use physica_core::{OdeModel, SolverConfig, SolverMethod};
use physica_runtime::SimulationSession;

#[test]
fn every_solver_runs_projectile_on_uniform_output_clock_with_metadata() {
    for method in SolverMethod::ALL {
        let model = MechanicsModel::new(MechanicsExperiment::Projectile).expect("model");
        let initial = model.initial_state().expect("state");
        let gravity = model.parameters().get("gravity").expect("gravity");
        let mut session = SimulationSession::new_with_solver(
            Box::new(model),
            0.01,
            Some(100),
            SolverConfig {
                method,
                ..Default::default()
            },
        )
        .expect("solver session");
        for _ in 0..100 {
            session.step_once().expect("step");
        }
        let snapshot = session.snapshot();
        assert_eq!(snapshot.time_s, 1.0);
        assert_eq!(snapshot.observation_count, 101);
        assert_eq!(snapshot.metadata.solver_config.method, method);
        assert!((snapshot.state[0] - (initial[0] + initial[2])).abs() < 1e-11);
        let tolerance = if method == SolverMethod::SemiImplicitEuler {
            0.06
        } else {
            1e-10
        };
        assert!((snapshot.state[1] - (initial[1] + initial[3] - 0.5 * gravity)).abs() < tolerance);
        assert!(snapshot.solver_diagnostics.accepted_substeps >= 1);
        for (index, sample) in session.observations().iter().enumerate() {
            assert_eq!(sample.time_s, index as f64 * 0.01);
        }
    }
}

#[test]
fn incompatible_solver_reconfiguration_is_transactional() {
    let model = MechanicsModel::new(MechanicsExperiment::DoublePendulum).expect("model");
    let parameters = model.parameters().clone();
    let mut session = SimulationSession::new(Box::new(model), 0.001, Some(100)).expect("session");
    session.step_once().expect("step");
    let before = session.recorded_run();
    assert!(
        session
            .configure_with_solver(
                parameters,
                0.01,
                None,
                SolverConfig {
                    method: SolverMethod::VelocityVerlet,
                    ..Default::default()
                }
            )
            .is_err()
    );
    let after = session.recorded_run();
    assert_eq!(before.samples, after.samples);
    assert_eq!(before.metadata, after.metadata);
    assert_eq!(before.generation, after.generation);
}

#[test]
fn double_pendulum_matches_independent_high_precision_lagrange_reference() {
    // Independent reviewer reference and derivation:
    // .planning/reports/v1-science-reference.py (52-digit mass-matrix solve).
    let model = MechanicsModel::new(MechanicsExperiment::DoublePendulum).expect("model");
    let mut parameters = model.parameters().clone();
    for (id, value) in [
        ("mass_1", 1.3),
        ("mass_2", 0.7),
        ("length_1", 0.8),
        ("length_2", 1.2),
        ("gravity", 9.81),
        ("initial_angle_1", 1.0),
        ("initial_angle_2", 0.4),
        ("initial_angular_velocity_1", 0.0),
        ("initial_angular_velocity_2", 0.0),
    ] {
        parameters
            .set_from_metadata(model.metadata(), id, value)
            .expect("reference parameters");
    }
    let model = model.with_parameters(parameters).expect("model");
    let mut session = SimulationSession::new(model, 0.0005, Some(2000)).expect("session");
    for _ in 0..2000 {
        session.step_once().expect("reference step");
    }
    for (actual, reference) in session.snapshot().state.iter().zip([
        -0.318_978_237_142_924_1,
        -0.796_624_327_371_800_6,
        1.515_161_397_085_924_6,
        -3.543_976_914_457_22,
    ]) {
        assert!(
            (actual - reference).abs() < 3e-11,
            "actual={actual}, reference={reference}"
        );
    }
}
