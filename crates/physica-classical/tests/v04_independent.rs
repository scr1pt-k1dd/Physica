//! Independently authored 0.4 physical reference regressions. Numerical constants
//! come from .planning/reports/v04-science-reference.py, derived separately from
//! production equations/helpers. All fixtures are simulated canonical SI data.
use physica_classical::{FrameExperiment, FrameModel};
use physica_core::{Dimension, Observable, OdeModel};
use physica_integrators::{Rk4, Stepper};

fn configured(model: &dyn OdeModel, values: &[(&str, f64)]) -> Box<dyn OdeModel> {
    let mut p = model.parameters().clone();
    for &(id, value) in values {
        p.set_from_metadata(model.metadata(), id, value)
            .expect("fixture parameter");
    }
    model
        .with_parameters(p)
        .expect("independent fixture domain")
}
fn evolved(model: &dyn OdeModel, time: f64, steps: usize) -> Vec<f64> {
    let mut state = model.initial_state().expect("fixture initial state");
    let dt = time / steps as f64;
    for i in 0..steps {
        state = Rk4
            .advance(model, i as f64 * dt, &state, dt)
            .expect("finite fixture step")
            .state;
    }
    state
}
fn observation<'a>(values: &'a [Observable], id: &str) -> &'a Observable {
    values
        .iter()
        .find(|v| v.id == id)
        .expect("required physical channel")
}
fn close(actual: &[f64], expected: &[f64], tolerance: f64) {
    assert_eq!(actual.len(), expected.len());
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert!(
            a.is_finite() && (a - b).abs() <= tolerance,
            "component {i}: actual {a}, expected {b}, tolerance {tolerance}"
        );
    }
}

#[test]
fn platform_matches_independently_rotated_straight_inertial_line() {
    let base = FrameModel::new(FrameExperiment::Coriolis).expect("model");
    let model = configured(
        &base,
        &[
            ("initial_x", 0.4),
            ("initial_y", -0.2),
            ("initial_velocity_x", 0.3),
            ("initial_velocity_y", 0.5),
            ("rotation_rate", 0.7),
        ],
    );
    let state = evolved(&*model, 0.37, 74);
    close(
        &state,
        &[
            0.5667203960336626,
            -0.05849609148865004,
            0.584146175312493,
            0.24458987687103084,
        ],
        1e-10,
    );
    let values = model.observe(0.37, &state).expect("observe");
    close(
        &[
            observation(&values, "acceleration_x").value_si,
            observation(&values, "acceleration_y").value_si,
        ],
        &[0.6201188216759379, -0.8464677302669287],
        1e-10,
    );
    // Inertial initial v=(.3+.14,.5+.28)=(.44,.78): this check uses no model reference channel.
    close(
        &[
            observation(&values, "inertial_position_x").value_si,
            observation(&values, "inertial_position_y").value_si,
        ],
        &[0.5628, 0.0886],
        1e-10,
    );
}

#[test]
fn foucault_matches_independent_complex_ephemeris_and_southern_reflection() {
    let base = FrameModel::new(FrameExperiment::Foucault).expect("model");
    for sign in [-1.0, 1.0] {
        let model = configured(
            &base,
            &[
                ("length", 20.0),
                ("gravity", 80.0),
                ("earth_rotation_rate", 0.2),
                ("latitude", sign * 0.75_f64.asin()),
                ("initial_x", 1.0),
                ("initial_y", sign * 0.2),
                ("initial_velocity_x", 0.1),
                ("initial_velocity_y", -sign * 0.3),
            ],
        );
        let state = evolved(&*model, 0.37, 74);
        close(
            &state,
            &[
                0.7648553084249756,
                sign * 0.054524751807156,
                -1.3148283341670506,
                -sign * 0.42346202442428266,
            ],
            2e-10,
        );
        let values = model.observe(0.37, &state).expect("observations");
        let precession = observation(&values, "precession_rate");
        assert_eq!(precession.dimension, Dimension::inverse_time());
        assert_eq!(precession.unit, "rad/s");
        close(&[precession.value_si], &[-sign * 0.15], 1e-15);
        // Exact linear-model energy is .5*(v0²+4*r0²)=2.13 J, not a solver guarantee.
        close(
            &[observation(&values, "total_energy").value_si],
            &[2.13],
            1e-9,
        );
    }
}

