//! Numerical methods. Each method states its own capability and assumptions.
#![forbid(unsafe_code)]

mod adaptive;
mod mechanical;
mod scene;

pub use adaptive::{AdaptiveConfig, AdaptiveDiagnostics, AdaptiveRk45, AdaptiveStepResult};
pub use mechanical::{Leapfrog, SemiImplicitEuler, VelocityVerlet};
pub use scene::{SCENE_SOLVER_ID, SCENE_SOLVER_VERSION, step_scene};

use physica_core::{OdeModel, PhysicsError, Result, validate_state, validate_time};

#[derive(Clone, Debug, PartialEq)]
pub struct StepDiagnostics {
    pub derivative_evaluations: u32,
    pub estimated_local_error: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepResult {
    pub state: Vec<f64>,
    pub diagnostics: StepDiagnostics,
}

pub trait Stepper: Send + Sync {
    fn id(&self) -> &'static str;
    fn version(&self) -> &'static str;
    fn advance(
        &self,
        model: &dyn OdeModel,
        time_s: f64,
        state: &[f64],
        dt_s: f64,
    ) -> Result<StepResult>;
}

/// Classical explicit fourth-order Runge–Kutta with a fixed step.
/// This is not symplectic and is not intended for stiff systems or event
/// localization. Its local truncation error is O(dt^5) on sufficiently smooth
/// problems; observed global convergence must be verified per model.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rk4;

impl Stepper for Rk4 {
    fn id(&self) -> &'static str {
        "rk4-fixed"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn advance(
        &self,
        model: &dyn OdeModel,
        time_s: f64,
        state: &[f64],
        dt_s: f64,
    ) -> Result<StepResult> {
        validate_time(time_s)?;
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return Err(PhysicsError::InvalidTime(
                "RK4 requires a finite, positive fixed step in seconds".to_owned(),
            ));
        }
        let middle_time = time_s + 0.5 * dt_s;
        let end_time = time_s + dt_s;
        validate_time(middle_time)?;
        validate_time(end_time)?;
        if end_time <= time_s {
            return Err(PhysicsError::InvalidTime(
                "RK4 step does not advance representable time".into(),
            ));
        }
        let dimension = model.metadata().state.len();
        validate_state(dimension, state)?;

        let mut k1 = vec![0.0; dimension];
        let mut k2 = vec![0.0; dimension];
        let mut k3 = vec![0.0; dimension];
        let mut k4 = vec![0.0; dimension];
        let mut trial = vec![0.0; dimension];
        model.derivative(time_s, state, &mut k1)?;
        validate_derivative(dimension, &k1)?;

        for i in 0..dimension {
            trial[i] = state[i] + 0.5 * dt_s * k1[i];
        }
        validate_state(dimension, &trial)?;
        model.derivative(middle_time, &trial, &mut k2)?;
        validate_derivative(dimension, &k2)?;

        for i in 0..dimension {
            trial[i] = state[i] + 0.5 * dt_s * k2[i];
        }
        validate_state(dimension, &trial)?;
        model.derivative(middle_time, &trial, &mut k3)?;
        validate_derivative(dimension, &k3)?;

        for i in 0..dimension {
            trial[i] = state[i] + dt_s * k3[i];
        }
        validate_state(dimension, &trial)?;
        model.derivative(end_time, &trial, &mut k4)?;
        validate_derivative(dimension, &k4)?;

        let next: Vec<f64> = (0..dimension)
            .map(|i| state[i] + dt_s * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]) / 6.0)
            .collect();
        validate_state(dimension, &next)?;
        Ok(StepResult {
            state: next,
            diagnostics: StepDiagnostics {
                derivative_evaluations: 4,
                estimated_local_error: None,
            },
        })
    }
}

