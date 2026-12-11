use super::*;
use physica_integrators::{Rk4, Stepper};

fn edited(kind: GravityExperiment, values: &[(&str, f64)]) -> Box<dyn OdeModel> {
    let model = GravityModel::new(kind).expect("default model");
    let mut parameters = model.parameters().clone();
    for (key, value) in values {
        parameters
            .set_from_metadata(model.metadata(), key, *value)
            .expect("typed parameter");
    }
    model
        .with_parameters(parameters)
        .expect("supported physical domain")
}
fn integrate(model: &dyn OdeModel, end: f64, steps: usize) -> Vec<f64> {
    let dt = end / steps as f64;
    let mut state = model.initial_state().expect("initial state");
    for i in 0..steps {
        state = Rk4
            .advance(model, i as f64 * dt, &state, dt)
            .expect("valid finite step")
            .state;
    }
    state
}
fn value(values: &[Observable], id: &str) -> f64 {
    values
        .iter()
        .find(|o| o.id == id)
        .expect("observable")
        .value_si
}
fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "actual={actual:.16e}, expected={expected:.16e}, tolerance={tolerance}"
    );
}

#[test]
fn all_defaults_have_finite_typed_geometry_and_honest_solver_capability() {
    for kind in GravityExperiment::ALL {
        let model = GravityModel::new(kind).expect("default");
        let state = model.initial_state().expect("state");
        let values = model.observe(0.0, &state).expect("observations");
        assert!(values.iter().all(|o| o.value_si.is_finite()));
        let unique: std::collections::BTreeSet<_> = values.iter().map(|o| &o.id).collect();
        assert_eq!(unique.len(), values.len());
        for id in [
            "position_x",
            "position_y",
            "position_z",
            "position2_x",
            "position2_z",
        ] {
            let o = values.iter().find(|o| o.id == id).expect("spatial point");
            assert_eq!(o.dimension, Dimension::LENGTH);
            assert_eq!(o.unit, "m");
        }
        assert_eq!(
            model
                .mechanical_system()
                .expect("mechanical")
                .velocity_independent,
            kind != GravityExperiment::RestrictedThreeBody
        );
        let mut derivative = vec![0.0; state.len()];
        model
            .derivative(0.0, &state, &mut derivative)
            .expect("derivative");
        assert!(derivative.iter().all(|x| x.is_finite()));
    }
}

#[test]
fn circular_kepler_period_and_reference_converge_at_fourth_order() {
    let mu = G_DEFAULT * 1.1e11;
    let radius: f64 = 10.0;
    let speed = (mu / radius).sqrt();
    let model = edited(GravityExperiment::Kepler, &[("initial_velocity_y", speed)]);
    let period = std::f64::consts::TAU * (radius.powi(3) / mu).sqrt();
    let state = model.initial_state().expect("state");
    let values = model.observe(0.0, &state).expect("values");
    near(value(&values, "osculating_period"), period, 1e-12);
    let error = |steps| {
        let s = integrate(&*model, period, steps);
        (s[0] - radius).hypot(s[1])
    };
    let coarse = error(100);
    let fine = error(200);
    assert!(
        coarse / fine > 15.0 && coarse / fine < 20.0,
        "coarse={coarse}, fine={fine}"
    );
    assert!(fine < 2e-5);
    let final_state = integrate(&*model, 0.37 * period, 300);
    let values = model.observe(0.37 * period, &final_state).expect("values");
    for suffix in ["", "2"] {
        for axis in ["x", "y"] {
            near(
                value(&values, &format!("position{suffix}_{axis}")),
                value(&values, &format!("reference_position{suffix}_{axis}")),
                2e-7,
            );
        }
    }
}