#[test]
fn gravity_circular_orbit_and_hyperbolic_ephemeris_match_separate_reference_values() {
    use physica_classical::{GravityExperiment, GravityModel};
    let base = GravityModel::new(GravityExperiment::Kepler).expect("model");
    let speed = (3.7_f64 / 2.3).sqrt();
    let model = configured(
        &base,
        &[
            ("gravitational_constant", 1e-7),
            ("mass_1", 2e7),
            ("mass_2", 1.7e7),
            ("initial_x", 2.3),
            ("initial_y", 0.0),
            ("initial_velocity_x", 0.0),
            ("initial_velocity_y", speed),
        ],
    );
    let state = evolved(&*model, 0.37, 74);
    close(
        &state,
        &[
            2.2522896844888374,
            0.46603774218959093,
            -0.25699826864729525,
            1.2420336316244442,
        ],
        3e-11,
    );
    let values = model.observe(0.37, &state).expect("observations");
    close(
        &[observation(&values, "osculating_period").value_si],
        &[11.393856891446429],
        2e-10,
    );
    close(
        &[observation(&values, "specific_orbital_energy").value_si],
        &[-0.8043478260869567],
        1e-11,
    );
    // Barycentric coordinates are distinct from the relative state, preserving mass ratio.
    close(
        &[
            observation(&values, "position_x").value_si,
            observation(&values, "position2_x").value_si,
        ],
        &[-1.7 / 3.7 * state[0], 2.0 / 3.7 * state[0]],
        1e-14,
    );

    let base = GravityModel::new(GravityExperiment::Scattering).expect("model");
    let model = configured(
        &base,
        &[
            ("gravitational_constant", 1e-7),
            ("mass_1", 2e7),
            ("mass_2", 3e7),
            ("initial_x", 1.7),
            ("initial_y", 0.0),
            ("initial_velocity_x", 0.0),
            ("initial_velocity_y", 2.586958241096379),
        ],
    );
    let state = evolved(&*model, 0.37, 148);
    close(
        &state,
        &[
            1.5876139153111717,
            0.9366825153560085,
            -0.5777225075818104,
            2.4292344638012473,
        ],
        1e-11,
    );
    let values = model.observe(0.37, &state).expect("observations");
    for (id, expected, tolerance) in [
        ("asymptotic_speed", 0.9, 1e-10),
        ("asymptotic_deflection", 1.8023853901604192, 1e-10),
        ("impact_parameter", 4.886476677626493, 5e-10),
    ] {
        close(&[observation(&values, id).value_si], &[expected], tolerance);
    }
}

#[test]
fn unequal_mass_equilateral_three_body_solution_and_reciprocity_are_independent() {
    use physica_classical::{GravityExperiment, GravityModel};
    let base = GravityModel::new(GravityExperiment::ThreeBody).expect("model");
    // G'=2e-7, m'=(2,3,4)e6 yields the same accelerations as G=.2, m=(2,3,4).
    let values = [
        ("gravitational_constant", 2e-7),
        ("mass_1", 2e6),
        ("mass_2", 3e6),
        ("mass_3", 4e6),
        ("initial_position_1_x", -1.5000000000000002),
        ("initial_position_1_y", -1.0392304845413265),
        ("initial_position_2_x", 1.2),
        ("initial_position_2_y", -1.0392304845413265),
        ("initial_position_3_x", -0.15000000000000013),
        ("initial_position_3_y", 1.299038105676658),
        ("initial_velocity_1_x", 0.31426968052735443),
        ("initial_velocity_1_y", -0.45360921162651446),
        ("initial_velocity_2_x", 0.31426968052735443),
        ("initial_velocity_2_y", 0.3628873693012115),
        ("initial_velocity_3_x", -0.39283710065919303),
        ("initial_velocity_3_y", -0.04536092116265148),
    ];
    let model = configured(&base, &values);
    let initial = model.initial_state().expect("initial");
    let mut derivative = vec![0.0; 12];
    model
        .derivative(0.0, &initial, &mut derivative)
        .expect("derivative");
    close(
        &derivative[6..],
        &[
            0.13717421124828533,
            0.09503708134808654,
            -0.10973936899862824,
            0.09503708134808654,
            0.013717421124828537,
            -0.11879635168510819,
        ],
        1e-15,
    );
    for axis in 0..2 {
        let force =
            2e6 * derivative[6 + axis] + 3e6 * derivative[8 + axis] + 4e6 * derivative[10 + axis];
        assert!(force.abs() < 2e-10, "net reciprocal force={force}");
    }
    let final_state = evolved(&*model, 0.7, 140);
    let angle = 0.30240614108434294_f64 * 0.7;
    for body in 0..3 {
        let x = initial[2 * body];
        let y = initial[2 * body + 1];
        close(
            &final_state[2 * body..2 * body + 2],
            &[
                x * angle.cos() - y * angle.sin(),
                x * angle.sin() + y * angle.cos(),
            ],
            2e-12,
        );
    }
}

