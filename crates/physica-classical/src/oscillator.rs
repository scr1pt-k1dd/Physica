//! Ideal horizontal Hooke oscillator with linear viscous damping and cosine drive.
//!
//! In an inertial frame, x is positive right from the **unforced** equilibrium.
//! With SI state `[position_x, velocity_x] = [x, v]`, simulation time in seconds,
//! and initial conditions/drive phase at t=0,
//! `x' = v`, `m v' = F0 cos(Omega t) - c v - k x`.
//! Omega is angular frequency in rad/s; Omega=0 is constant positive force.
//! The mechanical subsystem has `E = m v²/2 + k x²/2` joules and
//! `E' = F0 cos(Omega t) v - c v²` watts. Heat and actuator energy are excluded.
//!
//! Assumptions: one translational degree of freedom, point mass, massless ideal
//! spring, constant coefficients, prescribed drive without back reaction, and
//! horizontal support cancelling weight. There are no stops, collisions, dry
//! friction, nonlinear elasticity, spring inertia, or relativistic corrections.
//! Metadata bounds define supported educational inputs, not material limits.
//! Finite evolved state is not restricted to initial-condition intervals.
//! Nonfinite intermediate/results are rejected; huge finite drive phases carry
//! no accuracy claim. This model has no solver, history, or work accumulator.
//! Every generated observation is simulated; the sample owner attaches that
//! provenance (the core `Observable` itself has no provenance field).
//!
//! References: OpenStax, University Physics Volume 1, §§15.1, 15.5;
//! Douglas Cline, Variational Principles in Classical Mechanics, §§3.5–3.6,
//! equations 3.25, 3.31, 3.35–3.39, 3.55–3.65, 3.76–3.83. URLs are in metadata
//! and `docs/experiments/oscillator.md`. Cline's Gamma is c/m here. Closed forms
//! in tests are references only; production uses this single ODE in every regime.

use physica_core::{
    Dimension, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet, PhysicsError,
    Result, StateVariable, validate_state, validate_time,
};

/// All seven authored oscillator parameters in canonical SI units.
///
/// `OscillatorModel::new` validates the supported inclusive parameter box;
/// constructing this value alone does not validate its fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OscillatorParameters {
    pub mass_kg: f64,
    pub spring_constant_n_m: f64,
    pub damping_coefficient_n_s_m: f64,
    pub drive_amplitude_n: f64,
    pub drive_angular_frequency_rad_s: f64,
    pub initial_position_m: f64,
    pub initial_velocity_m_s: f64,
}

impl Default for OscillatorParameters {
    fn default() -> Self {
        Self {
            mass_kg: 1.0,
            spring_constant_n_m: 16.0,
            damping_coefficient_n_s_m: 0.0,
            drive_amplitude_n: 0.0,
            drive_angular_frequency_rad_s: 0.0,
            initial_position_m: 0.25,
            initial_velocity_m_s: 0.0,
        }
    }
}

/// One headless ODE for harmonic, damped, and driven oscillator presets.
pub struct OscillatorModel {
    metadata: ModelMetadata,
    parameters: ParameterSet,
    // Private immutable cache: populated only after ParameterSet validation.
    typed: OscillatorParameters,
}

impl OscillatorModel {
    pub const ID: &'static str = "classical.spring-oscillator";

    /// Validate all seven SI parameters without clamping or unit conversion.
    pub fn new(parameters: OscillatorParameters) -> Result<Self> {
        let metadata = metadata();
        let set = ParameterSet::from_metadata(
            &metadata,
            [
                ("mass".into(), parameters.mass_kg),
                ("spring_constant".into(), parameters.spring_constant_n_m),
                (
                    "damping_coefficient".into(),
                    parameters.damping_coefficient_n_s_m,
                ),
                ("drive_amplitude".into(), parameters.drive_amplitude_n),
                (
                    "drive_angular_frequency".into(),
                    parameters.drive_angular_frequency_rad_s,
                ),
                ("initial_position".into(), parameters.initial_position_m),
                ("initial_velocity".into(), parameters.initial_velocity_m_s),
            ],
        )?;
        Ok(Self {
            metadata,
            parameters: set,
            typed: parameters,
        })
    }

    /// The validated, authored SI values; this is not evolving runtime state.
    pub fn parameters_typed(&self) -> OscillatorParameters {
        self.typed
    }

    fn forces(&self, time_s: f64, x: f64, v: f64) -> Result<Forces> {
        let p = self.typed;
        let drive = if p.drive_amplitude_n == 0.0 {
            // An inactive drive must not form an irrelevant overflowing phase.
            0.0
        } else {
            let phase = p.drive_angular_frequency_rad_s * time_s;
            if !phase.is_finite() {
                return Err(PhysicsError::InvalidTime(
                    "spring oscillator drive phase is non-finite".into(),
                ));
            }
            p.drive_amplitude_n * phase.cos()
        };
        let damping = finite(-p.damping_coefficient_n_s_m * v, "damping force")?;
        let restoring = finite(-p.spring_constant_n_m * x, "spring force")?;
        let applied = finite(drive + damping, "drive plus damping force")?;
        let total = finite(applied + restoring, "total force")?;
        let acceleration = finite(total / p.mass_kg, "acceleration")?;
        Ok(Forces {
            drive,
            damping,
            acceleration,
        })
    }
}

