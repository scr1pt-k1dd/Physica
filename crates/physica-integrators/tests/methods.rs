use physica_core::{
    Dimension, MechanicalSystem, ModelMetadata, Observable, OdeModel, ParameterSet, Result,
    StateVariable, validate_state,
};
use physica_integrators::{
    AdaptiveConfig, AdaptiveRk45, Leapfrog, Rk4, SemiImplicitEuler, Stepper, VelocityVerlet,
};

#[derive(Clone, Copy)]
enum Equation {
    Harmonic,
    Damped,
    ConstantAcceleration,
    Exponential,
    RapidExponential,
    TimeAcceleration,
}

struct Reference {
    metadata: ModelMetadata,
    parameters: ParameterSet,
    equation: Equation,
    capability: Option<MechanicalSystem>,
}

impl Reference {
    fn new(equation: Equation) -> Self {
        let n = if matches!(equation, Equation::Exponential | Equation::RapidExponential) {
            1
        } else {
            2
        };
        let metadata = ModelMetadata {
            id: "test.reference".into(),
            version: 1,
            title: "Reference equation".into(),
            description: "Analytical test fixture".into(),
            assumptions: vec![],
            references: vec![],
            parameters: vec![],
            state: (0..n)
                .map(|i| StateVariable {
                    id: format!("s{i}"),
                    label: format!("s{i}"),
                    dimension: if n == 1 {
                        Dimension::DIMENSIONLESS
                    } else if i == 0 {
                        Dimension::LENGTH
                    } else {
                        Dimension::velocity()
                    },
                    unit: if n == 1 {
                        "1"
                    } else if i == 0 {
                        "m"
                    } else {
                        "m/s"
                    }
                    .into(),
                })
                .collect(),
        };
        Self {
            parameters: metadata.default_parameters(),
            metadata,
            equation,
            capability: if n == 2 {
                Some(MechanicalSystem {
                    degrees_of_freedom: 1,
                    velocity_independent: !matches!(equation, Equation::Damped),
                })
            } else {
                None
            },
        }
    }
}

impl OdeModel for Reference {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }
    fn with_parameters(&self, parameters: ParameterSet) -> Result<Box<dyn OdeModel>> {
        self.metadata.validate_parameters(&parameters)?;
        Ok(Box::new(Self::new(self.equation)))
    }
    fn initial_state(&self) -> Result<Vec<f64>> {
        Ok(
            if matches!(
                self.equation,
                Equation::Exponential | Equation::RapidExponential
            ) {
                vec![1.0]
            } else {
                vec![1.0, 0.0]
            },
        )
    }
    fn derivative(&self, time: f64, y: &[f64], out: &mut [f64]) -> Result<()> {
        validate_state(self.metadata.state.len(), y)?;
        match self.equation {
            Equation::Exponential => out[0] = y[0],
            // Rate 1e14 s^-1 gives order-one evolution in a 1e-14 s interval.
            Equation::RapidExponential => out[0] = 1e14 * y[0],
            Equation::Harmonic => {
                out[0] = y[1];
                out[1] = -y[0];
            }
            Equation::Damped => {
                out[0] = y[1];
                out[1] = -y[0] - 0.5 * y[1];
            }
            Equation::ConstantAcceleration => {
                out[0] = y[1];
                out[1] = 2.0;
            }
            Equation::TimeAcceleration => {
                out[0] = y[1];
                out[1] = time;
            }
        }
        Ok(())
    }
    fn observe(&self, _: f64, _: &[f64]) -> Result<Vec<Observable>> {
        Ok(vec![])
    }
    fn mechanical_system(&self) -> Option<MechanicalSystem> {
        self.capability
    }
}

fn integrate(method: &dyn Stepper, model: &Reference, dt: f64, steps: usize) -> Vec<f64> {
    let mut state = model.initial_state().expect("initial state");
    for i in 0..steps {
        state = method
            .advance(model, i as f64 * dt, &state, dt)
            .expect("valid step")
            .state;
    }
    state
}

