//! Implementer-authored analytical and finite-horizon regression tests.
//! Independent scientific review is a separate acceptance step.

use physica_core::{Dimension, OdeModel};
use physica_integrators::{Rk4, Stepper};

use super::{MechanicsExperiment as M, MechanicsModel};

fn customized(kind: M, values: &[(&str, f64)]) -> Box<dyn OdeModel> {
    let model = MechanicsModel::new(kind).expect("default model");
    let mut parameters = model.parameters().clone();
    for &(id, value) in values {
        parameters
            .set_from_metadata(model.metadata(), id, value)
            .expect("valid parameter");
    }
    model
        .with_parameters(parameters)
        .expect("valid model domain")
}

fn run(model: &dyn OdeModel, dt: f64, steps: usize) -> Vec<f64> {
    let mut state = model.initial_state().expect("initial state");
    for index in 0..steps {
        state = Rk4
            .advance(model, index as f64 * dt, &state, dt)
            .expect("finite numerical step")
            .state;
    }
    state
}

fn value(model: &dyn OdeModel, time: f64, state: &[f64], id: &str) -> f64 {
    model
        .observe(time, state)
        .expect("observations")
        .iter()
        .find(|v| v.id == id)
        .expect("observable")
        .value_si
}

#[test]
fn all_models_have_distinct_metadata_and_valid_finite_si_observations() {
    let mut ids = std::collections::BTreeSet::new();
    for kind in M::ALL {
        let model = MechanicsModel::new(kind).expect("model");
        assert!(ids.insert(model.metadata().id.clone()));
        assert_eq!(model.kind(), kind);
        assert!(!model.metadata().references.is_empty());
        assert!(!model.metadata().assumptions.is_empty());
        model
            .metadata()
            .validate_parameters(model.parameters())
            .expect("typed parameters");
        let state = model.initial_state().expect("state");
        assert_eq!(state.len(), model.metadata().state.len());
        let observations = model.observe(0.0, &state).expect("observations");
        let mut observable_ids = std::collections::BTreeSet::new();
        for observable in &observations {
            assert!(observable_ids.insert(observable.id.clone()));
            assert!(observable.value_si.is_finite());
        }
        for (id, dimension, unit) in [
            ("position_x", Dimension::LENGTH, "m"),
            ("position_y", Dimension::LENGTH, "m"),
            ("velocity_x", Dimension::velocity(), "m/s"),
            ("velocity_y", Dimension::velocity(), "m/s"),
            ("acceleration_x", Dimension::acceleration(), "m/s^2"),
            ("total_energy", Dimension::energy(), "J"),
        ] {
            let observable = observations
                .iter()
                .find(|v| v.id == id)
                .expect("canonical channel");
            assert_eq!(
                (observable.dimension, observable.unit.as_str()),
                (dimension, unit)
            );
        }
        let final_state = run(&model, 0.001, 100);
        assert!(final_state.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn projectile_matches_exact_uniform_acceleration_and_energy() {
    let model = MechanicsModel::new(M::Projectile).expect("model");
    let state = run(&model, 0.01, 100);
    for (actual, expected) in state
        .iter()
        .zip([4.0, 1.0 + 6.0 - 9.81 / 2.0, 4.0, 6.0 - 9.81])
    {
        assert!((actual - expected).abs() < 1e-12);
    }
    let initial = model.initial_state().expect("initial");
    assert!(
        (value(&model, 1.0, &state, "total_energy") - value(&model, 0.0, &initial, "total_energy"))
            .abs()
            < 1e-11
    );
    // y=0 is not a collision surface; the authored model is uninterrupted flight.
    assert!(run(&model, 0.01, 200)[1] < 0.0);
}

#[test]
fn linear_drag_matches_closed_form_and_fourth_order_refinement() {
    let model = customized(M::LinearDrag, &[("drag_coefficient", 1.5)]);
    let rate: f64 = 1.5;
    let t: f64 = 1.0;
    let decay = (-rate * t).exp();
    let exact = [
        4.0 * (1.0 - decay) / rate,
        1.0 + (6.0 + 9.81 / rate) * (1.0 - decay) / rate - 9.81 * t / rate,
        4.0 * decay,
        (6.0 + 9.81 / rate) * decay - 9.81 / rate,
    ];
    let error = |dt, steps| {
        run(model.as_ref(), dt, steps)
            .iter()
            .zip(exact)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
    };
    let coarse = error(0.05, 20);
    let fine = error(0.025, 40);
    assert!(fine < coarse / 14.0, "coarse={coarse}, fine={fine}");
    assert!(fine < 1e-7);
}

#[test]
fn quadratic_drag_vertical_fall_matches_tanh_reference() {
    let model = customized(
        M::QuadraticDrag,
        &[
            ("initial_y", 10.0),
            ("initial_velocity_x", 0.0),
            ("initial_velocity_y", 0.0),
            ("drag_coefficient", 0.5),
        ],
    );
    let vt: f64 = (9.81_f64 / 0.5).sqrt();
    let phase: f64 = 9.81 / vt;
    let state = run(model.as_ref(), 0.002, 500);
    assert!(state[0].abs() < 1e-14);
    assert!((state[3] + vt * phase.tanh()).abs() < 1e-9);
    assert!((state[1] - (10.0 - 2.0 * phase.cosh().ln())).abs() < 1e-9);
    let initial = model.initial_state().expect("initial");
    assert!(
        value(model.as_ref(), 1.0, &state, "total_energy")
            < value(model.as_ref(), 0.0, &initial, "total_energy")
    );
}

#[test]
fn inclined_plane_matches_newton_solution_and_rejects_stopping_domain() {
    let model = MechanicsModel::new(M::InclinedPlane).expect("model");
    let acceleration = 9.81 * (0.5_f64.sin() - 0.2 * 0.5_f64.cos());
    let state = run(&model, 0.01, 100);
    assert!((state[0] - 0.5 * acceleration).abs() < 1e-12);
    assert!((state[1] - acceleration).abs() < 1e-12);
    let initial = model.initial_state().expect("initial");
    let loss = 0.2 * 9.81 * 0.5_f64.cos() * state[0];
    assert!(
        (value(&model, 1.0, &state, "total_energy") - value(&model, 0.0, &initial, "total_energy")
            + loss)
            .abs()
            < 1e-11
    );
    let mut p = model.parameters().clone();
    p.set_from_metadata(model.metadata(), "friction_coefficient", 1.0)
        .expect("scalar box valid");
    assert!(model.with_parameters(p).is_err());
    assert!(model.derivative(0.0, &[0.0, -1.0], &mut [0.0; 2]).is_err());
}

#[test]
fn incline_limiting_slope_does_not_round_into_uphill_motion() {
    let model = customized(
        M::InclinedPlane,
        &[
            ("incline_angle", 0.6385122818436385),
            ("friction_coefficient", 0.7422339510685598),
            ("gravity", 29.926361694850186),
        ],
    );
    let state = run(model.as_ref(), 0.01, 10);
    assert!(state[0] >= 0.0);
    assert!(state[1] >= 0.0);
}

#[test]
fn atwood_matches_acceleration_tension_and_energy() {
    let model = MechanicsModel::new(M::Atwood).expect("model");
    let a = (1.5 - 1.0) * 9.81 / (1.5 + 1.0);
    let state = run(&model, 0.01, 100);
    assert!((state[0] - a / 2.0).abs() < 1e-12);
    assert!((state[1] - a).abs() < 1e-12);
    assert!((value(&model, 1.0, &state, "tension") - 2.0 * 1.5 * 9.81 / 2.5).abs() < 1e-12);
    assert!(value(&model, 1.0, &state, "total_energy").abs() < 1e-11);
}

#[test]
fn double_pendulum_equilibrium_rods_energy_and_finite_time_convergence() {
    let equilibrium = customized(
        M::DoublePendulum,
        &[("initial_angle_1", 0.0), ("initial_angle_2", 0.0)],
    );
    assert_eq!(run(equilibrium.as_ref(), 0.01, 100), [0.0; 4]);
    let model = customized(
        M::DoublePendulum,
        &[
            ("mass_1", 1.3),
            ("mass_2", 0.7),
            ("length_1", 0.8),
            ("length_2", 1.2),
        ],
    );
    let coarse = run(model.as_ref(), 0.01, 100);
    let fine = run(model.as_ref(), 0.005, 200);
    let reference = run(model.as_ref(), 0.0005, 2000);
    let error = |state: &[f64]| {
        state
            .iter()
            .zip(&reference)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
    };
    assert!(error(&fine) < error(&coarse) / 12.0);
    let x1 = value(model.as_ref(), 1.0, &fine, "position_x");
    let y1 = value(model.as_ref(), 1.0, &fine, "position_y");
    let x2 = value(model.as_ref(), 1.0, &fine, "position2_x");
    let y2 = value(model.as_ref(), 1.0, &fine, "position2_y");
    assert!((x1.hypot(y1) - 0.8).abs() < 1e-14);
    assert!(((x2 - x1).hypot(y2 - y1) - 1.2).abs() < 1e-14);
    let initial = model.initial_state().expect("initial");
    assert!(
        (value(model.as_ref(), 1.0, &fine, "total_energy")
            - value(model.as_ref(), 0.0, &initial, "total_energy"))
        .abs()
            < 1e-6
    );
}

#[test]
fn double_pendulum_acceleration_satisfies_independent_mass_matrix() {
    let model = customized(
        M::DoublePendulum,
        &[
            ("mass_1", 1.3),
            ("mass_2", 0.7),
            ("length_1", 0.8),
            ("length_2", 1.2),
        ],
    );
    let state: [f64; 4] = [0.7, -0.2, 0.6, -0.3];
    let mut derivative = [0.0; 4];
    model
        .derivative(0.0, &state, &mut derivative)
        .expect("derivative");
    let (s, c) = (state[0] - state[1]).sin_cos();
    let b1 = -2.0 * 9.81 * state[0].sin() - 0.7 * 1.2 * state[3].powi(2) * s;
    let b2 = -9.81 * state[1].sin() + 0.8 * state[2].powi(2) * s;
    assert!((2.0 * 0.8 * derivative[2] + 0.7 * 1.2 * c * derivative[3] - b1).abs() < 1e-12);
    assert!((0.8 * c * derivative[2] + 1.2 * derivative[3] - b2).abs() < 1e-12);
}

#[test]
fn coupled_oscillator_normal_modes_match_closed_forms() {
    for symmetric in [true, false] {
        let sign = if symmetric { 1.0 } else { -1.0 };
        let model = customized(M::CoupledOscillators, &[("initial_position_2", sign * 0.2)]);
        let omega = if symmetric { 2.0_f64 } else { 8.0_f64.sqrt() };
        let state = run(model.as_ref(), 0.005, 200);
        let q = 0.2 * omega.cos();
        let v = -0.2 * omega * omega.sin();
        for (actual, expected) in state.iter().zip([q, sign * q, v, sign * v]) {
            assert!((actual - expected).abs() < 1e-9);
        }
    }
}

#[test]
fn elastic_collision_matches_unequal_mass_exchange_momentum_and_energy() {
    let model = customized(
        M::ElasticCollision,
        &[("mass_1", 2.0), ("initial_velocity_2", -0.5)],
    );
    let state = run(model.as_ref(), 0.0001, 10000);
    // Elementary isolated elastic collision formulas, after finite contact ends.
    assert!(state[2].abs() < 2e-6, "state={state:?}");
    assert!((state[3] - 1.5).abs() < 2e-6, "state={state:?}");
    assert!((value(model.as_ref(), 1.0, &state, "momentum_x") - 1.5).abs() < 1e-11);
    assert!((value(model.as_ref(), 1.0, &state, "total_energy") - 1.125).abs() < 3e-6);
    assert_eq!(value(model.as_ref(), 1.0, &state, "contact_force"), 0.0);
    let mut p = model.parameters().clone();
    p.set_from_metadata(model.metadata(), "initial_position_2", -1.0)
        .expect("scalar box");
    assert!(model.with_parameters(p).is_err());
    assert!(
        model
            .derivative(0.0, &[0.5, -0.5, 1.0, -1.0], &mut [0.0; 4])
            .is_err()
    );
}

#[test]
fn derivative_boundaries_are_finite_transactional_and_dimension_checked() {
    for kind in M::ALL {
        let model = MechanicsModel::new(kind).expect("model");
        let state = model.initial_state().expect("state");
        let mut out = vec![123.0; state.len()];
        assert!(model.derivative(f64::NAN, &state, &mut out).is_err());
        assert!(out.iter().all(|value| *value == 123.0));
        assert!(model.derivative(0.0, &state[1..], &mut out).is_err());
        let mut bad = state.clone();
        bad[0] = f64::INFINITY;
        assert!(model.derivative(0.0, &bad, &mut out).is_err());
        assert!(out.iter().all(|value| *value == 123.0));
        assert!(model.derivative(0.0, &state, &mut []).is_err());
        assert!(model.observe(0.0, &bad).is_err());
        let mut metadata = model.metadata().clone();
        metadata.parameters[0].dimension = Dimension::TIME;
        assert!(
            model
                .with_parameters(metadata.default_parameters())
                .is_err()
        );
    }
}

#[test]
fn mechanical_capability_explicitly_excludes_velocity_coupled_verlet() {
    for kind in M::ALL {
        let model = MechanicsModel::new(kind).expect("model");
        let capability = model.mechanical_system().expect("mechanical state");
        assert_eq!(
            capability.degrees_of_freedom * 2,
            model.metadata().state.len()
        );
        assert_eq!(
            capability.velocity_independent,
            matches!(
                kind,
                M::Projectile | M::Atwood | M::CoupledOscillators | M::ElasticCollision
            )
        );
    }
}

#[test]
fn analytical_observations_match_initial_conditions_and_numerical_trajectories() {
    for kind in [M::Projectile, M::LinearDrag, M::InclinedPlane, M::Atwood] {
        let model = MechanicsModel::new(kind).expect("model");
        for (time, state) in [
            (0.0, model.initial_state().expect("initial")),
            (0.4, run(&model, 0.001, 400)),
        ] {
            let observed = model.observe(time, &state).expect("observations");
            let mut count = 0;
            for reference in observed.iter().filter(|o| o.id.starts_with("reference_")) {
                let channel = reference.id.strip_prefix("reference_").expect("prefix");
                let simulated = observed
                    .iter()
                    .find(|o| o.id == channel)
                    .expect("paired channel");
                assert_eq!(reference.dimension, simulated.dimension);
                assert_eq!(reference.unit, simulated.unit);
                assert!(
                    (reference.value_si - simulated.value_si).abs() < 1e-10,
                    "{kind:?} t={time} {}",
                    reference.id
                );
                count += 1;
            }
            assert_eq!(count, if kind == M::Atwood { 8 } else { 4 });
        }
    }
}

#[test]
fn linear_drag_reference_resolves_zero_and_small_coefficient_limits() {
    let t: f64 = 1.0;
    for coefficient in [0.0, 1e-16, 1e-10, 1e-4] {
        let model = customized(M::LinearDrag, &[("drag_coefficient", coefficient)]);
        let state = model.initial_state().expect("initial state");
        let z = coefficient * t;
        // Independent leading expansion with an error below 5e-13 at this
        // largest z; checks cancellation-sensitive gravitational displacement.
        let expected_y = 1.0 + 6.0 * t * (1.0 - z / 2.0 + z * z / 6.0)
            - 9.81 * t * t * (0.5 - z / 6.0 + z * z / 24.0);
        assert!(
            (value(model.as_ref(), t, &state, "reference_position_y") - expected_y).abs() < 5e-13
        );
    }
}

#[test]
fn overflowing_intermediates_fail_without_partial_derivative_output() {
    for kind in [M::QuadraticDrag, M::DoublePendulum, M::CoupledOscillators] {
        let model = MechanicsModel::new(kind).expect("model");
        let state = [1e308, -1e308, 1e308, 1e308];
        let mut output = [123.0; 4];
        assert!(model.derivative(0.0, &state, &mut output).is_err());
        assert_eq!(output, [123.0; 4]);
        assert!(model.observe(0.0, &state).is_err());
    }
}