fn validate_derivative(expected: usize, derivative: &[f64]) -> Result<()> {
    if derivative.len() != expected {
        return Err(PhysicsError::DerivativeDimension {
            expected,
            actual: derivative.len(),
        });
    }
    if let Some(index) = derivative.iter().position(|value| !value.is_finite()) {
        return Err(PhysicsError::NonFinite {
            context: "derivative",
            index,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use physica_core::{
        Dimension, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet, StateVariable,
    };

    use super::{Rk4, Stepper};

    struct Exponential {
        metadata: ModelMetadata,
        parameters: ParameterSet,
    }

    impl Exponential {
        fn new(rate: f64) -> Self {
            let metadata = ModelMetadata {
                id: "test.exponential".into(),
                version: 1,
                title: "Exponential test equation".into(),
                description: "dy/dt = y".into(),
                assumptions: vec!["Smooth non-stiff ODE".into()],
                references: vec!["Analytic solution y(t)=exp(t)".into()],
                parameters: vec![ModelParameter {
                    id: "rate".into(),
                    label: "Rate".into(),
                    description: "Growth rate".into(),
                    dimension: Dimension::inverse_time(),
                    unit: "s^-1".into(),
                    default_si: rate,
                    min_si: None,
                    max_si: None,
                }],
                state: vec![StateVariable {
                    id: "y".into(),
                    label: "y".into(),
                    dimension: Dimension::DIMENSIONLESS,
                    unit: "1".into(),
                }],
            };
            let parameters = ParameterSet::from_metadata(&metadata, [("rate".into(), rate)])
                .expect("typed test parameter");
            Self {
                metadata,
                parameters,
            }
        }
    }

    impl OdeModel for Exponential {
        fn metadata(&self) -> &ModelMetadata {
            &self.metadata
        }
        fn parameters(&self) -> &ParameterSet {
            &self.parameters
        }
        fn with_parameters(
            &self,
            parameters: ParameterSet,
        ) -> physica_core::Result<Box<dyn OdeModel>> {
            self.metadata.validate_parameters(&parameters)?;
            let rate = parameters
                .get("rate")
                .ok_or_else(|| physica_core::PhysicsError::UnknownParameter("rate".into()))?;
            Ok(Box::new(Self::new(rate)))
        }
        fn initial_state(&self) -> physica_core::Result<Vec<f64>> {
            Ok(vec![1.0])
        }
        fn derivative(
            &self,
            _time_s: f64,
            state: &[f64],
            output: &mut [f64],
        ) -> physica_core::Result<()> {
            output[0] = state[0] * self.parameters.get("rate").unwrap_or_default();
            Ok(())
        }
        fn observe(&self, _time_s: f64, state: &[f64]) -> physica_core::Result<Vec<Observable>> {
            Ok(vec![Observable {
                id: "y".into(),
                label: "y".into(),
                value_si: state[0],
                dimension: Dimension::DIMENSIONLESS,
                unit: "1".into(),
            }])
        }
    }

    #[test]
    fn rk4_converges_on_analytic_exponential() {
        let model = Exponential::new(1.0);
        let exact = std::f64::consts::E;
        let coarse = run(&model, 0.2);
        let fine = run(&model, 0.1);
        let err_coarse = (coarse - exact).abs();
        let err_fine = (fine - exact).abs();
        assert!(
            err_fine < err_coarse / 10.0,
            "coarse={err_coarse}, fine={err_fine}"
        );
        assert!(err_fine < 1.0e-5);
    }

    #[test]
    fn rejects_overflowing_or_unrepresentable_stage_times() {
        let model = Exponential::new(0.0);
        assert!(Rk4.advance(&model, f64::MAX, &[1.0], f64::MAX).is_err());
        assert!(Rk4.advance(&model, 1.0e100, &[1.0], 0.01).is_err());
    }

    fn run(model: &dyn OdeModel, dt: f64) -> f64 {
        let mut state = vec![1.0];
        let n = (1.0 / dt).round() as usize;
        for index in 0..n {
            let t = index as f64 * dt;
            state = Rk4
                .advance(model, t, &state, dt)
                .expect("valid test step")
                .state;
        }
        state[0]
    }
}