impl OdeModel for OscillatorModel {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }

    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }

    fn mechanical_system(&self) -> Option<physica_core::MechanicalSystem> {
        Some(physica_core::MechanicalSystem {
            degrees_of_freedom: 1,
            // A prescribed time-dependent drive remains compatible; viscous
            // damping introduces velocity dependence at every nonzero c.
            velocity_independent: self.typed.damping_coefficient_n_s_m == 0.0,
        })
    }

    fn with_parameters(&self, parameters: ParameterSet) -> Result<Box<dyn OdeModel>> {
        self.metadata.validate_parameters(&parameters)?;
        let required = |id: &str| {
            parameters
                .get(id)
                .ok_or_else(|| PhysicsError::InvalidParameter {
                    key: id.into(),
                    reason: "required value is missing".into(),
                })
        };
        let typed = OscillatorParameters {
            mass_kg: required("mass")?,
            spring_constant_n_m: required("spring_constant")?,
            damping_coefficient_n_s_m: required("damping_coefficient")?,
            drive_amplitude_n: required("drive_amplitude")?,
            drive_angular_frequency_rad_s: required("drive_angular_frequency")?,
            initial_position_m: required("initial_position")?,
            initial_velocity_m_s: required("initial_velocity")?,
        };
        Ok(Box::new(Self {
            metadata: self.metadata.clone(),
            parameters,
            typed,
        }))
    }

    fn initial_state(&self) -> Result<Vec<f64>> {
        Ok(vec![
            self.typed.initial_position_m,
            self.typed.initial_velocity_m_s,
        ])
    }

    fn derivative(&self, time_s: f64, state: &[f64], output: &mut [f64]) -> Result<()> {
        validate_time(time_s)?;
        validate_state(2, state)?;
        if output.len() != 2 {
            return Err(PhysicsError::DerivativeDimension {
                expected: 2,
                actual: output.len(),
            });
        }
        let forces = self.forces(time_s, state[0], state[1])?;
        // All validation/arithmetic precedes publication to caller storage.
        output.copy_from_slice(&[state[1], forces.acceleration]);
        Ok(())
    }

    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<Observable>> {
        validate_time(time_s)?;
        validate_state(2, state)?;
        let forces = self.forces(time_s, state[0], state[1])?;
        // Scale before squaring so, e.g., m=0.1, v=3e154 has a representable
        // kinetic energy even though v*v alone would overflow.
        let kinetic = ((0.5 * self.typed.mass_kg).sqrt() * state[1]).powi(2);
        let potential = ((0.5 * self.typed.spring_constant_n_m).sqrt() * state[0]).powi(2);
        let drive_power = forces.drive * state[1];
        let dissipated_power = -forces.damping * state[1];
        let values = [
            state[0],
            0.0,
            state[1],
            forces.acceleration,
            kinetic,
            potential,
            kinetic + potential,
            forces.drive,
            forces.damping,
            drive_power,
            dissipated_power,
            drive_power - dissipated_power,
        ];
        for (value, (id, _, _, _)) in values.iter().zip(OBSERVABLES) {
            finite(*value, id)?;
        }
        // Construct the scientific output only after every value is finite.
        Ok(values
            .into_iter()
            .zip(OBSERVABLES)
            .map(|(value_si, (id, label, dimension, unit))| Observable {
                id: id.into(),
                label: label.into(),
                value_si,
                dimension,
                unit: unit.into(),
            })
            .collect())
    }
}

struct Forces {
    drive: f64,
    damping: f64,
    acceleration: f64,
}

fn finite(value: f64, quantity: &str) -> Result<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(PhysicsError::InvalidState(format!(
            "spring oscillator {quantity} is non-finite"
        )))
    }
}

const OBSERVABLES: [(&str, &str, Dimension, &str); 12] = [
    ("position_x", "Displacement x", Dimension::LENGTH, "m"),
    ("position_y", "Position y", Dimension::LENGTH, "m"),
    ("velocity_x", "Velocity x", Dimension::velocity(), "m/s"),
    (
        "acceleration_x",
        "Acceleration x",
        Dimension::acceleration(),
        "m/s^2",
    ),
    ("kinetic_energy", "Kinetic energy", Dimension::energy(), "J"),
    (
        "potential_energy",
        "Spring potential energy",
        Dimension::energy(),
        "J",
    ),
    (
        "total_energy",
        "Mechanical energy",
        Dimension::energy(),
        "J",
    ),
    (
        "drive_force",
        "Driving force",
        Dimension([1, 1, -2, 0, 0, 0, 0]),
        "N",
    ),
    (
        "damping_force",
        "Damping force",
        Dimension([1, 1, -2, 0, 0, 0, 0]),
        "N",
    ),
    (
        "drive_power",
        "Power into oscillator from drive",
        Dimension([2, 1, -3, 0, 0, 0, 0]),
        "W",
    ),
    (
        "dissipated_power",
        "Power dissipated by damper",
        Dimension([2, 1, -3, 0, 0, 0, 0]),
        "W",
    ),
    (
        "net_power",
        "Rate of mechanical energy change",
        Dimension([2, 1, -3, 0, 0, 0, 0]),
        "W",
    ),
];

fn metadata() -> ModelMetadata {
    ModelMetadata {
        id: OscillatorModel::ID.into(),
        version: 1,
        title: "Spring oscillator".into(),
        description: "Simulated horizontal Hooke spring with linear viscous damping and prescribed cosine drive; m*x'' + c*x' + k*x = F0*cos(Omega*t).".into(),
        assumptions: vec![
            "One translational degree of freedom; point mass and massless ideal Hooke spring".into(),
            "Inertial horizontal rail; support cancels weight; positive x is right from unforced equilibrium".into(),
            "Constant positive mass/stiffness and nonnegative linear viscous damping".into(),
            "Prescribed drive without back reaction; phase zero and initial conditions at t=0 s; Omega is rad/s".into(),
            "No collisions, stops, dry friction, nonlinear elasticity, spring mass, or relativistic effects".into(),
            "Input bounds are educational support limits, not empirical material limits; finite timestep accuracy requires separate refinement".into(),
        ],
        references: vec![
            "https://openstax.org/books/university-physics-volume-1/pages/15-1-simple-harmonic-motion".into(),
            "https://openstax.org/books/university-physics-volume-1/pages/15-5-damped-oscillations".into(),
            "https://phys.libretexts.org/Bookshelves/Classical_Mechanics/Variational_Principles_in_Classical_Mechanics_(Cline)/03%3A_Linear_Oscillators/3.05%3A_Linearly-damped_Free_Linear_Oscillator".into(),
            "https://phys.libretexts.org/Bookshelves/Classical_Mechanics/Variational_Principles_in_Classical_Mechanics_(Cline)/03%3A_Linear_Oscillators/3.06%3A_Sinusoidally-driven_linearly-damped_linear_oscillator".into(),
        ],
        parameters: vec![
            parameter("mass", "Mass", "Moving point mass", Dimension::MASS, "kg", 1.0, [0.1, 10.0]),
            parameter("spring_constant", "Spring constant", "Restoring force per displacement from unforced equilibrium", Dimension([0, 1, -2, 0, 0, 0, 0]), "N/m", 16.0, [0.1, 100.0]),
            parameter("damping_coefficient", "Damping coefficient", "Resisting viscous force per velocity", Dimension([0, 1, -1, 0, 0, 0, 0]), "N*s/m", 0.0, [0.0, 20.0]),
            parameter("drive_amplitude", "Drive amplitude", "Nonnegative cosine force magnitude; zero disables drive", Dimension([1, 1, -2, 0, 0, 0, 0]), "N", 0.0, [0.0, 10.0]),
            parameter("drive_angular_frequency", "Drive angular frequency", "Cosine angular frequency, not Hz; zero is constant force", Dimension::inverse_time(), "rad/s", 0.0, [0.0, 50.0]),
            parameter("initial_position", "Initial position", "Displacement from unforced equilibrium at t=0", Dimension::LENGTH, "m", 0.25, [-2.0, 2.0]),
            parameter("initial_velocity", "Initial velocity", "Velocity positive right at t=0", Dimension::velocity(), "m/s", 0.0, [-10.0, 10.0]),
        ],
        state: vec![
            StateVariable { id: "position_x".into(), label: "Displacement x".into(), dimension: Dimension::LENGTH, unit: "m".into() },
            StateVariable { id: "velocity_x".into(), label: "Velocity x".into(), dimension: Dimension::velocity(), unit: "m/s".into() },
        ],
    }
}