#[test]
fn mechanical_orders_match_harmonic_reference_at_fixed_endpoint() {
    let model = Reference::new(Equation::Harmonic);
    for (method, minimum_ratio, maximum_ratio) in [
        (&SemiImplicitEuler as &dyn Stepper, 1.8, 2.2),
        (&VelocityVerlet as &dyn Stepper, 3.7, 4.3),
        (&Leapfrog as &dyn Stepper, 3.7, 4.3),
    ] {
        let error = |dt, steps| {
            let state = integrate(method, &model, dt, steps);
            (state[0] - 1.0_f64.cos()).hypot(state[1] + 1.0_f64.sin())
        };
        let coarse = error(0.1, 10);
        let fine = error(0.05, 20);
        let ratio = coarse / fine;
        assert!(
            (minimum_ratio..maximum_ratio).contains(&ratio),
            "{}: {ratio}",
            method.id()
        );
        assert!(fine < 0.03);
    }
}

#[test]
fn verlet_and_leapfrog_match_constant_acceleration_and_keep_synchronized_velocity() {
    let model = Reference::new(Equation::ConstantAcceleration);
    for method in [&VelocityVerlet as &dyn Stepper, &Leapfrog] {
        let result = method.advance(&model, 0.0, &[1.0, 3.0], 0.5).expect("step");
        assert!((result.state[0] - 2.75).abs() < 1e-14);
        assert!((result.state[1] - 4.0).abs() < 1e-14);
    }
}

#[test]
fn conservative_oscillator_energy_error_stays_bounded_in_documented_case() {
    let model = Reference::new(Equation::Harmonic);
    for method in [&VelocityVerlet as &dyn Stepper, &Leapfrog] {
        let mut state = vec![1.0, 0.0];
        let mut maximum: f64 = 0.0;
        for i in 0..10_000 {
            state = method
                .advance(&model, i as f64 * 0.1, &state, 0.1)
                .expect("step")
                .state;
            maximum = maximum.max((0.5 * (state[0] * state[0] + state[1] * state[1]) - 0.5).abs());
        }
        assert!(maximum < 0.0013, "{}: {maximum}", method.id());
        assert!(maximum > 1e-5, "energy is not exactly conserved");
    }
}

#[test]
fn time_dependent_force_uses_appropriate_stage_time() {
    let model = Reference::new(Equation::TimeAcceleration);
    let velocity = |method: &dyn Stepper| {
        method
            .advance(&model, 2.0, &[0.0, 0.0], 0.25)
            .expect("step")
            .state[1]
    };
    let exact = 0.5 * (2.25_f64.powi(2) - 2.0_f64.powi(2));
    assert!((velocity(&VelocityVerlet) - exact).abs() < 1e-14);
    assert!((velocity(&Leapfrog) - exact).abs() < 1e-14);
}

#[test]
fn second_order_methods_reject_missing_malformed_and_incompatible_capabilities() {
    let mut model = Reference::new(Equation::Harmonic);
    model.capability = None;
    for method in [
        &SemiImplicitEuler as &dyn Stepper,
        &VelocityVerlet,
        &Leapfrog,
    ] {
        assert!(method.advance(&model, 0.0, &[1.0, 0.0], 0.1).is_err());
    }
    for n in [0, 2, usize::MAX] {
        model.capability = Some(MechanicalSystem {
            degrees_of_freedom: n,
            velocity_independent: true,
        });
        assert!(
            VelocityVerlet
                .advance(&model, 0.0, &[1.0, 0.0], 0.1)
                .is_err()
        );
    }
    model.capability = Some(MechanicalSystem {
        degrees_of_freedom: 1,
        velocity_independent: true,
    });
    model.metadata.state[1].dimension = Dimension::TIME;
    for method in [
        &SemiImplicitEuler as &dyn Stepper,
        &VelocityVerlet,
        &Leapfrog,
    ] {
        assert!(method.advance(&model, 0.0, &[1.0, 0.0], 0.1).is_err());
    }
    let damped = Reference::new(Equation::Damped);
    assert!(
        SemiImplicitEuler
            .advance(&damped, 0.0, &[1.0, 0.0], 0.1)
            .is_ok()
    );
    assert!(
        VelocityVerlet
            .advance(&damped, 0.0, &[1.0, 0.0], 0.1)
            .is_err()
    );
    assert!(Leapfrog.advance(&damped, 0.0, &[1.0, 0.0], 0.1).is_err());
}

