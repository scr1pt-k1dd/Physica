use physica_core::{
    Dimension, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet, PhysicsError,
    Result, StateVariable, validate_state, validate_time,
};

/// SI parameter values for the nonlinear ideal simple pendulum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendulumParameters {
    pub length_m: f64,
    pub bob_mass_kg: f64,
    pub gravitational_acceleration_m_s2: f64,
    pub initial_angle_rad: f64,
}

impl Default for PendulumParameters {
    fn default() -> Self {
        Self {
            length_m: 1.0,
            bob_mass_kg: 1.0,
            gravitational_acceleration_m_s2: 9.80665,
            initial_angle_rad: 0.5,
        }
    }
}

/// Point-mass bob on a massless, inextensible rod; no drag, pivot friction,
/// drive, rod mass, or relativistic corrections.
///
/// With angle measured in radians from the vertically downward equilibrium,
/// positive counterclockwise, the equation is
/// `theta'' = -(g/L) sin(theta)`. State order is `[theta_rad, omega_rad_s]`.
///
/// Observations also publish `theta0*cos(sqrt(g/L)*t)`, the analytical
/// linearized solution for release from rest at t=0, in dimensionless radians.
/// Replacing sin(theta) by theta requires small angles; the resulting model
/// discrepancy depends on amplitude and horizon and is not a solver error.
/// Reference: https://openstax.org/books/university-physics-volume-1/pages/15-4-pendulums.
pub struct PendulumModel {
    metadata: ModelMetadata,
    parameters: ParameterSet,
}

impl PendulumModel {
    pub const ID: &'static str = "classical.simple-pendulum";

    pub fn new(parameters: PendulumParameters) -> Result<Self> {
        let metadata = metadata();
        let set = ParameterSet::from_metadata(
            &metadata,
            [
                ("length".into(), parameters.length_m),
                ("bob_mass".into(), parameters.bob_mass_kg),
                ("gravity".into(), parameters.gravitational_acceleration_m_s2),
                ("initial_angle".into(), parameters.initial_angle_rad),
            ],
        )?;
        Ok(Self {
            metadata,
            parameters: set,
        })
    }

    pub fn parameters_typed(&self) -> PendulumParameters {
        PendulumParameters {
            length_m: self.parameters.get("length").unwrap_or_default(),
            bob_mass_kg: self.parameters.get("bob_mass").unwrap_or_default(),
            gravitational_acceleration_m_s2: self.parameters.get("gravity").unwrap_or_default(),
            initial_angle_rad: self.parameters.get("initial_angle").unwrap_or_default(),
        }
    }

    /// Finite-amplitude period for release from rest at |theta0| < pi.
    /// At theta0=0 this returns the small-oscillation limit. Uses the
    /// complementary modulus directly to avoid cancellation near pi.
    /// Reference: NIST DLMF 19.8.5, https://dlmf.nist.gov/19.8#E5.
    pub fn exact_period_s(&self) -> Result<f64> {
        let p = self.parameters_typed();
        let amplitude = p.initial_angle_rad.abs();
        if amplitude >= std::f64::consts::PI {
            return Err(PhysicsError::InvalidParameter {
                key: "initial_angle".into(),
                reason: "finite-amplitude period requires |theta0| < pi radians".into(),
            });
        }
        let integral = complete_elliptic_k_agm((0.5 * amplitude).cos())?;
        positive_period(4.0 * period_scale(p) * integral)
    }

    /// Small-angle limit; returns an error if the result cannot be represented.
    pub fn small_angle_period_s(&self) -> Result<f64> {
        let p = self.parameters_typed();
        positive_period(2.0 * std::f64::consts::PI * period_scale(p))
    }
}