fn parameter(
    id: &str,
    label: &str,
    description: &str,
    dimension: Dimension,
    unit: &str,
    default_si: f64,
    bounds: [f64; 2],
) -> ModelParameter {
    ModelParameter {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        dimension,
        unit: unit.into(),
        default_si,
        min_si: Some(bounds[0]),
        max_si: Some(bounds[1]),
    }
}

#[cfg(test)]
mod tests {
    use physica_core::{Dimension, ModelMetadata, OdeModel, ParameterSet, PhysicsError};
    use physica_integrators::{Leapfrog, Rk4, Stepper, VelocityVerlet};

    use super::{OscillatorModel, OscillatorParameters};

    #[test]
    fn undamped_driven_oscillator_supports_verlet_but_every_nonzero_damping_rejects_it() {
        let model = OscillatorModel::new(OscillatorParameters {
            drive_amplitude_n: 0.8,
            drive_angular_frequency_rad_s: 3.0,
            ..Default::default()
        })
        .expect("model");
        let capability = model.mechanical_system().expect("mechanical system");
        assert_eq!(capability.degrees_of_freedom, 1);
        assert!(capability.velocity_independent);
        for method in [&VelocityVerlet as &dyn Stepper, &Leapfrog] {
            let mut state = model.initial_state().expect("initial state");
            for index in 0..200 {
                state = method
                    .advance(&model, index as f64 * 0.005, &state, 0.005)
                    .expect("undamped mechanical step")
                    .state;
            }
            // Exact nonresonant cosine particular solution: m=1, k=16,
            // F=.8*cos(3t), x(0)=.25 and v(0)=0, evaluated at t=1.
            let particular = 0.8 / (16.0 - 9.0);
            let expected = [
                (0.25 - particular) * 4.0_f64.cos() + particular * 3.0_f64.cos(),
                -4.0 * (0.25 - particular) * 4.0_f64.sin() - 3.0 * particular * 3.0_f64.sin(),
            ];
            for (actual, expected) in state.iter().zip(expected) {
                assert!((actual - expected).abs() < 2e-4);
            }
            for damping in [1e-16, 0.8] {
                let mut parameters = model.parameters().clone();
                parameters
                    .set_from_metadata(model.metadata(), "damping_coefficient", damping)
                    .expect("nonnegative damping");
                let damped = model.with_parameters(parameters).expect("damped model");
                assert!(
                    !damped
                        .mechanical_system()
                        .expect("mechanical system")
                        .velocity_independent
                );
                assert!(
                    method
                        .advance(damped.as_ref(), 0.0, &[0.25, 0.0], 0.005)
                        .is_err()
                );
            }
        }
    }

    // Test fixtures are simulated. These tables and exact reference functions
    // do not call production force/observation code. References are the closed
    // forms in the approved oscillator contract, derived from characteristic
    // roots and a cosine particular solution (Cline §§3.5–3.6).
    // They are implementer-authored tests, not independent scientific review.
    const DOMAIN: [(&str, f64, f64); 7] = [
        ("mass", 0.1, 10.0),
        ("spring_constant", 0.1, 100.0),
        ("damping_coefficient", 0.0, 20.0),
        ("drive_amplitude", 0.0, 10.0),
        ("drive_angular_frequency", 0.0, 50.0),
        ("initial_position", -2.0, 2.0),
        ("initial_velocity", -10.0, 10.0),
    ];
    const DEFAULTS: [f64; 7] = [1.0, 16.0, 0.0, 0.0, 0.0, 0.25, 0.0];

    fn typed(values: [f64; 7]) -> OscillatorParameters {
        OscillatorParameters {
            mass_kg: values[0],
            spring_constant_n_m: values[1],
            damping_coefficient_n_s_m: values[2],
            drive_amplitude_n: values[3],
            drive_angular_frequency_rad_s: values[4],
            initial_position_m: values[5],
            initial_velocity_m_s: values[6],
        }
    }

    fn fixture(c: f64, force: f64, omega: f64) -> OscillatorParameters {
        typed([1.0, 16.0, c, force, omega, 0.25, 0.5])
    }

    fn foreign_set(model: &dyn OdeModel, alter: impl FnOnce(&mut ModelMetadata)) -> ParameterSet {
        // Another schema can create malformed typed data that the target model
        // must reject, just as it must reject untrusted deserialized values.
        // No serde_json dependency or private ParameterSet access is needed.
        let mut metadata = model.metadata().clone();
        alter(&mut metadata);
        metadata.default_parameters()
    }

    #[test]
    fn metadata_defaults_and_state_match_the_v1_contract() {
        let model = OscillatorModel::new(Default::default()).expect("default model");
        assert_eq!(model.metadata().id, "classical.spring-oscillator");
        assert_eq!(model.metadata().version, 1);
        assert_eq!(model.metadata().title, "Spring oscillator");
        assert_eq!(model.parameters_typed(), typed(DEFAULTS));
        assert_eq!(model.initial_state().expect("state"), [0.25, 0.0]);
        assert_eq!(model.metadata().parameters.len(), 7);
        assert_eq!(model.parameters().iter().count(), 7);
        let units = ["kg", "N/m", "N*s/m", "N", "rad/s", "m", "m/s"];
        let dimensions = [
            Dimension([0, 1, 0, 0, 0, 0, 0]),
            Dimension([0, 1, -2, 0, 0, 0, 0]),
            Dimension([0, 1, -1, 0, 0, 0, 0]),
            Dimension([1, 1, -2, 0, 0, 0, 0]),
            Dimension([0, 0, -1, 0, 0, 0, 0]),
            Dimension([1, 0, 0, 0, 0, 0, 0]),
            Dimension([1, 0, -1, 0, 0, 0, 0]),
        ];
        for (i, spec) in model.metadata().parameters.iter().enumerate() {
            let (id, minimum, maximum) = DOMAIN[i];
            assert_eq!(spec.id, id);
            assert_eq!(spec.min_si, Some(minimum));
            assert_eq!(spec.max_si, Some(maximum));
            assert_eq!(spec.default_si, DEFAULTS[i]);
            assert_eq!(spec.unit, units[i]);
            assert_eq!(spec.dimension, dimensions[i]);
            let stored = model.parameters().get_typed(id).expect("typed value");
            assert_eq!(stored.value_si, DEFAULTS[i]);
            assert_eq!(stored.unit, units[i]);
            assert_eq!(stored.dimension, dimensions[i]);
        }
        let state_schema: Vec<_> = model
            .metadata()
            .state
            .iter()
            .map(|s| (s.id.as_str(), s.dimension, s.unit.as_str()))
            .collect();
        assert_eq!(
            state_schema,
            [
                ("position_x", Dimension([1, 0, 0, 0, 0, 0, 0]), "m"),
                ("velocity_x", Dimension([1, 0, -1, 0, 0, 0, 0]), "m/s"),
            ]
        );
    }