#[test]
fn restricted_l4_jacobi_reference_keeps_physical_units_and_velocity_signs() {
    use physica_classical::{GravityExperiment, GravityModel};
    let base = GravityModel::new(GravityExperiment::RestrictedThreeBody).expect("model");
    let model = configured(
        &base,
        &[
            ("gravitational_constant", 2e-7),
            ("mass_1", 2e6),
            ("mass_2", 3e6),
            ("primary_separation", 2.7),
            ("initial_x", -0.27),
            ("initial_y", 2.3382685902179845),
            ("initial_velocity_x", 0.0),
            ("initial_velocity_y", 0.0),
        ],
    );
    let initial = model.initial_state().expect("initial");
    let mut derivative = [0.0; 4];
    model
        .derivative(0.0, &initial, &mut derivative)
        .expect("derivative");
    close(&derivative, &[0.0; 4], 1e-16);
    let values = model.observe(0.0, &initial).expect("observations");
    let jacobi = observation(&values, "jacobi_constant");
    assert_eq!(jacobi.dimension, Dimension([2, 0, -2, 0, 0, 0, 0]));
    assert_eq!(jacobi.unit, "m^2/s^2");
    close(&[jacobi.value_si], &[1.0222222222222221], 1e-15);
    let mut moving = initial.clone();
    moving[2] = 0.2;
    moving[3] = 0.3;
    model
        .derivative(0.0, &moving, &mut derivative)
        .expect("moving derivative");
    close(
        &derivative[2..],
        &[0.6 * 0.22540022942599428, -0.4 * 0.22540022942599428],
        1e-16,
    );
}

#[test]
fn spatial_principal_axes_and_world_inertia_match_independent_euler_matrix() {
    use physica_classical::{RotationExperiment, RotationModel};
    let base = RotationModel::new(RotationExperiment::EulerTop).expect("model");
    let model = configured(
        &base,
        &[
            ("inertia_1", 2.0),
            ("inertia_2", 3.0),
            ("inertia_3", 4.0),
            ("initial_roll", 0.4),
            ("initial_pitch", -0.3),
            ("initial_yaw", 0.7),
        ],
    );
    let state = model.initial_state().expect("initial");
    let values = model.observe(0.0, &state).expect("observations");
    let mut axes = [[0.0; 3]; 3];
    for (i, axis) in axes.iter_mut().enumerate() {
        for (j, name) in ["x", "y", "z"].iter().enumerate() {
            let value = observation(&values, &format!("body_axis{}_{name}", i + 1));
            assert_eq!(value.dimension, Dimension::DIMENSIONLESS);
            assert_eq!(value.unit, "1");
            axis[j] = value.value_si;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let product = (0..3).map(|k| axes[i][k] * axes[j][k]).sum::<f64>();
            close(&[product], &[if i == j { 1.0 } else { 0.0 }], 1e-14);
        }
    }
    let determinant = axes[0][0] * (axes[1][1] * axes[2][2] - axes[1][2] * axes[2][1])
        - axes[0][1] * (axes[1][0] * axes[2][2] - axes[1][2] * axes[2][0])
        + axes[0][2] * (axes[1][0] * axes[2][1] - axes[1][1] * axes[2][0]);
    close(&[determinant], &[1.0], 1e-14);
    let expected = [
        2.467926434338439,
        -0.46989297908673966,
        -0.17837065446027453,
        2.845140962049825,
        -0.5982511984314554,
        3.686932603611735,
    ];
    for (id, expected) in ["xx", "xy", "xz", "yy", "yz", "zz"].iter().zip(expected) {
        let value = observation(&values, &format!("inertia_{id}"));
        assert_eq!(value.dimension, Dimension([2, 1, 0, 0, 0, 0, 0]));
        assert_eq!(value.unit, "kg*m^2");
        close(&[value.value_si], &[expected], 2e-14);
    }
}