#[test]
fn every_new_method_rejects_invalid_time_state_and_nonfinite_results() {
    let model = Reference::new(Equation::Harmonic);
    for method in [
        &SemiImplicitEuler as &dyn Stepper,
        &VelocityVerlet,
        &Leapfrog,
        &AdaptiveRk45::default(),
    ] {
        for dt in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(method.advance(&model, 0.0, &[1.0, 0.0], dt).is_err());
        }
        assert!(method.advance(&model, 1e100, &[1.0, 0.0], 0.01).is_err());
        assert!(
            method
                .advance(&model, f64::MAX, &[1.0, 0.0], f64::MAX)
                .is_err()
        );
        assert!(method.advance(&model, 0.0, &[1.0], 0.1).is_err());
        assert!(method.advance(&model, 0.0, &[1.0, f64::NAN], 0.1).is_err());
        assert!(
            method
                .advance(&model, 0.0, &[f64::MAX, f64::MAX], 100.0)
                .is_err()
        );
    }
}

#[test]
fn dormand_prince_controls_error_and_reports_rejected_and_accepted_trials() {
    let model = Reference::new(Equation::Exponential);
    let method = AdaptiveRk45::new(AdaptiveConfig {
        rtol: 1e-10,
        atol: 1e-12,
        ..Default::default()
    })
    .expect("config");
    let result = method
        .advance_with_diagnostics(&model, 0.0, &[1.0], 2.0)
        .expect("step");
    assert!((result.step.state[0] - 2.0_f64.exp()).abs() < 2e-9);
    assert!(result.diagnostics.accepted_substeps > 1);
    assert!(result.diagnostics.rejected_substeps > 0);
    assert!(result.diagnostics.max_scaled_error <= 1.0);
    assert_eq!(
        result.step.diagnostics.derivative_evaluations,
        7 * (result.diagnostics.accepted_substeps + result.diagnostics.rejected_substeps)
    );
}

#[test]
fn tighter_adaptive_tolerance_improves_reference_error() {
    let model = Reference::new(Equation::Exponential);
    let error = |tolerance| {
        let method = AdaptiveRk45::new(AdaptiveConfig {
            rtol: tolerance,
            atol: tolerance * 0.01,
            ..Default::default()
        })
        .expect("config");
        (method
            .advance(&model, 0.0, &[1.0], 3.0)
            .expect("step")
            .state[0]
            - 3.0_f64.exp())
        .abs()
    };
    assert!(error(1e-10) < error(1e-4) * 0.001);
}

#[test]
fn adaptive_rejection_limit_allows_retry_and_overflowing_ratio_refines() {
    let model = Reference::new(Equation::Exponential);
    // The h=1 embedded estimate has scaled error ~1.924. The controller's
    // reduced h~0.78957 retry has error ~0.801, so one rejection suffices.
    let method = AdaptiveRk45::new(AdaptiveConfig {
        rtol: 1e-4,
        atol: 1e-6,
        max_rejections: 1,
        ..Default::default()
    })
    .expect("config");
    let result = method
        .advance_with_diagnostics(&model, 0.0, &[1.0], 1.0)
        .expect("retry");
    assert_eq!(result.diagnostics.rejected_substeps, 1);
    assert!((result.step.state[0] - 1.0_f64.exp()).abs() < 5e-5);

    let tiny = f64::from_bits(1);
    let method = AdaptiveRk45::new(AdaptiveConfig {
        rtol: tiny,
        atol: tiny,
        min_step_s: 1e-30,
        max_rejections: 5,
        ..Default::default()
    })
    .expect("finite positive tolerances");
    let error = method
        .advance(&model, 0.0, &[1.0], 1.0)
        .expect_err("budget");
    // A finite estimate divided by a tiny valid scale can overflow. It must
    // trigger rejected trials rather than immediately reject the finite input.
    assert!(
        error.to_string().contains("rejected-step budget"),
        "{error}"
    );
}