    #[test]
    fn all_twelve_observable_ids_labels_units_and_dimensions_are_stable() {
        let expected = [
            ("position_x", "Displacement x", [1, 0, 0, 0, 0, 0, 0], "m"),
            ("position_y", "Position y", [1, 0, 0, 0, 0, 0, 0], "m"),
            ("velocity_x", "Velocity x", [1, 0, -1, 0, 0, 0, 0], "m/s"),
            (
                "acceleration_x",
                "Acceleration x",
                [1, 0, -2, 0, 0, 0, 0],
                "m/s^2",
            ),
            (
                "kinetic_energy",
                "Kinetic energy",
                [2, 1, -2, 0, 0, 0, 0],
                "J",
            ),
            (
                "potential_energy",
                "Spring potential energy",
                [2, 1, -2, 0, 0, 0, 0],
                "J",
            ),
            (
                "total_energy",
                "Mechanical energy",
                [2, 1, -2, 0, 0, 0, 0],
                "J",
            ),
            ("drive_force", "Driving force", [1, 1, -2, 0, 0, 0, 0], "N"),
            (
                "damping_force",
                "Damping force",
                [1, 1, -2, 0, 0, 0, 0],
                "N",
            ),
            (
                "drive_power",
                "Power into oscillator from drive",
                [2, 1, -3, 0, 0, 0, 0],
                "W",
            ),
            (
                "dissipated_power",
                "Power dissipated by damper",
                [2, 1, -3, 0, 0, 0, 0],
                "W",
            ),
            (
                "net_power",
                "Rate of mechanical energy change",
                [2, 1, -3, 0, 0, 0, 0],
                "W",
            ),
        ];
        for p in [
            OscillatorParameters::default(),
            OscillatorParameters {
                damping_coefficient_n_s_m: 0.8,
                ..Default::default()
            },
            OscillatorParameters {
                damping_coefficient_n_s_m: 0.8,
                drive_amplitude_n: 0.8,
                drive_angular_frequency_rad_s: 4.0,
                initial_position_m: 0.0,
                ..Default::default()
            },
        ] {
            let model = OscillatorModel::new(p).expect("preset");
            for t in [0.0, 0.375, -0.375] {
                let state = [p.initial_position_m, p.initial_velocity_m_s];
                let values = model.observe(t, &state).expect("complete observation");
                assert_eq!(values.len(), expected.len());
                for (value, (id, label, dimension, unit)) in values.iter().zip(expected) {
                    assert_eq!(value.id, id);
                    assert_eq!(value.label, label);
                    assert_eq!(value.dimension, Dimension(dimension));
                    assert_eq!(value.unit, unit);
                    assert!(value.value_si.is_finite());
                }
                assert_eq!(values[0].value_si, state[0]);
                assert_eq!(values[1].value_si, 0.0);
                assert_eq!(values[2].value_si, state[1]);
            }
        }
    }

    #[test]
    fn every_parameter_endpoint_is_accepted_and_adjacent_outside_value_rejected() {
        let model = OscillatorModel::new(Default::default()).expect("model");
        for (i, (id, minimum, maximum)) in DOMAIN.into_iter().enumerate() {
            for value in [minimum, maximum] {
                let mut values = DEFAULTS;
                values[i] = value;
                let candidate = OscillatorModel::new(typed(values)).expect("inclusive endpoint");
                let updated = model
                    .with_parameters(candidate.parameters().clone())
                    .expect("update");
                assert_eq!(updated.parameters().get(id), Some(value));
                assert_eq!(updated.metadata(), model.metadata());
            }
            for value in [minimum.next_down(), maximum.next_up()] {
                let mut values = DEFAULTS;
                values[i] = value;
                assert!(
                    OscillatorModel::new(typed(values)).is_err(),
                    "{id}={value:e}"
                );
                let candidate = foreign_set(&model, |m| m.parameters[i].default_si = value);
                assert!(model.with_parameters(candidate).is_err(), "{id}={value:e}");
            }
        }
    }

    #[test]
    fn every_parameter_rejects_nonfinite_and_extreme_values_at_both_entry_points() {
        let model = OscillatorModel::new(Default::default()).expect("model");
        for (i, (id, _, _)) in DOMAIN.into_iter().enumerate() {
            for value in [
                f64::NAN,
                f64::NEG_INFINITY,
                f64::INFINITY,
                -f64::MAX,
                f64::MAX,
            ] {
                let mut values = DEFAULTS;
                values[i] = value;
                assert!(OscillatorModel::new(typed(values)).is_err(), "{id}={value}");
                let candidate = foreign_set(&model, |m| m.parameters[i].default_si = value);
                assert!(model.with_parameters(candidate).is_err(), "{id}={value}");
            }
        }
        // The positive lower bound rejects the entire subnormal interval.
        // Exercise its smallest/largest members as well as zero and negative.
        for i in [0, 1] {
            for value in [0.0, -1.0, f64::from_bits(1), f64::MIN_POSITIVE.next_down()] {
                let mut values = DEFAULTS;
                values[i] = value;
                assert!(OscillatorModel::new(typed(values)).is_err());
            }
        }
    }

    #[test]
    fn missing_unknown_and_malformed_typed_parameters_are_rejected_transactionally() {
        let model = OscillatorModel::new(Default::default()).expect("model");
        let original = model.parameters().clone();
        let original_state = model.initial_state().expect("state");
        let original_sample = model.observe(0.25, &original_state).expect("sample");
        for i in 0..7 {
            let missing = foreign_set(&model, |m| {
                m.parameters.remove(i);
            });
            assert!(matches!(
                model.with_parameters(missing),
                Err(PhysicsError::InvalidParameter { .. })
            ));
            let wrong_dimension = foreign_set(&model, |m| {
                m.parameters[i].dimension = Dimension::TIME;
            });
            assert!(model.with_parameters(wrong_dimension).is_err());
            let wrong_unit = foreign_set(&model, |m| m.parameters[i].unit = "invalid".into());
            assert!(model.with_parameters(wrong_unit).is_err());
        }
        for (i, unit) in [(4, "Hz"), (5, "cm")] {
            let set = foreign_set(&model, |m| m.parameters[i].unit = unit.into());
            assert!(model.with_parameters(set).is_err(), "unit {unit}");
        }
        let unknown = foreign_set(&model, |m| {
            let mut extra = m.parameters[0].clone();
            extra.id = "extra".into();
            m.parameters.push(extra);
        });
        assert!(matches!(
            model.with_parameters(unknown),
            Err(PhysicsError::UnknownParameter(_))
        ));
        assert!(model.with_parameters(ParameterSet::default()).is_err());
        let mut draft = original.clone();
        assert!(
            draft
                .set_from_metadata(model.metadata(), "mass", -1.0)
                .is_err()
        );
        assert_eq!(draft, original);
        assert_eq!(model.parameters(), &original);
        assert_eq!(model.parameters_typed(), typed(DEFAULTS));
        assert_eq!(
            model.initial_state().expect("unchanged state"),
            original_state
        );
        assert_eq!(
            model
                .observe(0.25, &original_state)
                .expect("unchanged sample"),
            original_sample
        );
    }

