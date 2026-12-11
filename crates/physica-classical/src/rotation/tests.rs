use super::*;
use physica_integrators::{Rk4, Stepper, VelocityVerlet};

fn authored(kind: RotationExperiment, changes: &[(&str, f64)]) -> Box<dyn OdeModel> {
    let model = RotationModel::new(kind).expect("model");
    let mut p = model.parameters().clone();
    for (id, value) in changes {
        p.set_from_metadata(model.metadata(), id, *value)
            .expect("valid scalar parameter");
    }
    model.with_parameters(p).expect("valid coupled parameters")
}
fn evolve(model: &dyn OdeModel, h: f64, n: usize) -> Vec<f64> {
    let mut state = model.initial_state().expect("initial");
    for i in 0..n {
        state = Rk4
            .advance(model, i as f64 * h, &state, h)
            .expect("step")
            .state;
    }
    state
}
fn value(model: &dyn OdeModel, t: f64, state: &[f64], id: &str) -> f64 {
    model
        .observe(t, state)
        .expect("observations")
        .into_iter()
        .find(|o| o.id == id)
        .expect("channel")
        .value_si
}
fn error(state: &[f64], reference: &[f64]) -> f64 {
    state
        .iter()
        .zip(reference)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

#[test]
fn all_defaults_have_finite_full_si_observations_and_explicit_capabilities() {
    for kind in RotationExperiment::ALL {
        let model = RotationModel::new(kind).expect("defaults");
        let state = model.initial_state().expect("state");
        assert_eq!(state.len(), model.metadata().state.len());
        let channels = model.observe(0.0, &state).expect("observation");
        assert!(channels.iter().all(|v| v.value_si.is_finite()));
        let ids: std::collections::BTreeSet<_> = channels.iter().map(|v| &v.id).collect();
        assert_eq!(ids.len(), channels.len());
        assert!(
            channels
                .iter()
                .any(|v| v.id == "position_z" && v.unit == "m" && v.dimension == Dimension::LENGTH)
        );
        assert_eq!(model.mechanical_system().is_none(), kind.is_top());
        if kind.is_top() {
            assert!(VelocityVerlet.advance(&model, 0.0, &state, 0.001).is_err());
        }
    }
}
#[test]
fn rolling_matches_independent_analytical_fixture_and_energy_without_slip_loss() {
    // Independent reviewer fixture v04-science-fixtures.json, SI, t=0.7 s.
    let model = authored(
        RotationExperiment::RollingBody,
        &[
            ("mass", 2.0),
            ("radius", 0.4),
            ("inertia_ratio", 0.5),
            ("incline_angle", 0.35),
        ],
    );
    let initial = model.initial_state().expect("initial");
    let state = evolve(&*model, 0.01, 70);
    assert!(error(&state, &[0.5494251568858697, 1.5697861625310563]) < 2e-14);
    assert!(
        (value(&*model, 0.7, &state, "static_friction_force") - 2.242551660758652).abs() < 1e-14
    );
    assert!(
        (value(&*model, 0.7, &state, "total_energy")
            - value(&*model, 0.0, &initial, "total_energy"))
        .abs()
            < 5e-14
    );
    assert!((value(&*model, 0.7, &state, "angular_velocity") - state[1] / 0.4).abs() < 1e-14);
    assert!((value(&*model, 0.7, &state, "angle") - state[0] / 0.4).abs() < 1e-14);
    assert!((value(&*model, 0.7, &state, "velocity_x") - state[1] * 0.35f64.cos()).abs() < 1e-14);
}
#[test]
fn insufficient_static_friction_is_rejected_transactionally_including_steep_slope() {
    let model = RotationModel::new(RotationExperiment::RollingBody).expect("model");
    let original = model.parameters().clone();
    let mut p = original.clone();
    p.set_from_metadata(model.metadata(), "static_friction", 0.0)
        .expect("scalar allowed");
    assert!(model.with_parameters(p).is_err());
    assert_eq!(model.parameters(), &original);
    let mut p = original.clone();
    p.set_from_metadata(model.metadata(), "incline_angle", 1.4)
        .expect("scalar");
    assert!(model.with_parameters(p).is_err());
    let flat = authored(
        RotationExperiment::RollingBody,
        &[
            ("incline_angle", 0.0),
            ("static_friction", 0.0),
            ("initial_velocity", -2.0),
        ],
    );
    let state = evolve(&*flat, 0.1, 10);
    assert!((state[0] + 2.0).abs() < 1e-14);
    assert_eq!(state[1], -2.0);
}
#[test]
fn torsion_matches_independent_fixture_with_fourth_order_refinement() {
    let model = authored(
        RotationExperiment::TorsionPendulum,
        &[
            ("inertia", 0.7),
            ("torsion_constant", 1.9),
            ("initial_coordinate", 0.4),
            ("initial_velocity", -0.2),
        ],
    );
    let reference = [0.2584543003905945, -0.5412717983182306];
    let coarse = evolve(&*model, 0.037, 10);
    let fine = evolve(&*model, 0.0185, 20);
    let ec = error(&coarse, &reference);
    let ef = error(&fine, &reference);
    assert!(ec / ef > 15.0 && ec / ef < 17.0, "{ec} / {ef}");
    assert!(ef < 3e-9);
    let state = evolve(&*model, 0.001, 370);
    assert!(error(&state, &reference) < 1e-13);
    assert!((value(&*model, 0.37, &state, "total_energy") - 0.166).abs() < 2e-14);
    assert!((value(&*model, 0.37, &state, "reference_angle") - reference[0]).abs() < 1e-15);
}
#[test]
fn symmetric_free_top_matches_independent_exact_attitude_and_world_momentum() {
    let model = authored(
        RotationExperiment::EulerTop,
        &[
            ("inertia_1", 2.0),
            ("inertia_2", 2.0),
            ("inertia_3", 3.0),
            ("initial_pitch", 0.0),
            ("initial_omega_1", 0.4),
            ("initial_omega_2", 0.0),
            ("initial_omega_3", 1.2),
        ],
    );
    let expected = [
        0.9727558446780289,
        0.07212653065086717,
        0.00803908859073415,
        0.22017993386236234,
        0.3901836154324674,
        0.08807239208769341,
        1.2,
    ];
    let state = evolve(&*model, 0.001, 370);
    assert!(error(&state, &expected) < 2e-14, "{state:?}");
    for (axis, reference) in [("x", 0.8), ("y", 0.0), ("z", 3.6)] {
        assert!(
            (value(&*model, 0.37, &state, &format!("angular_momentum_{axis}")) - reference).abs()
                < 6e-14
        );
    }
}
#[test]
fn exact_steady_heavy_top_reference_checks_gravity_torque_and_quaternion_frame() {
    let model = authored(
        RotationExperiment::HeavyTop,
        &[
            ("inertia_1", 2.0),
            ("inertia_2", 2.0),
            ("inertia_3", 1.0),
            ("mass", 1.0),
            ("length", 0.3),
            ("initial_pitch", 0.6),
            ("initial_omega_1", -0.39524973137652475),
            ("initial_omega_2", 0.0),
            ("initial_omega_3", 5.359755575159264),
        ],
    );
    let expected = [
        0.5047248794093626,
        0.2025540551275795,
        0.21518375239904688,
        0.8111230508129106,
        0.077962737536804,
        0.38748440189120176,
        5.359755575159264,
    ];
    let coarse = evolve(&*model, 0.01, 37);
    let fine = evolve(&*model, 0.005, 74);
    let ec = error(&coarse, &expected);
    let ef = error(&fine, &expected);
    assert!(ec / ef > 14.0 && ec / ef < 18.0, "{ec}/{ef}");
    assert!(ef < 2e-9);
    let state = evolve(&*model, 0.001, 370);
    assert!(error(&state, &expected) < 4e-12, "{state:?}");
    assert!((value(&*model, 0.37, &state, "position_z") - 0.3 * 0.6f64.cos()).abs() < 3e-13);
    let initial = model.initial_state().expect("initial");
    assert!(
        (value(&*model, 0.37, &state, "total_energy")
            - value(&*model, 0.0, &initial, "total_energy"))
        .abs()
            < 3e-12
    );
    assert!(
        (value(&*model, 0.37, &state, "angular_momentum_z")
            - value(&*model, 0.0, &initial, "angular_momentum_z"))
        .abs()
            < 3e-12
    );
}
#[test]
fn upright_tilt_has_destabilizing_torque_and_inertia_realizability_is_checked() {
    let model = authored(
        RotationExperiment::HeavyTop,
        &[
            ("initial_omega_1", 0.0),
            ("initial_omega_2", 0.0),
            ("initial_omega_3", 0.0),
        ],
    );
    let state = model.initial_state().expect("initial");
    let mut d = vec![0.0; 7];
    model.derivative(0.0, &state, &mut d).expect("derivative");
    assert!(d[5] > 0.0);
    assert!((d[5] - 9.81 * 0.4 * 0.4f64.sin() / 0.3).abs() < 1e-14);
    for kind in [RotationExperiment::EulerTop, RotationExperiment::HeavyTop] {
        let model = RotationModel::new(kind).expect("model");
        let mut p = model.parameters().clone();
        p.set_from_metadata(model.metadata(), "inertia_3", 5.0)
            .expect("scalar");
        assert!(model.with_parameters(p).is_err());
        if kind == RotationExperiment::HeavyTop {
            let mut p = model.parameters().clone();
            p.set_from_metadata(model.metadata(), "length", 1.0)
                .expect("scalar");
            assert!(model.with_parameters(p).is_err());
        }
    }
}
#[test]
fn asymmetric_top_finite_time_invariants_refine_without_long_horizon_claim() {
    let model = RotationModel::new(RotationExperiment::EulerTop).expect("model");
    let initial = model.initial_state().expect("initial");
    let coarse = evolve(&model, 0.02, 100);
    let fine = evolve(&model, 0.01, 200);
    let reference = evolve(&model, 0.001, 2000);
    assert!(error(&fine, &reference) < error(&coarse, &reference) / 12.0);
    assert!(
        (value(&model, 2.0, &fine, "total_energy") - value(&model, 0.0, &initial, "total_energy"))
            .abs()
            < 1e-8
    );
    for axis in ["x", "y", "z"] {
        let id = format!("angular_momentum_{axis}");
        assert!((value(&model, 2.0, &fine, &id) - value(&model, 0.0, &initial, &id)).abs() < 1e-7);
    }
    let axes = quaternion_axes(unit_quaternion(&fine[..4]).expect("unit"));
    for (i, a) in axes.iter().enumerate() {
        for (j, b) in axes.iter().enumerate() {
            assert!((dot(*a, *b) - if i == j { 1.0 } else { 0.0 }).abs() < 1e-14);
        }
    }
}
#[test]
fn nonfinite_dimensions_overflow_and_unresolved_attitude_fail_at_boundaries() {
    for kind in RotationExperiment::ALL {
        let model = RotationModel::new(kind).expect("model");
        let state = model.initial_state().expect("initial");
        assert!(
            model
                .derivative(f64::NAN, &state, &mut vec![0.0; state.len()])
                .is_err()
        );
        assert!(model.observe(f64::INFINITY, &state).is_err());
        assert!(model.derivative(0.0, &state, &mut []).is_err());
        assert!(model.observe(0.0, &[]).is_err());
        let mut invalid = state.clone();
        invalid[0] = f64::NAN;
        assert!(model.observe(0.0, &invalid).is_err());
        invalid[0] = f64::INFINITY;
        assert!(
            model
                .derivative(0.0, &invalid, &mut vec![0.0; state.len()])
                .is_err()
        );
        let mut p = model.parameters().clone();
        let id = &model.metadata().parameters[0].id;
        assert!(p.set_from_metadata(model.metadata(), id, f64::NAN).is_err());
        if kind.is_top() {
            let mut bad = state.clone();
            bad[..4].fill(0.0);
            assert!(model.observe(0.0, &bad).is_err());
            bad = state.clone();
            bad[0] *= 1.1;
            assert!(model.derivative(0.0, &bad, &mut [0.0; 7]).is_err());
            bad = state.clone();
            bad[4] = f64::MAX;
            assert!(model.derivative(0.0, &bad, &mut [0.0; 7]).is_err());
        } else {
            let mut bad = state.clone();
            bad[1] = f64::MAX;
            assert!(model.observe(0.0, &bad).is_err());
        }
    }
}

#[test]
fn default_heavy_top_ten_seconds_refines_with_bounded_norm_energy_and_vertical_momentum() {
    // The catalogue retains 10 s with dt=.002 (5000 steps). This checks its
    // numerical horizon separately from the runtime's retained-output budget.
    let model = RotationModel::new(RotationExperiment::HeavyTop).expect("default heavy top");
    let initial = model.initial_state().expect("initial");
    let initial_energy = value(&model, 0.0, &initial, "total_energy");
    let initial_lz = value(&model, 0.0, &initial, "angular_momentum_z");
    let mut coarse = initial.clone();
    let mut fine = initial.clone();
    let mut reference = initial;
    let mut max_quaternion_error = 0.0f64;
    let mut max_omega_error = 0.0f64;
    let mut max_position_error = 0.0f64;
    let mut max_fine_quaternion_error = 0.0f64;
    let mut max_norm_error = 0.0f64;
    let mut max_energy_error = 0.0f64;
    let mut max_lz_error = 0.0f64;
    for i in 0..5000 {
        coarse = Rk4
            .advance(&model, i as f64 * 0.002, &coarse, 0.002)
            .expect("coarse step")
            .state;
        for substep in 0..2 {
            fine = Rk4
                .advance(&model, (2 * i + substep) as f64 * 0.001, &fine, 0.001)
                .expect("fine step")
                .state;
        }
        for substep in 0..4 {
            reference = Rk4
                .advance(
                    &model,
                    (4 * i + substep) as f64 * 0.0005,
                    &reference,
                    0.0005,
                )
                .expect("reference step")
                .state;
        }
        let t = (i + 1) as f64 * 0.002;
        max_quaternion_error = max_quaternion_error.max(error(&coarse[..4], &reference[..4]));
        max_fine_quaternion_error =
            max_fine_quaternion_error.max(error(&fine[..4], &reference[..4]));
        max_omega_error = max_omega_error.max(error(&coarse[4..], &reference[4..]));
        max_norm_error = max_norm_error.max((quaternion_norm(&coarse[..4]) - 1.0).abs());
        max_energy_error = max_energy_error
            .max((value(&model, t, &coarse, "total_energy") - initial_energy).abs());
        max_lz_error =
            max_lz_error.max((value(&model, t, &coarse, "angular_momentum_z") - initial_lz).abs());
        let coarse_axis =
            quaternion_axes(unit_quaternion(&coarse[..4]).expect("coarse attitude"))[2];
        let reference_axis =
            quaternion_axes(unit_quaternion(&reference[..4]).expect("reference attitude"))[2];
        max_position_error = max_position_error.max(0.4 * error(&coarse_axis, &reference_axis));
    }
    eprintln!(
        "default 10s heavy top: max q={max_quaternion_error:.9e}, fine q={max_fine_quaternion_error:.9e}, omega={max_omega_error:.9e} rad/s, position={max_position_error:.9e} m, norm={max_norm_error:.9e}, energy={max_energy_error:.9e} J, Lz={max_lz_error:.9e} kg*m^2/s"
    );
    assert!(max_quaternion_error < 1e-6);
    assert!(max_omega_error < 1e-5);
    assert!(max_position_error < 1e-6);
    assert!(max_quaternion_error > 12.0 * max_fine_quaternion_error);
    assert!(max_norm_error < 1e-7);
    assert!(max_energy_error < 1e-6);
    assert!(max_lz_error < 1e-6);
}