#[test]
fn adaptive_sampling_hits_requested_interval_without_interpolation() {
    let model = Reference::new(Equation::TimeAcceleration);
    let result = AdaptiveRk45::default()
        .advance(&model, 2.0, &[0.0, 0.0], 0.25)
        .expect("step");
    // q(2+h)=t0*h²/2+h³/6, v(2+h)=t0*h+h²/2.
    assert!((result.state[0] - (0.25_f64.powi(2) + 0.25_f64.powi(3) / 6.0)).abs() < 1e-13);
    assert!((result.state[1] - (2.0 * 0.25 + 0.25_f64.powi(2) / 2.0)).abs() < 1e-13);
}

#[test]
fn adaptive_integrates_final_remainder_below_minimum_and_rejects_excess_error_there() {
    let model = Reference::new(Equation::Exponential);
    let method = AdaptiveRk45::new(AdaptiveConfig {
        rtol: 1e-4,
        atol: 1e-6,
        min_step_s: 0.6,
        ..Default::default()
    })
    .expect("config");
    let result = method
        .advance_with_diagnostics(&model, 0.0, &[1.0], 1.0)
        .expect("final remainder may be below minimum");
    // At least two accepted intervals cover one second, so one is <0.6 s.
    assert!(result.diagnostics.accepted_substeps >= 2);
    assert!(result.diagnostics.rejected_substeps >= 1);
    assert!((result.step.state[0] - 1.0_f64.exp()).abs() < 1e-4);

    let rapid = Reference::new(Equation::RapidExponential);
    let original = [1.0];
    let error = AdaptiveRk45::default()
        .advance(&rapid, 0.0, &original, 1e-14)
        .expect_err("below-minimum output interval must still meet tolerance");
    assert!(error.to_string().contains("minimum step"), "{error}");
    assert_eq!(original, [1.0]);
}

#[test]
fn adaptive_component_tolerances_and_budgets_fail_explicitly() {
    let model = Reference::new(Equation::Exponential);
    assert!(
        AdaptiveRk45::new(AdaptiveConfig {
            rtol: 0.0,
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        AdaptiveRk45::new(AdaptiveConfig {
            component_atol: Some(vec![f64::NAN]),
            ..Default::default()
        })
        .is_err()
    );
    let mismatch = AdaptiveRk45::new(AdaptiveConfig {
        component_atol: Some(vec![1e-8, 1e-8]),
        ..Default::default()
    })
    .expect("config");
    assert!(mismatch.advance(&model, 0.0, &[1.0], 1.0).is_err());
    let budget = AdaptiveRk45::new(AdaptiveConfig {
        max_substeps: 1,
        max_rejections: 1,
        ..Default::default()
    })
    .expect("config");
    assert!(budget.advance(&model, 0.0, &[1.0], 10.0).is_err());
    let minimum = AdaptiveRk45::new(AdaptiveConfig {
        rtol: 1e-14,
        atol: 1e-15,
        min_step_s: 1.0,
        ..Default::default()
    })
    .expect("config");
    let original = vec![1.0];
    assert!(minimum.advance(&model, 0.0, &original, 1.0).is_err());
    assert_eq!(original, [1.0]);
    assert!(
        AdaptiveRk45::default()
            .advance(&model, 0.0, &original, 1e-14)
            .is_ok()
    );
}

#[test]
fn adaptive_and_rk4_agree_for_damped_reference_problem() {
    let model = Reference::new(Equation::Damped);
    let adaptive = integrate(&AdaptiveRk45::default(), &model, 0.1, 20);
    let reference = integrate(&Rk4, &model, 0.001, 2000);
    assert!((adaptive[0] - reference[0]).abs() < 1e-7);
    assert!((adaptive[1] - reference[1]).abs() < 1e-7);
}