    #[test]
    fn valid_reconfiguration_changes_all_values_and_retains_model_and_state_schema() {
        let model = OscillatorModel::new(Default::default()).expect("model");
        let p = typed([2.0, 9.0, 1.0, 0.75, 3.0, -0.5, 1.25]);
        let candidate = OscillatorModel::new(p).expect("candidate");
        let updated = model
            .with_parameters(candidate.parameters().clone())
            .expect("update");
        assert_eq!(updated.parameters(), candidate.parameters());
        assert_eq!(updated.metadata(), model.metadata());
        assert_eq!(
            updated.initial_state().expect("new initial state"),
            [-0.5, 1.25]
        );
        let sample = updated.observe(0.0, &[-0.5, 1.25]).expect("updated sample");
        assert_eq!(sample[7].value_si, 0.75);
        assert_eq!(sample[8].value_si, -1.25);
        close(sample[3].value_si, 2.0, 64.0 * f64::EPSILON);
        assert_eq!(model.initial_state().expect("original state"), [0.25, 0.0]);
    }

    #[test]
    fn all_128_parameter_box_corners_have_finite_initial_and_short_step_outputs() {
        for mask in 0..128 {
            let values = std::array::from_fn(|i| {
                if mask & (1 << i) == 0 {
                    DOMAIN[i].1
                } else {
                    DOMAIN[i].2
                }
            });
            let model = OscillatorModel::new(typed(values)).expect("valid corner");
            let initial = model.initial_state().expect("initial state");
            assert_eq!(initial, [values[5], values[6]]);
            for (t, state) in [
                (0.0, initial.clone()),
                (
                    0.0001,
                    Rk4.advance(&model, 0.0, &initial, 0.0001)
                        .expect("short step")
                        .state,
                ),
            ] {
                let mut output = [0.0; 2];
                model
                    .derivative(t, &state, &mut output)
                    .expect("finite derivative");
                assert!(output.into_iter().all(f64::is_finite));
                let observation = model.observe(t, &state).expect("finite observation");
                assert_eq!(observation.len(), 12);
                assert!(observation.iter().all(|v| v.value_si.is_finite()));
            }
        }
    }

    fn derivative_error(model: &dyn OdeModel, t: f64, state: &[f64], len: usize) -> PhysicsError {
        let mut output = vec![123.5; len];
        let original = output.clone();
        let error = model
            .derivative(t, state, &mut output)
            .expect_err("rejected derivative");
        assert_eq!(
            output, original,
            "failed derivative must not publish partial output"
        );
        error
    }

    #[test]
    fn malformed_state_time_and_output_dimensions_fail_without_partial_publication() {
        let model = OscillatorModel::new(Default::default()).expect("model");
        for state in [&[][..], &[0.0][..], &[0.0, 0.0, 0.0][..]] {
            assert!(matches!(
                derivative_error(&model, 0.0, state, 2),
                PhysicsError::StateDimension { .. }
            ));
            assert!(matches!(
                model.observe(0.0, state),
                Err(PhysicsError::StateDimension { .. })
            ));
        }
        for len in [0, 1, 3] {
            assert!(matches!(
                derivative_error(&model, 0.0, &[0.0, 0.0], len),
                PhysicsError::DerivativeDimension { .. }
            ));
        }
        for bad in [f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
            assert!(matches!(
                derivative_error(&model, bad, &[0.0, 0.0], 2),
                PhysicsError::InvalidTime(_)
            ));
            assert!(matches!(
                model.observe(bad, &[0.0, 0.0]),
                Err(PhysicsError::InvalidTime(_))
            ));
            for state in [[bad, 0.0], [0.0, bad]] {
                assert!(matches!(
                    derivative_error(&model, 0.0, &state, 2),
                    PhysicsError::NonFinite {
                        context: "state",
                        ..
                    }
                ));
                assert!(matches!(
                    model.observe(0.0, &state),
                    Err(PhysicsError::NonFinite {
                        context: "state",
                        ..
                    })
                ));
            }
        }
    }

    #[test]
    fn active_drive_rejects_phase_overflow_but_inactive_drive_skips_it() {
        let driven = OscillatorModel::new(fixture(0.8, 1.0, 50.0)).expect("driven");
        let undriven = OscillatorModel::new(fixture(0.8, 0.0, 50.0)).expect("undriven");
        let zero_frequency = OscillatorModel::new(fixture(0.8, 0.0, 0.0)).expect("no frequency");
        for t in [-f64::MAX, f64::MAX] {
            assert!(matches!(
                derivative_error(&driven, t, &[0.25, 0.5], 2),
                PhysicsError::InvalidTime(_)
            ));
            assert!(matches!(
                driven.observe(t, &[0.25, 0.5]),
                Err(PhysicsError::InvalidTime(_))
            ));
            let mut output = [0.0; 2];
            let mut expected = [0.0; 2];
            undriven
                .derivative(t, &[0.25, 0.5], &mut output)
                .expect("skip irrelevant phase");
            zero_frequency
                .derivative(0.0, &[0.25, 0.5], &mut expected)
                .expect("reference");
            assert_eq!(output, expected);
            assert_eq!(
                undriven.observe(t, &[0.25, 0.5]).expect("sample"),
                zero_frequency
                    .observe(0.0, &[0.25, 0.5])
                    .expect("reference")
            );
        }
        // Finite negative time is a valid direct-model query, with cosine phase.
        assert_eq!(
            driven.observe(-0.1, &[0.25, 0.5]).expect("negative time"),
            driven.observe(0.1, &[0.25, 0.5]).expect("positive time")
        );
    }