#[test]
fn elliptical_anomaly_reference_handles_nonperiapsis_and_clockwise_orientation() {
    // a=10, e=0.4, E=0.8; independent parametric ellipse, rotated by 0.6.
    let mu = G_DEFAULT * 1.1e11;
    let (a, e, anomaly, angle) = (10.0_f64, 0.4_f64, 0.8_f64, 0.6_f64);
    let b = (1.0 - e * e).sqrt();
    let n = (mu / a.powi(3)).sqrt();
    let rate = n / (1.0 - e * anomaly.cos());
    for direction in [-1.0, 1.0] {
        let transform = |x: f64, y: f64| {
            [
                x * angle.cos() - direction * y * angle.sin(),
                x * angle.sin() + direction * y * angle.cos(),
            ]
        };
        let r = transform(a * (anomaly.cos() - e), a * b * anomaly.sin());
        let v = transform(-a * anomaly.sin() * rate, a * b * anomaly.cos() * rate);
        let model = edited(
            GravityExperiment::Kepler,
            &[
                ("initial_x", r[0]),
                ("initial_y", r[1]),
                ("initial_velocity_x", v[0]),
                ("initial_velocity_y", v[1]),
            ],
        );
        let initial = model.initial_state().expect("initial");
        let obs = model.observe(0.0, &initial).expect("initial reference");
        near(value(&obs, "eccentricity"), e, 2e-15);
        near(
            value(&obs, "position2_x"),
            value(&obs, "reference_position2_x"),
            1e-13,
        );
        near(
            value(&obs, "velocity2_y"),
            value(&obs, "reference_velocity2_y"),
            1e-13,
        );
        let end = 4.0;
        let final_state = integrate(&*model, end, 400);
        let obs = model.observe(end, &final_state).expect("final reference");
        near(
            value(&obs, "position2_x"),
            value(&obs, "reference_position2_x"),
            2e-10,
        );
        near(
            value(&obs, "position2_y"),
            value(&obs, "reference_position2_y"),
            2e-10,
        );
    }
}

#[test]
fn scattering_matches_hyperbolic_reference_and_asymptotic_formula() {
    let model = GravityModel::new(GravityExperiment::Scattering).expect("model");
    let initial = model.initial_state().expect("initial");
    let r = norm([initial[0], initial[1]]);
    let mu = G_DEFAULT * 1.1e11;
    let epsilon = 0.5 * (initial[2] * initial[2] + initial[3] * initial[3]) - mu / r;
    let h = initial[0] * initial[3] - initial[1] * initial[2];
    let e = (1.0 + 2.0 * epsilon * h * h / (mu * mu)).sqrt();
    let obs = model.observe(0.0, &initial).expect("observations");
    near(value(&obs, "eccentricity"), e, 2e-15);
    near(
        value(&obs, "asymptotic_speed"),
        (2.0 * epsilon).sqrt(),
        1e-15,
    );
    near(
        value(&obs, "asymptotic_deflection"),
        2.0 * (1.0 / e).asin(),
        2e-15,
    );
    near(
        value(&obs, "impact_parameter"),
        h.abs() / (2.0 * epsilon).sqrt(),
        1e-14,
    );
    let final_state = integrate(&model, 20.0, 4000);
    let obs = model
        .observe(20.0, &final_state)
        .expect("final observations");
    for axis in ["x", "y"] {
        near(
            value(&obs, &format!("position2_{axis}")),
            value(&obs, &format!("reference_position2_{axis}")),
            1e-8,
        );
        near(
            value(&obs, &format!("velocity2_{axis}")),
            value(&obs, &format!("reference_velocity2_{axis}")),
            1e-8,
        );
    }
    near(
        value(&obs, "asymptotic_deflection"),
        2.0 * (1.0 / e).asin(),
        1e-9,
    );
}