impl OdeModel for PendulumModel {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }

    fn mechanical_system(&self) -> Option<physica_core::MechanicalSystem> {
        Some(physica_core::MechanicalSystem {
            degrees_of_freedom: 1,
            velocity_independent: true,
        })
    }

    fn with_parameters(&self, parameters: ParameterSet) -> Result<Box<dyn OdeModel>> {
        self.metadata.validate_parameters(&parameters)?;
        Ok(Box::new(Self {
            metadata: metadata(),
            parameters,
        }))
    }

    fn initial_state(&self) -> Result<Vec<f64>> {
        let state = vec![
            self.parameters.get("initial_angle").unwrap_or_default(),
            0.0,
        ];
        validate_state(2, &state)?;
        Ok(state)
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
        let length = self.parameters.get("length").unwrap_or_default();
        let gravity = self.parameters.get("gravity").unwrap_or_default();
        output[0] = state[1];
        output[1] = -(gravity / length) * state[0].sin();
        if output.iter().any(|value| !value.is_finite()) {
            return Err(PhysicsError::InvalidState(
                "pendulum derivative is non-finite".into(),
            ));
        }
        Ok(())
    }

    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<Observable>> {
        validate_time(time_s)?;
        validate_state(2, state)?;
        let p = self.parameters_typed();
        // Form energy amplitudes before squaring: sqrt(m) L omega / sqrt(2)
        // and sqrt(2 m g L) sin(theta/2). This avoids squaring tiny angles
        // before applying a large mass, and avoids forming L² prematurely.
        let kinetic_amplitude =
            std::f64::consts::FRAC_1_SQRT_2 * p.bob_mass_kg.sqrt() * p.length_m * state[1];
        let potential_amplitude = std::f64::consts::SQRT_2
            * p.bob_mass_kg.sqrt()
            * (0.5 * state[0]).sin()
            * p.gravitational_acceleration_m_s2.sqrt()
            * p.length_m.sqrt();
        let kinetic = kinetic_amplitude.powi(2);
        let potential = potential_amplitude.powi(2);
        let energy = kinetic + potential;
        if (kinetic == 0.0 && state[1] != 0.0)
            || (potential == 0.0 && (0.5 * state[0]).sin() != 0.0)
        {
            return Err(PhysicsError::InvalidState(
                "pendulum energy underflow; rescale the model parameters".into(),
            ));
        }
        if !energy.is_finite() {
            return Err(PhysicsError::InvalidState(
                "pendulum energy is non-finite".into(),
            ));
        }
        let small_angle_reference = small_angle_reference(p, time_s)?;
        Ok(vec![
            Observable {
                id: "angle".into(),
                label: "Angle".into(),
                value_si: state[0],
                dimension: Dimension::DIMENSIONLESS,
                unit: "rad".into(),
            },
            Observable {
                id: "angular_velocity".into(),
                label: "Angular velocity".into(),
                value_si: state[1],
                dimension: Dimension::inverse_time(),
                unit: "rad/s".into(),
            },
            Observable {
                id: "kinetic_energy".into(),
                label: "Kinetic energy".into(),
                value_si: kinetic,
                dimension: Dimension::energy(),
                unit: "J".into(),
            },
            Observable {
                id: "potential_energy".into(),
                label: "Potential energy".into(),
                value_si: potential,
                dimension: Dimension::energy(),
                unit: "J".into(),
            },
            Observable {
                id: "total_energy".into(),
                label: "Total energy".into(),
                value_si: energy,
                dimension: Dimension::energy(),
                unit: "J".into(),
            },
            Observable {
                id: "small_angle_reference".into(),
                label: "Small-angle approximation".into(),
                value_si: small_angle_reference,
                dimension: Dimension::DIMENSIONLESS,
                unit: "rad".into(),
            },
        ])
    }
}