    #[test]
    fn nonfinite_force_products_sums_and_acceleration_fail_atomically() {
        let cases = [
            (typed(DEFAULTS), [f64::MAX, 0.0], "spring force"),
            (fixture(20.0, 0.0, 0.0), [0.0, f64::MAX], "damping force"),
            (
                typed([1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]),
                [-0.75 * f64::MAX, -0.75 * f64::MAX],
                "total force",
            ),
            (
                typed([0.1, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
                [0.25 * f64::MAX, 0.0],
                "acceleration",
            ),
        ];
        for (p, state, context) in cases {
            let model = OscillatorModel::new(p).expect("model");
            assert!(
                matches!(derivative_error(&model, 0.0, &state, 2), PhysicsError::InvalidState(reason) if reason.contains(context))
            );
            assert!(
                matches!(model.observe(0.0, &state), Err(PhysicsError::InvalidState(reason)) if reason.contains(context))
            );
        }
    }

    #[test]
    fn nonfinite_energy_and_power_are_rejected_even_when_the_derivative_is_finite() {
        let cases = [
            (typed(DEFAULTS), [1e200, 0.0], "potential_energy"),
            (typed(DEFAULTS), [0.0, 1e200], "kinetic_energy"),
            (
                typed([1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
                [1.4e154, 1.4e154],
                "total_energy",
            ),
            (
                typed([0.1, 0.1, 20.0, 0.0, 0.0, 0.0, 0.0]),
                [0.0, 1e154],
                "dissipated_power",
            ),
        ];
        for (p, state, context) in cases {
            let model = OscillatorModel::new(p).expect("model");
            let mut output = [0.0; 2];
            model
                .derivative(0.0, &state, &mut output)
                .expect("finite derivative");
            assert!(output.into_iter().all(f64::is_finite));
            assert!(
                matches!(model.observe(0.0, &state), Err(PhysicsError::InvalidState(reason)) if reason.contains(context))
            );
        }
    }

    #[test]
    fn evolved_state_is_unclipped_and_energy_scaling_avoids_premature_overflow() {
        let model =
            OscillatorModel::new(typed([0.1, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0])).expect("model");
        for state in [[123.0, -45.0], [3e154, 3e154]] {
            let sample = model
                .observe(0.0, &state)
                .expect("representable evolved state");
            let mut output = [0.0; 2];
            model
                .derivative(0.0, &state, &mut output)
                .expect("derivative");
            assert_eq!(sample[0].value_si, state[0]);
            assert_eq!(sample[2].value_si, state[1]);
            assert_eq!(output[0], state[1]);
            assert!(sample.iter().all(|v| v.value_si.is_finite()));
        }
        let sample = model
            .observe(0.0, &[3e154, 3e154])
            .expect("scaled energies");
        for i in [4, 5] {
            close(sample[i].value_si / 4.5e307, 1.0, 8.0 * f64::EPSILON);
        }
        close(sample[6].value_si / 9e307, 1.0, 8.0 * f64::EPSILON);
    }

    #[test]
    fn zero_solution_stays_zero_across_dynamical_parameter_extremes() {
        for mass in [0.1, 10.0] {
            for spring in [0.1, 100.0] {
                for damping in [0.0, 20.0] {
                    for omega in [0.0, 50.0] {
                        let p = typed([mass, spring, damping, 0.0, omega, 0.0, 0.0]);
                        let model = OscillatorModel::new(p).expect("zero fixture");
                        let mut state = model.initial_state().expect("state");
                        for i in 0..=32 {
                            let t = i as f64 * 0.0001;
                            assert_eq!(state, [0.0, 0.0]);
                            let mut derivative = [123.5; 2];
                            model
                                .derivative(t, &state, &mut derivative)
                                .expect("zero derivative");
                            assert_eq!(derivative, [0.0, 0.0]);
                            let values = model.observe(t, &state).expect("zero observation");
                            assert_eq!(values.len(), 12);
                            assert!(values.iter().all(|value| value.value_si == 0.0));
                            if i < 32 {
                                state = Rk4
                                    .advance(&model, t, &state, 0.0001)
                                    .expect("zero step")
                                    .state;
                            }
                        }
                    }
                }
            }
        }
    }

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual={actual:e}, expected={expected:e}, tolerance={tolerance:e}"
        );
    }

    fn balance(terms: &[f64]) {
        // Each invocation has one dimension (N, J, or W). The numeric 1 below
        // denotes one SI unit of that dimension, as specified by the contract.
        let magnitude = terms.iter().map(|v| v.abs()).sum::<f64>().max(1.0);
        close(terms.iter().sum(), 0.0, 64.0 * f64::EPSILON * magnitude);
    }

    #[test]
    fn force_energy_and_power_identities_use_the_approved_signs() {
        for p in [
            fixture(0.0, 0.0, 0.0),
            fixture(2.0, 0.0, 50.0),
            fixture(0.8, 0.8, 4.0),
            typed([0.1, 100.0, 20.0, 10.0, 50.0, 0.0, 0.0]),
        ] {
            let model = OscillatorModel::new(p).expect("model");
            for t in [-0.25, 0.0, 0.125, 1.0] {
                for x in [-3.0, 0.0, 2.5] {
                    for v in [-1.5, 0.0, 1.5] {
                        let obs = model.observe(t, &[x, v]).expect("sample");
                        let a = obs[3].value_si;
                        let force =
                            p.drive_amplitude_n * (p.drive_angular_frequency_rad_s * t).cos();
                        balance(&[
                            p.mass_kg * a,
                            p.spring_constant_n_m * x,
                            p.damping_coefficient_n_s_m * v,
                            -force,
                        ]);
                        balance(&[obs[4].value_si, -0.5 * p.mass_kg * v * v]);
                        balance(&[obs[5].value_si, -0.5 * p.spring_constant_n_m * x * x]);
                        balance(&[obs[6].value_si, -obs[4].value_si, -obs[5].value_si]);
                        balance(&[
                            p.mass_kg * v * a,
                            p.spring_constant_n_m * x * v,
                            -obs[11].value_si,
                        ]);
                        balance(&[obs[7].value_si, -force]);
                        balance(&[obs[8].value_si, p.damping_coefficient_n_s_m * v]);
                        balance(&[obs[9].value_si, -force * v]);
                        balance(&[obs[10].value_si, -p.damping_coefficient_n_s_m * v * v]);
                        balance(&[obs[11].value_si, -obs[9].value_si, obs[10].value_si]);
                        assert!(
                            obs[4].value_si >= 0.0
                                && obs[5].value_si >= 0.0
                                && obs[10].value_si >= 0.0
                        );
                        if p.drive_amplitude_n == 0.0 {
                            assert!(obs[11].value_si <= 0.0);
                        }
                        if t == 0.0 && p.drive_amplitude_n > 0.0 && v != 0.0 {
                            assert_eq!(obs[9].value_si.is_sign_positive(), v.is_sign_positive());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn dc_drive_retains_unforced_potential_zero_and_has_the_shifted_equilibrium() {
        let p = typed([1.0, 4.0, 0.8, 1.0, 0.0, 0.25, 0.0]);
        let model = OscillatorModel::new(p).expect("DC model");
        for t in [-100.0, 0.0, 0.125, 1e308] {
            let mut derivative = [123.5; 2];
            model
                .derivative(t, &[0.25, 0.0], &mut derivative)
                .expect("DC equilibrium");
            assert_eq!(derivative, [0.0, 0.0]);
            let values = model.observe(t, &[0.25, 0.0]).expect("DC observation");
            assert_eq!(values[7].value_si, 1.0);
            close(values[5].value_si, 0.125, 64.0 * f64::EPSILON);
            assert_eq!(values[9].value_si, 0.0);
            assert_eq!(values[10].value_si, 0.0);
            assert_eq!(values[11].value_si, 0.0);
        }
    }

    fn homogeneous(p: OscillatorParameters, t: f64, q: f64, u: f64) -> [f64; 2] {
        let omega_sq = p.spring_constant_n_m / p.mass_kg;
        let beta = p.damping_coefficient_n_s_m / (2.0 * p.mass_kg);
        if p.damping_coefficient_n_s_m == 0.0 {
            let omega = omega_sq.sqrt();
            let (sin, cos) = (omega * t).sin_cos();
            [q * cos + u / omega * sin, -q * omega * sin + u * cos]
        } else if beta * beta < omega_sq {
            let w = (omega_sq - beta * beta).sqrt();
            let (sin, cos) = (w * t).sin_cos();
            let decay = (-beta * t).exp();
            [
                decay * (q * cos + (u + beta * q) / w * sin),
                decay * (u * cos - (beta * u + omega_sq * q) / w * sin),
            ]
        } else if beta * beta == omega_sq {
            let b = u + beta * q;
            [
                (q + b * t) * (-beta * t).exp(),
                (u - beta * b * t) * (-beta * t).exp(),
            ]
        } else {
            let s = (beta * beta - omega_sq).sqrt();
            let plus = -omega_sq / (beta + s);
            let minus = -beta - s;
            let a_plus = (u - minus * q) / (plus - minus);
            let a_minus = (plus * q - u) / (plus - minus);
            [
                a_plus * (plus * t).exp() + a_minus * (minus * t).exp(),
                plus * a_plus * (plus * t).exp() + minus * a_minus * (minus * t).exp(),
            ]
        }
    }

    fn exact(p: OscillatorParameters, t: f64) -> [f64; 2] {
        let q = p.initial_position_m;
        let u = p.initial_velocity_m_s;
        if p.drive_amplitude_n == 0.0 {
            return homogeneous(p, t, q, u);
        }
        let omega = p.drive_angular_frequency_rad_s;
        let (sin, cos) = (omega * t).sin_cos();
        if p.damping_coefficient_n_s_m == 0.0 && omega * omega == p.spring_constant_n_m / p.mass_kg
        {
            let amplitude = p.drive_amplitude_n / (2.0 * p.mass_kg * omega);
            return [
                q * cos + u / omega * sin + amplitude * t * sin,
                -omega * q * sin + u * cos + amplitude * (sin + omega * t * cos),
            ];
        }
        let d = p.spring_constant_n_m - p.mass_kg * omega * omega;
        let b = p.damping_coefficient_n_s_m * omega;
        let delta = d * d + b * b;
        let shifted = homogeneous(
            p,
            t,
            q - p.drive_amplitude_n * d / delta,
            u - p.drive_amplitude_n * omega * b / delta,
        );
        [
            p.drive_amplitude_n * (d * cos + b * sin) / delta + shifted[0],
            p.drive_amplitude_n * omega * (-d * sin + b * cos) / delta + shifted[1],
        ]
    }

    fn near_critical_exact(p: OscillatorParameters, t: f64) -> [f64; 2] {
        let beta = p.damping_coefficient_n_s_m / (2.0 * p.mass_kg);
        let omega_sq = p.spring_constant_n_m / p.mass_kg;
        let z = (beta * beta - omega_sq) * t * t;
        assert!(z.abs() < 4e-7);
        // C=sum z^n/(2n)!, S=sum z^n/(2n+1)!, n=0..3.
        // For |z|<4e-7 the omitted C/S series terms are < 7e-31,
        // before multiplication by the bounded fixture coefficients.
        let c = 1.0 + z / 2.0 + z * z / 24.0 + z * z * z / 720.0;
        let s = 1.0 + z / 6.0 + z * z / 120.0 + z * z * z / 5040.0;
        let q = p.initial_position_m;
        let u = p.initial_velocity_m_s;
        let decay = (-beta * t).exp();
        [
            decay * (q * c + (u + beta * q) * t * s),
            decay * (u * c - (omega_sq * q + beta * u) * t * s),
        ]
    }

    // Returns maximum component errors at every tick and the normalized
    // endpoint error max(|dx|/(1 m), |dv|/(1 m/s)). Timestamps use integer ticks.
    fn sampled_errors(
        model: &dyn OdeModel,
        h: f64,
        steps: usize,
        reference: impl Fn(f64) -> [f64; 2],
    ) -> ([f64; 2], f64) {
        let mut state = model.initial_state().expect("state");
        let mut maximum = [0.0_f64; 2];
        let mut endpoint = 0.0_f64;
        for i in 0..=steps {
            let t = i as f64 * h;
            let expected = reference(t);
            endpoint = 0.0;
            for j in 0..2 {
                let error = (state[j] - expected[j]).abs();
                assert!(
                    error.is_finite(),
                    "nonfinite reference/state error at t={t}"
                );
                maximum[j] = maximum[j].max(error);
                endpoint = endpoint.max(error);
            }
            let sample = model.observe(t, &state).expect("observation at every tick");
            assert_eq!(sample.len(), 12);
            assert_eq!(sample[0].value_si, state[0]);
            assert_eq!(sample[2].value_si, state[1]);
            assert!(sample.iter().all(|o| o.value_si.is_finite()));
            if i < steps {
                state = Rk4.advance(model, t, &state, h).expect("RK4 step").state;
            }
        }
        (maximum, endpoint)
    }

    fn state_budget(errors: [f64; 2], limits: [f64; 2]) {
        for j in 0..2 {
            assert!(
                errors[j] <= limits[j],
                "component {j}: errors={errors:?}, limits={limits:?}"
            );
        }
    }

    fn fourth_order(errors: [f64; 3]) {
        assert!(
            errors.into_iter().all(|e| e > 1e-12),
            "error at roundoff floor: {errors:?}"
        );
        for pair in errors.windows(2) {
            let ratio = pair[0] / pair[1];
            assert!(
                (12.0..=22.0).contains(&ratio),
                "errors={errors:?}, ratio={ratio}"
            );
        }
    }

    #[test]
    fn all_four_unforced_regimes_match_both_closed_form_components_at_every_tick() {
        for damping in [0.0, 2.0, 8.0, 10.0] {
            let p = fixture(damping, 0.0, 0.0);
            let model = OscillatorModel::new(p).expect("unforced model");
            let (errors, _) = sampled_errors(&model, 0.005, 800, |t| exact(p, t));
            eprintln!("unforced c={damping}, h=0.005, T=4, max errors [m,m/s]={errors:?}");
            state_budget(errors, [1e-7, 5e-7]);
        }
        // Explicit fixture coefficients also check the generic root reference.
        for t in [0.0, 0.25, 1.0, 4.0] {
            let critical = exact(fixture(8.0, 0.0, 0.0), t);
            close(critical[0], (0.25 + 1.5 * t) * (-4.0 * t).exp(), 1e-15);
            close(critical[1], (0.5 - 6.0 * t) * (-4.0 * t).exp(), 1e-15);
            let overdamped = exact(fixture(10.0, 0.0, 0.0), t);
            close(
                overdamped[0],
                (5.0 / 12.0) * (-2.0 * t).exp() - (1.0 / 6.0) * (-8.0 * t).exp(),
                1e-15,
            );
            close(
                overdamped[1],
                -(5.0 / 6.0) * (-2.0 * t).exp() + (4.0 / 3.0) * (-8.0 * t).exp(),
                1e-15,
            );
        }
    }

    #[test]
    fn fixed_endpoint_refinement_meets_the_unchanged_fourth_order_budget() {
        assert_eq!(Rk4.id(), "rk4-fixed");
        assert_eq!(Rk4.version(), "1");
        for damping in [0.0, 2.0, 8.0, 10.0] {
            let p = fixture(damping, 0.0, 0.0);
            let model = OscillatorModel::new(p).expect("model");
            let errors = [50, 100, 200]
                .map(|n| sampled_errors(&model, 1.0 / n as f64, n, |t| exact(p, t)).1);
            eprintln!(
                "endpoint T=1, c={damping}, h=[0.02,0.01,0.005], errors={errors:?}, ratios={:?}",
                [errors[0] / errors[1], errors[1] / errors[2]]
            );
            fourth_order(errors);
        }
    }

    #[test]
    fn both_sides_of_criticality_match_a_stable_series_without_parameter_snapping() {
        let critical = OscillatorModel::new(fixture(8.0, 0.0, 0.0)).expect("critical");
        let mut critical_derivative = [0.0; 2];
        critical
            .derivative(0.0, &[0.25, 0.5], &mut critical_derivative)
            .expect("critical derivative");
        for c in [8.0 * (1.0 - 1e-8), 8.0 * (1.0 + 1e-8)] {
            let p = fixture(c, 0.0, 0.0);
            let model = OscillatorModel::new(p).expect("near critical");
            let (errors, _) = sampled_errors(&model, 0.005, 200, |t| near_critical_exact(p, t));
            eprintln!("near-critical c={c}, h=0.005, T=1, max errors={errors:?}");
            state_budget(errors, [1e-7, 5e-7]);
            assert_eq!(model.parameters_typed().damping_coefficient_n_s_m, c);
            let mut derivative = [0.0; 2];
            model
                .derivative(0.0, &[0.25, 0.5], &mut derivative)
                .expect("derivative");
            assert_ne!(derivative[1], critical_derivative[1]);
            balance(&[derivative[1], -critical_derivative[1], (c - 8.0) * 0.5]);
        }
    }

    #[test]
    fn driven_transients_and_dc_match_full_arbitrary_initial_condition_solutions() {
        let cases = [
            (0.8, 0.0),
            (0.8, 3.0),
            (0.8, 4.0),
            (0.8, 5.0),
            (0.0, 0.0),
            (0.0, 3.0),
            (8.0, 0.0),
            (8.0, 3.0),
            (10.0, 0.0),
            (10.0, 3.0),
        ];
        for (damping, omega) in cases {
            let p = fixture(damping, 0.8, omega);
            let model = OscillatorModel::new(p).expect("forced model");
            let initial_reference = exact(p, 0.0);
            close(initial_reference[0], 0.25, 1e-14);
            close(initial_reference[1], 0.5, 1e-14);
            let initial = model.observe(0.0, &[0.25, 0.5]).expect("initial phase");
            assert_eq!(initial[7].value_si, 0.8);
            let (errors, _) = sampled_errors(&model, 0.005, 2000, |t| exact(p, t));
            eprintln!("forced c={damping}, Omega={omega}, h=0.005, T=10, max errors={errors:?}");
            state_budget(errors, [1e-6, 5e-6]);
        }
    }

    #[test]
    fn undamped_resonance_has_finite_secular_growth_and_fourth_order_event_endpoint() {
        let p = typed([1.0, 16.0, 0.0, 1.0, 4.0, 0.0, 0.0]);
        let model = OscillatorModel::new(p).expect("resonant model");
        let reference = |t: f64| {
            let (sin, cos) = (4.0 * t).sin_cos();
            [t * sin / 8.0, sin / 8.0 + t * cos / 2.0]
        };
        let (errors, _) = sampled_errors(&model, 0.005, 4000, reference);
        eprintln!("resonance h=0.005, T=20, max errors={errors:?}");
        state_budget(errors, [2e-6, 1e-5]);
        let endpoint = std::f64::consts::PI / 4.0;
        let at_endpoint = reference(endpoint);
        close(at_endpoint[0], 0.0, 1e-15);
        close(at_endpoint[1], -std::f64::consts::PI / 8.0, 1e-15);
        let errors = [16, 32, 64].map(|n| {
            sampled_errors(&model, endpoint / n as f64, n, |t| {
                if t == endpoint {
                    [0.0, -std::f64::consts::PI / 8.0]
                } else {
                    reference(t)
                }
            })
            .1
        });
        eprintln!(
            "resonance endpoint T=pi/4, N=[16,32,64], errors={errors:?}, ratios={:?}",
            [errors[0] / errors[1], errors[1] / errors[2]]
        );
        fourth_order(errors);
    }

    #[test]
    fn conservative_energy_drift_is_bounded_for_the_fixture_and_improves_on_refinement() {
        let model = OscillatorModel::new(fixture(0.0, 0.0, 0.0)).expect("conservative model");
        let drifts = [2000, 4000].map(|n| {
            let h = 10.0 / n as f64;
            let mut state = model.initial_state().expect("state");
            let e0 = model.observe(0.0, &state).expect("initial energy")[6].value_si;
            let mut maximum = 0.0_f64;
            for i in 0..=n {
                let t = i as f64 * h;
                let energy = model.observe(t, &state).expect("energy")[6].value_si;
                maximum = maximum.max((energy - e0).abs() / e0);
                if i < n {
                    state = Rk4.advance(&model, t, &state, h).expect("step").state;
                }
            }
            maximum
        });
        eprintln!("unforced c=0, T=10, h=[0.005,0.0025], relative energy drifts={drifts:?}");
        assert!(drifts[0] <= 1e-7);
        assert!(drifts[1] < drifts[0]);
        // This is a finite-horizon numerical drift check, not exact energy
        // conservation or symplecticity. The continuous energy identity is
        // checked separately in force_energy_and_power_identities_*.
    }

    #[test]
    fn same_build_reset_replay_repeats_bits_under_identical_fixed_step_conditions() {
        let model = OscillatorModel::new(fixture(0.8, 0.8, 4.0)).expect("model");
        let run = || {
            let mut state = model.initial_state().expect("reset initial state");
            let mut records = Vec::new();
            for i in 0..=1000 {
                let t = i as f64 * 0.005;
                records.push(state.iter().map(|v| v.to_bits()).collect::<Vec<_>>());
                records.push(
                    model
                        .observe(t, &state)
                        .expect("sample")
                        .iter()
                        .map(|o| o.value_si.to_bits())
                        .collect(),
                );
                if i < 1000 {
                    state = Rk4.advance(&model, t, &state, 0.005).expect("step").state;
                }
            }
            records
        };
        // Same process/build/model/solver/step sequence only. This makes no
        // promise of cross-platform or cross-toolchain bitwise equality.
        assert_eq!(run(), run());
    }
}