#[test]
fn scattering_reference_handles_rotated_outgoing_and_clockwise_initial_states() {
    // Independent hyperbolic parametrization: a=4, e=2, H=+/-0.6.
    let mu = G_DEFAULT * 1.1e11;
    let (a, e, angle) = (4.0_f64, 2.0_f64, 1.2_f64);
    let b = (e * e - 1.0).sqrt();
    let n = (mu / a.powi(3)).sqrt();
    for anomaly in [-0.6_f64, 0.6_f64] {
        for direction in [-1.0, 1.0] {
            let transform = |x: f64, y: f64| {
                [
                    x * angle.cos() - direction * y * angle.sin(),
                    x * angle.sin() + direction * y * angle.cos(),
                ]
            };
            let rate = n / (e * anomaly.cosh() - 1.0);
            let r = transform(a * (e - anomaly.cosh()), a * b * anomaly.sinh());
            let v = transform(-a * anomaly.sinh() * rate, a * b * anomaly.cosh() * rate);
            let model = edited(
                GravityExperiment::Scattering,
                &[
                    ("initial_x", r[0]),
                    ("initial_y", r[1]),
                    ("initial_velocity_x", v[0]),
                    ("initial_velocity_y", v[1]),
                ],
            );
            let state = model.initial_state().expect("initial");
            let values = model.observe(0.0, &state).expect("values");
            near(
                value(&values, "position2_x"),
                value(&values, "reference_position2_x"),
                1e-13,
            );
            near(
                value(&values, "velocity2_y"),
                value(&values, "reference_velocity2_y"),
                1e-13,
            );
            let final_state = integrate(&*model, 3.0, 300);
            let obs = model.observe(3.0, &final_state).expect("observations");
            near(
                value(&obs, "position2_x"),
                value(&obs, "reference_position2_x"),
                1e-10,
            );
            near(
                value(&obs, "position2_y"),
                value(&obs, "reference_position2_y"),
                1e-10,
            );
        }
    }
}

#[test]
fn three_body_reciprocity_and_equilateral_rotation_reference() {
    let model = GravityModel::new(GravityExperiment::ThreeBody).expect("model");
    let initial = model.initial_state().expect("state");
    let n = (3.0 * G_DEFAULT * 1e11 / (75.0_f64.sqrt().powi(3))).sqrt();
    let final_state = integrate(&model, 10.0, 1000);
    for i in 0..3 {
        let theta = n * 10.0;
        let expected = [
            initial[2 * i] * theta.cos() - initial[2 * i + 1] * theta.sin(),
            initial[2 * i] * theta.sin() + initial[2 * i + 1] * theta.cos(),
        ];
        near(final_state[2 * i], expected[0], 1e-10);
        near(final_state[2 * i + 1], expected[1], 1e-10);
    }
    let mut parameters = model.parameters().clone();
    parameters
        .set_from_metadata(model.metadata(), "mass_2", 3e10)
        .expect("mass");
    parameters
        .set_from_metadata(model.metadata(), "mass_3", 2e11)
        .expect("mass");
    let unequal = model.with_parameters(parameters).expect("unequal");
    let mut derivative = vec![0.0; 12];
    unequal
        .derivative(0.0, &initial, &mut derivative)
        .expect("derivative");
    for axis in 0..2 {
        let sum = 1e11 * derivative[6 + axis]
            + 3e10 * derivative[8 + axis]
            + 2e11 * derivative[10 + axis];
        assert!(sum.abs() < 1e-5, "net reciprocal force={sum}");
    }
    let obs = model.observe(10.0, &final_state).expect("observations");
    near(value(&obs, "barycenter_x"), 0.0, 1e-13);
    near(value(&obs, "barycenter_y"), 0.0, 1e-13);
    near(value(&obs, "momentum_x"), 0.0, 1e-3);
    near(value(&obs, "momentum_y"), 0.0, 1e-3);
}

#[test]
fn restricted_three_body_l4_is_equilibrium_in_physical_units() {
    let x = 4.0;
    let y = 75.0_f64.sqrt();
    let model = edited(
        GravityExperiment::RestrictedThreeBody,
        &[("initial_x", x), ("initial_y", y)],
    );
    let state = model.initial_state().expect("state");
    let mut derivative = vec![0.0; 4];
    model
        .derivative(0.0, &state, &mut derivative)
        .expect("derivative");
    assert!(derivative.iter().all(|x| x.abs() < 1e-16), "{derivative:?}");
    let final_state = integrate(&*model, 10.0, 500);
    near(final_state[0], x, 1e-12);
    near(final_state[1], y, 1e-12);
    let obs = model.observe(0.0, &state).expect("observations");
    let n = (G_DEFAULT * 1e11 / 1000.0).sqrt();
    let exact = n * n * (x * x + y * y) + 2.0 * G_DEFAULT * 1e11 / 10.0;
    near(value(&obs, "jacobi_constant"), exact, 1e-15);
}