fn metadata() -> ModelMetadata {
    ModelMetadata {
        id: PendulumModel::ID.into(),
        version: 1,
        title: "Nonlinear simple pendulum".into(),
        description: "A point-mass bob on an ideal massless rod, released from rest.".into(),
        assumptions: vec![
            "Point mass and massless, inextensible rod".into(),
            "Uniform constant gravitational field".into(),
            "No drag, pivot friction, or external drive".into(),
            "Angle is measured in radians from vertically downward equilibrium".into(),
        ],
        references: vec![
            "https://phys.libretexts.org/Courses/Prince_Georges_Community_College/General_Physics_I:_Classical_Mechanics/66:_Appendices/66.19:_The_Simple_Plane_Pendulum-_Exact_Solution".into(),
        ],
        parameters: vec![
            parameter("length", "Length", "Rod length", Dimension::LENGTH, "m", 1.0, Some(f64::MIN_POSITIVE)),
            parameter("bob_mass", "Bob mass", "Mass of the bob; affects energy but cancels from the equation of motion", Dimension::MASS, "kg", 1.0, Some(f64::MIN_POSITIVE)),
            parameter("gravity", "Gravity", "Gravitational acceleration magnitude", Dimension::acceleration(), "m/s²", 9.80665, Some(f64::MIN_POSITIVE)),
            parameter("initial_angle", "Initial angle", "Initial angle from downward vertical; released from rest", Dimension::DIMENSIONLESS, "rad", 0.5, None),
        ],
        state: vec![
            StateVariable { id: "angle".into(), label: "Angle".into(), dimension: Dimension::DIMENSIONLESS, unit: "rad".into() },
            StateVariable { id: "angular_velocity".into(), label: "Angular velocity".into(), dimension: Dimension::inverse_time(), unit: "rad/s".into() },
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
    min_si: Option<f64>,
) -> ModelParameter {
    ModelParameter {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        dimension,
        unit: unit.into(),
        default_si,
        min_si,
        max_si: None,
    }
}

/// Arithmetic-geometric mean evaluation of the complete elliptic integral
/// K(k) from its complementary modulus k'=cos(|theta0|/2), 0 < k' <= 1.
fn complete_elliptic_k_agm(complement: f64) -> Result<f64> {
    if !complement.is_finite() || complement <= 0.0 || complement > 1.0 {
        return Err(PhysicsError::InvalidParameter {
            key: "initial_angle".into(),
            reason: "finite-amplitude period requires |theta0| < pi radians".into(),
        });
    }
    let mut a = 1.0;
    let mut b = complement;
    for _ in 0..64 {
        let next_a = 0.5 * (a + b);
        let next_b = (a * b).sqrt();
        if (next_a - next_b).abs() <= 4.0 * f64::EPSILON * next_a {
            return Ok(std::f64::consts::PI / (2.0 * next_a));
        }
        a = next_a;
        b = next_b;
    }
    Err(PhysicsError::Model(
        "elliptic integral AGM did not converge".into(),
    ))
}

fn period_scale(p: PendulumParameters) -> f64 {
    // Taking square roots first avoids overflow/underflow in L/g when the
    // final period is representable, e.g. L=1e200 and g=1e-200.
    p.length_m.sqrt() / p.gravitational_acceleration_m_s2.sqrt()
}

/// Linearized release-from-rest reference; the caller validates time/state.
fn small_angle_reference(p: PendulumParameters, time_s: f64) -> Result<f64> {
    // Zero amplitude is identically zero even if a nonzero-amplitude phase
    // would overflow. Do not form that phase, or evaluate its cosine.
    if p.initial_angle_rad == 0.0 {
        return Ok(0.0);
    }
    // Square roots first avoid premature overflow/underflow in g/L when the
    // frequency and final phase are representable (e.g. g/L = 1e+/-400).
    let frequency_rad_s = p.gravitational_acceleration_m_s2.sqrt() / p.length_m.sqrt();
    let phase = frequency_rad_s * time_s;
    if !phase.is_finite() || (phase == 0.0 && time_s != 0.0) {
        return Err(PhysicsError::InvalidTime(
            "pendulum small-angle reference phase is outside the representable range".into(),
        ));
    }
    let reference = p.initial_angle_rad * phase.cos();
    if !reference.is_finite() {
        return Err(PhysicsError::InvalidState(
            "pendulum small-angle reference is non-finite".into(),
        ));
    }
    Ok(reference)
}

fn positive_period(period: f64) -> Result<f64> {
    if period.is_finite() && period > 0.0 {
        Ok(period)
    } else {
        Err(PhysicsError::InvalidState(
            "pendulum period is outside the representable positive range".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use physica_core::{Dimension, OdeModel, PhysicsError};
    use physica_integrators::{Rk4, Stepper, VelocityVerlet};

    use super::{PendulumModel, PendulumParameters};

    #[test]
    fn pendulum_declares_mechanical_layout_and_verlet_converges_over_finite_time() {
        let model = PendulumModel::new(PendulumParameters {
            length_m: 2.0,
            gravitational_acceleration_m_s2: 8.0,
            initial_angle_rad: 0.8,
            ..Default::default()
        })
        .expect("model");
        let capability = model.mechanical_system().expect("mechanical system");
        assert_eq!(capability.degrees_of_freedom, 1);
        assert!(capability.velocity_independent);
        let run = |method: &dyn Stepper, dt: f64, steps: usize| {
            let mut state = model.initial_state().expect("initial state");
            for index in 0..steps {
                state = method
                    .advance(&model, index as f64 * dt, &state, dt)
                    .expect("valid mechanical step")
                    .state;
            }
            state
        };
        let reference = run(&Rk4, 0.00025, 4000);
        let error = |state: Vec<f64>| {
            state
                .iter()
                .zip(&reference)
                .map(|(actual, expected)| (actual - expected).abs())
                .fold(0.0, f64::max)
        };
        let coarse = error(run(&VelocityVerlet, 0.02, 50));
        let fine = error(run(&VelocityVerlet, 0.01, 100));
        assert!(fine < coarse / 3.9, "coarse={coarse}, fine={fine}");
        assert!(fine < 1e-4);
    }

    #[test]
    fn reference_is_appended_with_radian_units_and_uses_release_angle_at_t0() {
        for initial_angle_rad in [-0.2, 0.0, 0.2] {
            let model = PendulumModel::new(PendulumParameters {
                initial_angle_rad,
                ..Default::default()
            })
            .expect("model");
            // The reference uses the configured release angle, not the
            // supplied instantaneous nonlinear state.
            let observations = model.observe(0.0, &[0.125, -0.25]).expect("observations");
            let schema: Vec<_> = observations
                .iter()
                .map(|value| (value.id.as_str(), value.dimension, value.unit.as_str()))
                .collect();
            assert_eq!(
                schema,
                [
                    ("angle", Dimension::DIMENSIONLESS, "rad"),
                    ("angular_velocity", Dimension::inverse_time(), "rad/s"),
                    ("kinetic_energy", Dimension::energy(), "J"),
                    ("potential_energy", Dimension::energy(), "J"),
                    ("total_energy", Dimension::energy(), "J"),
                    ("small_angle_reference", Dimension::DIMENSIONLESS, "rad"),
                ]
            );
            assert_eq!(observations[0].value_si, 0.125);
            assert_eq!(observations[1].value_si, -0.25);
            assert_eq!(observations[5].label, "Small-angle approximation");
            assert_eq!(observations[5].value_si, initial_angle_rad);
            assert_eq!(model.metadata().version, 1);
        }
    }

    #[test]
    fn reference_matches_quarter_half_and_full_period_oracles_for_both_signs() {
        // L=2 m, g=8 m/s² gives frequency 2 rad/s and T0=pi s.
        // Expected values below are the cosine quadrant identities, without
        // consulting either period API or a numerical pendulum trajectory.
        let cases = [
            (-1.0, 1.0),
            (-0.5, -1.0),
            (-0.25, 0.0),
            (0.0, 1.0),
            (0.25, 0.0),
            (0.5, -1.0),
            (0.75, 0.0),
            (1.0, 1.0),
            (1.25, 0.0),
            (1.5, -1.0),
            (1.75, 0.0),
            (2.0, 1.0),
        ];
        for amplitude in [-0.2, 0.2] {
            let model = PendulumModel::new(PendulumParameters {
                length_m: 2.0,
                gravitational_acceleration_m_s2: 8.0,
                initial_angle_rad: amplitude,
                ..Default::default()
            })
            .expect("model");
            for (periods, factor) in cases {
                let time_s = periods * std::f64::consts::PI;
                let value = reference_at(&model, time_s, &[0.0, 0.0]);
                assert!(
                    (value - amplitude * factor).abs() < 2.0e-15,
                    "amplitude={amplitude}, t={time_s}, value={value}"
                );
            }
        }
    }

    #[test]
    fn reference_handles_representable_phase_despite_extreme_gravity_length_ratio() {
        for (length_m, gravity, time_s) in [(1e200, 1e-200, 1e200), (1e-200, 1e200, 1e-200)] {
            let model = PendulumModel::new(PendulumParameters {
                length_m,
                gravitational_acceleration_m_s2: gravity,
                initial_angle_rad: 0.25,
                ..Default::default()
            })
            .expect("finite positive parameters");
            // Phase is one radian. cos(1)=0.5403023058681397174... .
            let expected = 0.25 * 0.540_302_305_868_139_8;
            for signed_time in [-time_s, time_s] {
                let value = reference_at(&model, signed_time, &[0.0, 0.0]);
                assert!((value - expected).abs() < 2.0e-15);
            }
        }
    }

    #[test]
    fn reference_rejects_unrepresentable_phase_before_trigonometry() {
        let model = PendulumModel::new(PendulumParameters {
            length_m: f64::MIN_POSITIVE,
            gravitational_acceleration_m_s2: f64::MAX,
            initial_angle_rad: 0.25,
            ..Default::default()
        })
        .expect("finite positive parameters");
        assert_eq!(reference_at(&model, 0.0, &[0.0, 0.0]), 0.25);
        for time_s in [-f64::MAX, f64::MAX] {
            let error = model
                .observe(time_s, &[0.0, 0.0])
                .expect_err("phase overflow");
            assert!(matches!(
                error,
                PhysicsError::InvalidTime(reason) if reason.contains("small-angle reference phase")
            ));
        }
        let slow_model = PendulumModel::new(PendulumParameters {
            length_m: f64::MAX,
            gravitational_acceleration_m_s2: f64::MIN_POSITIVE,
            initial_angle_rad: 0.25,
            ..Default::default()
        })
        .expect("finite positive parameters");
        for time_s in [-f64::from_bits(1), f64::from_bits(1)] {
            let error = slow_model
                .observe(time_s, &[0.0, 0.0])
                .expect_err("nonzero phase underflows");
            assert!(matches!(
                error,
                PhysicsError::InvalidTime(reason) if reason.contains("small-angle reference phase")
            ));
        }
    }

    #[test]
    fn zero_reference_skips_phase_but_still_validates_time_and_state() {
        for initial_angle_rad in [-0.0, 0.0] {
            let model = PendulumModel::new(PendulumParameters {
                length_m: f64::MIN_POSITIVE,
                gravitational_acceleration_m_s2: f64::MAX,
                initial_angle_rad,
                ..Default::default()
            })
            .expect("finite positive parameters");
            for time_s in [-f64::MAX, 0.0, f64::MAX] {
                assert_eq!(reference_at(&model, time_s, &[0.0, 0.0]), 0.0);
            }
            for time_s in [f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
                assert!(matches!(
                    model.observe(time_s, &[0.0, 0.0]),
                    Err(PhysicsError::InvalidTime(_))
                ));
            }
            for bad_state in [&[][..], &[0.0][..], &[0.0, 0.0, 0.0][..]] {
                assert!(matches!(
                    model.observe(0.0, bad_state),
                    Err(PhysicsError::StateDimension { .. })
                ));
            }
            for bad in [f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
                for bad_state in [[bad, 0.0], [0.0, bad]] {
                    assert!(matches!(
                        model.observe(0.0, &bad_state),
                        Err(PhysicsError::NonFinite {
                            context: "state",
                            ..
                        })
                    ));
                }
            }
        }
    }

    #[test]
    fn small_amplitude_comparison_separates_model_discrepancy_from_grid_refinement() {
        let model = PendulumModel::new(PendulumParameters {
            initial_angle_rad: 0.01,
            ..Default::default()
        })
        .expect("model");
        let horizon_s = 2.0 * model.small_angle_period_s().expect("reference period");
        let coarse_steps = 512;
        let coarse_dt_s = horizon_s / coarse_steps as f64;
        let fine_dt_s = 0.5 * coarse_dt_s;
        let mut coarse = model.initial_state().expect("state");
        let mut fine = coarse.clone();
        let mut max_model_discrepancy = 0.0_f64;
        let mut max_grid_difference = 0.0_f64;
        for index in 0..=coarse_steps {
            let time_s = index as f64 * coarse_dt_s;
            let reference = reference_at(&model, time_s, &fine);
            max_model_discrepancy = max_model_discrepancy.max((fine[0] - reference).abs());
            max_grid_difference = max_grid_difference.max((coarse[0] - fine[0]).abs());
            if index < coarse_steps {
                coarse = Rk4
                    .advance(&model, time_s, &coarse, coarse_dt_s)
                    .expect("coarse nonlinear step")
                    .state;
                for substep in 0..2 {
                    let fine_time_s = (2 * index + substep) as f64 * fine_dt_s;
                    fine = Rk4
                        .advance(&model, fine_time_s, &fine, fine_dt_s)
                        .expect("fine nonlinear step")
                        .state;
                }
            }
        }
        // Case-specific educational comparison budget, over two T0 only.
        // The positive lower bound records a resolved model discrepancy:
        // improving RK4 cannot make the nonlinear and linearized models equal.
        assert!(
            (1.0e-7..1.0e-6).contains(&max_model_discrepancy),
            "nonlinear/linearized difference={max_model_discrepancy:e} rad"
        );
        // Refinement is checked separately; this difference is a resolution
        // diagnostic, not a certified bound on either grid's true error.
        assert!(
            max_grid_difference < 1.0e-9,
            "512/1024-step angle difference={max_grid_difference:e} rad"
        );
    }

    #[test]
    fn zero_angle_remains_at_equilibrium() {
        let model = PendulumModel::new(PendulumParameters {
            initial_angle_rad: 0.0,
            ..Default::default()
        })
        .expect("valid parameters");
        let state = model.initial_state().expect("initial state");
        let mut derivative = vec![0.0; 2];
        model
            .derivative(0.0, &state, &mut derivative)
            .expect("derivative");
        assert_eq!(derivative, [0.0, 0.0]);
        let obs = model.observe(0.0, &state).expect("observations");
        assert_eq!(
            obs.iter()
                .find(|x| x.id == "total_energy")
                .map(|x| x.value_si),
            Some(0.0)
        );
    }

    #[test]
    fn finite_amplitude_period_exceeds_small_angle_period() {
        let model = PendulumModel::new(PendulumParameters {
            initial_angle_rad: 1.0,
            ..Default::default()
        })
        .expect("valid parameters");
        assert!(
            model.exact_period_s().expect("finite period")
                > model.small_angle_period_s().expect("small-angle limit")
        );
    }

    #[test]
    fn interpolated_period_regression_at_one_radian() {
        let model = PendulumModel::new(PendulumParameters {
            initial_angle_rad: 1.0,
            ..Default::default()
        })
        .expect("valid parameters");
        let exact = model.exact_period_s().expect("finite amplitude period");
        let coarse_error = (measure_period(&model, 0.04) - exact).abs();
        let fine_error = (measure_period(&model, 0.01) - exact).abs();
        assert!(
            fine_error < coarse_error / 2.0,
            "coarse error {coarse_error:e}, fine error {fine_error:e}"
        );
        assert!(fine_error < 5.0e-5, "fine period error {fine_error:e}");
    }

    #[test]
    fn period_query_checks_original_angle_and_near_separatrix() {
        for angle in [std::f64::consts::PI, -std::f64::consts::PI, 4.0, -4.0, 7.0] {
            let model = PendulumModel::new(PendulumParameters {
                initial_angle_rad: angle,
                ..Default::default()
            })
            .expect("ODE accepts finite angles");
            assert!(model.exact_period_s().is_err());
        }
        let model = PendulumModel::new(PendulumParameters {
            initial_angle_rad: std::f64::consts::PI - 1.0e-8,
            ..Default::default()
        })
        .expect("model");
        // Independent 70-digit reference from review, for the binary64 angle.
        let reference = 26.185_212_646_029_616;
        assert!((model.exact_period_s().expect("finite period") - reference).abs() < 1e-12);
    }

    #[test]
    fn periods_handle_representable_extreme_scales_and_reject_overflow() {
        for (length_m, gravity, scale) in [(1e200, 1e-200, 1e200), (1e-200, 1e200, 1e-200)] {
            let model = PendulumModel::new(PendulumParameters {
                length_m,
                gravitational_acceleration_m_s2: gravity,
                initial_angle_rad: 1.0,
                ..Default::default()
            })
            .expect("finite positive scales");
            assert!(
                (model.small_angle_period_s().expect("period") / scale
                    - 2.0 * std::f64::consts::PI)
                    .abs()
                    < 1e-13
            );
            assert!(
                (model.exact_period_s().expect("period") / scale - 6.699_975_664_370_453).abs()
                    < 1e-13
            );
        }
        let model = PendulumModel::new(PendulumParameters {
            length_m: f64::MAX,
            gravitational_acceleration_m_s2: f64::MIN_POSITIVE,
            ..Default::default()
        })
        .expect("finite parameters");
        assert!(model.exact_period_s().is_err());
        assert!(model.small_angle_period_s().is_err());
    }

    #[test]
    fn small_nonzero_angle_has_nonzero_potential_energy() {
        let model = PendulumModel::new(Default::default()).expect("model");
        let values = model.observe(0.0, &[1e-8, 0.0]).expect("energy");
        let potential = values
            .iter()
            .find(|v| v.id == "potential_energy")
            .expect("U")
            .value_si;
        assert!((potential / 4.903_325e-16 - 1.0).abs() < 1e-14);
    }

    #[test]
    fn energy_scales_before_squaring_tiny_angles_or_velocities() {
        let model = PendulumModel::new(PendulumParameters {
            bob_mass_kg: 1e200,
            initial_angle_rad: 1e-200,
            ..Default::default()
        })
        .expect("model");
        let values = model.observe(0.0, &[1e-200, 1e-200]).expect("energy");
        let get = |id| {
            values
                .iter()
                .find(|v| v.id == id)
                .expect("observable")
                .value_si
        };
        assert!((get("potential_energy") / 4.903_325e-200 - 1.0).abs() < 1e-14);
        assert!((get("kinetic_energy") / 5e-201 - 1.0).abs() < 1e-14);
    }

    #[test]
    fn fixed_endpoint_state_refinement_has_fourth_order() {
        let model = PendulumModel::new(PendulumParameters {
            initial_angle_rad: 1.0,
            ..Default::default()
        })
        .expect("model");
        // Independent series reference (70 decimal digits) in the scientific
        // review. At one quarter-period theta=0 for release from rest.
        let quarter = 2.139_502_939_337_562 / 4.0;
        let mut errors = Vec::new();
        for n in [16, 32, 64] {
            let h = quarter / n as f64;
            let mut state = model.initial_state().expect("state");
            for i in 0..n {
                state = Rk4
                    .advance(&model, i as f64 * h, &state, h)
                    .expect("step")
                    .state;
            }
            errors.push(state[0].abs());
        }
        // Asymptotic factor 2^4. The band permits higher-order terms while
        // distinguishing this from the separate event interpolation test.
        for pair in errors.windows(2) {
            assert!(
                (14.0..18.0).contains(&(pair[0] / pair[1])),
                "errors: {errors:?}"
            );
        }
    }

    #[test]
    fn restoring_acceleration_has_expected_sign() {
        let model = PendulumModel::new(PendulumParameters::default()).expect("model");
        let mut derivative = vec![0.0; 2];
        model
            .derivative(0.0, &[0.25, 0.0], &mut derivative)
            .expect("derivative");
        assert_eq!(derivative[0], 0.0);
        assert!(derivative[1] < 0.0);
    }

    #[test]
    fn rejects_non_positive_length() {
        let result = PendulumModel::new(PendulumParameters {
            length_m: 0.0,
            ..Default::default()
        });
        assert!(result.is_err());
    }

    fn reference_at(model: &PendulumModel, time_s: f64, state: &[f64]) -> f64 {
        model
            .observe(time_s, state)
            .expect("finite observations")
            .iter()
            .find(|value| value.id == "small_angle_reference")
            .expect("small-angle reference")
            .value_si
    }

    fn measure_period(model: &PendulumModel, dt_s: f64) -> f64 {
        let mut state = model.initial_state().expect("initial state");
        let mut crossings_s = Vec::with_capacity(2);
        let max_steps = (4.0 / dt_s).ceil() as usize;
        for index in 0..max_steps {
            let time_s = index as f64 * dt_s;
            let next = Rk4
                .advance(model, time_s, &state, dt_s)
                .expect("finite pendulum step")
                .state;
            if state[0] * next[0] < 0.0 {
                let fraction = state[0] / (state[0] - next[0]);
                crossings_s.push(time_s + fraction * dt_s);
                if crossings_s.len() == 2 {
                    return 2.0 * (crossings_s[1] - crossings_s[0]);
                }
            }
            state = next;
        }
        panic!("did not observe two zero crossings within the reference horizon");
    }
}