#[test]
fn rolling_geometry_obeys_zero_contact_speed_with_static_friction_and_center_momentum() {
    use physica_classical::{RotationExperiment, RotationModel};
    let base = RotationModel::new(RotationExperiment::RollingBody).expect("model");
    let model = configured(
        &base,
        &[
            ("mass", 2.0),
            ("radius", 0.4),
            ("incline_angle", 0.35),
            ("inertia_ratio", 0.5),
            ("initial_velocity", -0.3),
        ],
    );
    let state = evolved(&*model, 0.7, 70);
    let values = model.observe(0.7, &state).expect("observations");
    let speed = state[1];
    let omega = observation(&values, "angular_velocity").value_si;
    let tangent = [0.35_f64.cos(), 0.0, -0.35_f64.sin()];
    let normal = [0.35_f64.sin(), 0.0, 0.35_f64.cos()];
    let v = [
        observation(&values, "velocity_x").value_si,
        observation(&values, "velocity_y").value_si,
        observation(&values, "velocity_z").value_si,
    ];
    // ey cross (-r*n) = (-r*nz,0,+r*nx); contact has no velocity relative to plane.
    close(
        &[
            v[0] - 0.4 * omega * normal[2],
            v[1],
            v[2] + 0.4 * omega * normal[0],
        ],
        &[0.0; 3],
        1e-14,
    );
    close(&v, &[speed * tangent[0], 0.0, speed * tangent[2]], 1e-14);
    close(
        &[observation(&values, "angular_momentum_y").value_si],
        &[0.5 * 2.0 * 0.4 * 0.4 * omega],
        1e-14,
    );
    let normal_force = observation(&values, "normal_force").value_si;
    let friction = observation(&values, "static_friction_force").value_si;
    close(&[normal_force], &[2.0 * 9.81 * 0.35_f64.cos()], 1e-14);
    close(&[friction], &[2.242551660758652], 1e-14);
}

#[test]
fn heavy_top_ten_second_default_step_matches_separate_high_precision_reference() {
    use physica_classical::{RotationExperiment, RotationModel};
    let base = RotationModel::new(RotationExperiment::HeavyTop).expect("model");
    let model = configured(
        &base,
        &[
            ("inertia_1", 0.3),
            ("inertia_2", 0.3),
            ("inertia_3", 0.1),
            ("mass", 1.0),
            ("length", 0.4),
            ("gravity", 9.81),
            ("initial_roll", 0.0),
            ("initial_pitch", 0.4),
            ("initial_yaw", 0.0),
            ("initial_omega_1", 0.1),
            ("initial_omega_2", 0.2),
            ("initial_omega_3", 20.0),
        ],
    );
    let state = evolved(&*model, 10.0, 5000);
    // Independently authored 40-digit Decimal/quaternion-product reference,
    // h=.00025 vs .0005 differs <=1.69e-9 across all seven state components.
    // These finite-time budgets allow the declared h=.002 educational preset's
    // truncation error; they are not a global accuracy or conservation promise.
    close(
        &state[..4],
        &[
            -0.6239351116503009,
            0.015093621078130742,
            0.2390054746772392,
            -0.7438773703553665,
        ],
        8e-7,
    );
    close(
        &state[4..],
        &[-0.466_442_448_940_340_8, -0.876_364_130_202_344, 20.0],
        3e-6,
    );
    let values = model
        .observe(10.0, &state)
        .expect("finite ten-second observations");
    close(
        &[observation(&values, "quaternion_norm").value_si],
        &[1.0],
        5e-9,
    );
}