#[test]
fn restricted_coriolis_sign_and_jacobi_finite_time_convergence() {
    let model = GravityModel::new(GravityExperiment::RestrictedThreeBody).expect("model");
    let initial = model.initial_state().expect("state");
    let mut stationary = vec![0.0; 4];
    model
        .derivative(0.0, &initial, &mut stationary)
        .expect("derivative");
    let mut moving = initial.clone();
    moving[2] = 0.3;
    moving[3] = -0.2;
    let mut derivative = vec![0.0; 4];
    model
        .derivative(0.0, &moving, &mut derivative)
        .expect("derivative");
    let n = (G_DEFAULT * 1e11 / 1000.0).sqrt();
    near(derivative[2] - stationary[2], -0.4 * n, 1e-16);
    near(derivative[3] - stationary[3], -0.6 * n, 1e-16);
    let c0 = value(
        &model.observe(0.0, &initial).expect("obs"),
        "jacobi_constant",
    );
    let end = 20.0;
    let error = |steps| {
        let s = integrate(&model, end, steps);
        (value(&model.observe(end, &s).expect("obs"), "jacobi_constant") - c0).abs()
    };
    let coarse = error(40);
    let fine = error(80);
    assert!(fine < coarse / 10.0, "coarse={coarse}, fine={fine}");
    assert!(fine < 1e-9);
}

#[test]
fn rejects_singular_nonfinite_dimensions_and_wrong_orbital_branches_transactionally() {
    for kind in GravityExperiment::ALL {
        let model = GravityModel::new(kind).expect("model");
        let initial = model.initial_state().expect("state");
        let mut bad = initial.clone();
        bad[0] = f64::NAN;
        assert!(model.observe(0.0, &bad).is_err());
        assert!(model.observe(f64::INFINITY, &initial).is_err());
        assert!(model.derivative(0.0, &initial, &mut []).is_err());
        assert!(model.observe(0.0, &[]).is_err());
        let mut collision = initial.clone();
        match kind {
            GravityExperiment::Kepler | GravityExperiment::Scattering => {
                collision[0] = 0.0;
                collision[1] = 0.0;
            }
            GravityExperiment::ThreeBody => {
                collision[2] = collision[0];
                collision[3] = collision[1];
            }
            GravityExperiment::RestrictedThreeBody => {
                let (_, primaries) = model.rotating_geometry().expect("rotating geometry");
                collision[0] = primaries[1];
                collision[1] = 0.0;
            }
        }
        let mut output = vec![123.0; initial.len()];
        assert!(model.derivative(0.0, &collision, &mut output).is_err());
        assert!(output.iter().all(|v| *v == 123.0));
        assert!(model.observe(0.0, &collision).is_err());
        let mut overflow = initial.clone();
        let velocity_index = overflow.len() / 2;
        overflow[velocity_index] = f64::MAX;
        assert!(model.observe(0.0, &overflow).is_err());
        let mut parameters = model.parameters().clone();
        parameters
            .set_from_metadata(model.metadata(), "minimum_separation", 1e5)
            .expect("metadata range");
        assert!(model.with_parameters(parameters).is_err());
        assert_eq!(model.initial_state().expect("unchanged"), initial);
    }
    for (kind, key, value) in [
        (GravityExperiment::Kepler, "initial_velocity_y", 2.0),
        (GravityExperiment::Scattering, "initial_velocity_x", 0.1),
        (GravityExperiment::Scattering, "initial_y", 0.0),
        (GravityExperiment::Kepler, "initial_velocity_y", 0.0),
    ] {
        let model = GravityModel::new(kind).expect("model");
        let mut parameters = model.parameters().clone();
        parameters
            .set_from_metadata(model.metadata(), key, value)
            .expect("typed");
        assert!(model.with_parameters(parameters).is_err(), "{kind:?} {key}");
    }
    let model = GravityModel::new(GravityExperiment::Kepler).expect("model");
    let mut state = model.initial_state().expect("state");
    state[0] = 0.01;
    state[1] = 0.0;
    assert!(model.observe(0.0, &state).is_err());
}
