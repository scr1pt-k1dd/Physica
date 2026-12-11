//! Dormand–Prince embedded 5(4), using the published seven-stage tableau.
//! Reference: Dormand & Prince (1980), J. Comp. Appl. Math. 6, 19–26,
//! doi:10.1016/0771-050X(80)90013-3. No FSAL reuse or dense interpolation.
//!
//! A call covers exactly the requested output interval using accepted internal
//! substeps. Rejected trials never mutate caller state. Error control uses the
//! infinity norm of `error_i / (atol_i + rtol*max(|y_i|, |ynew_i|))`.
//! This is a local estimator, not a bound on accumulated global error. Scalars
//! use the respective component's canonical SI units; mixed-scale problems
//! should supply component_atol. This is an explicit non-stiff solver.

use physica_core::{OdeModel, PhysicsError, Result, validate_state, validate_time};

use crate::{StepDiagnostics, StepResult, Stepper, validate_derivative};

/// Bounds and component-aware local-error controls for one output interval.
#[derive(Clone, Debug, PartialEq)]
pub struct AdaptiveConfig {
    /// Relative error tolerance (dimensionless), in (0, 1].
    pub rtol: f64,
    /// Fallback absolute tolerance in each component's canonical SI units.
    pub atol: f64,
    /// Per-state absolute tolerances, in metadata state order and SI units.
    pub component_atol: Option<Vec<f64>>,
    /// Smallest requested adaptive substep; final remainder may be smaller.
    pub min_step_s: f64,
    /// Maximum trial steps, accepted plus rejected, per output interval.
    pub max_substeps: u32,
    /// Maximum rejected trials per output interval.
    pub max_rejections: u32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            rtol: 1e-7,
            atol: 1e-9,
            component_atol: None,
            min_step_s: 1e-12,
            max_substeps: 10_000,
            max_rejections: 100,
        }
    }
}

/// Accepted/rejected internal trials; no interpolation or global-error claim.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdaptiveDiagnostics {
    /// Internal substeps whose scaled local estimate met the configured tolerance.
    pub accepted_substeps: u32,
    /// Finite trial endpoints discarded for exceeding local error tolerance.
    pub rejected_substeps: u32,
    /// Largest normalized estimate among accepted steps (<=1).
    pub max_scaled_error: f64,
}

/// Integrated endpoint and diagnostics for the requested output interval.
#[derive(Clone, Debug, PartialEq)]
pub struct AdaptiveStepResult {
    pub step: StepResult,
    pub diagnostics: AdaptiveDiagnostics,
}

/// Explicit Dormand–Prince 5(4), restarting its controller for each output interval.
#[derive(Clone, Debug, Default)]
pub struct AdaptiveRk45 {
    config: AdaptiveConfig,
}

impl AdaptiveRk45 {
    /// Validate tolerance values and finite trial/rejection budgets.
    pub fn new(config: AdaptiveConfig) -> Result<Self> {
        if !config.rtol.is_finite()
            || config.rtol <= 0.0
            || config.rtol > 1.0
            || !positive(config.atol)
            || !positive(config.min_step_s)
            || config.max_substeps == 0
            || config.max_substeps > 1_000_000
            || config.max_rejections == 0
            || config.max_rejections > config.max_substeps
            || config.component_atol.as_ref().is_some_and(|values| {
                values.is_empty() || values.iter().any(|&value| !positive(value))
            })
        {
            return Err(PhysicsError::Model(
                "invalid adaptive RK45 configuration".into(),
            ));
        }
        Ok(Self { config })
    }

    /// Return the immutable configuration used by this solver.
    pub fn config(&self) -> &AdaptiveConfig {
        &self.config
    }

    /// Integrate from `time_s` to the represented `time_s + dt_s` endpoint.
    ///
    /// Internal steps may be shorter than `min_step_s` only to reach the output
    /// endpoint. Such a step must still satisfy the same local error test.
    /// On error no partially integrated state is exposed to the caller.
    pub fn advance_with_diagnostics(
        &self,
        model: &dyn OdeModel,
        time_s: f64,
        state: &[f64],
        dt_s: f64,
    ) -> Result<AdaptiveStepResult> {
        validate_time(time_s)?;
        let dimension = model.metadata().state.len();
        validate_state(dimension, state)?;
        if dimension == 0 || !positive(dt_s) {
            return Err(PhysicsError::InvalidTime(
                "RK45 needs nonempty state and a finite positive interval".into(),
            ));
        }
        let end = time_s + dt_s;
        validate_time(end)?;
        if end <= time_s {
            return Err(PhysicsError::InvalidTime(
                "RK45 interval does not advance representable time".into(),
            ));
        }
        if self
            .config
            .component_atol
            .as_ref()
            .is_some_and(|values| values.len() != dimension)
        {
            return Err(PhysicsError::Model(
                "RK45 component tolerances must match state dimension".into(),
            ));
        }
        let mut diagnostics = AdaptiveDiagnostics::default();
        let mut current = state.to_vec();
        let mut time = time_s;
        let mut h = end - time_s;
        let mut evaluations = 0;
        while time < end {
            if diagnostics.accepted_substeps + diagnostics.rejected_substeps
                >= self.config.max_substeps
            {
                return Err(PhysicsError::Model(
                    "RK45 trial-step budget exhausted".into(),
                ));
            }
            let remaining = end - time;
            h = h.min(remaining);
            let next_time = if h == remaining { end } else { time + h };
            if next_time <= time || !next_time.is_finite() {
                return Err(PhysicsError::InvalidTime(
                    "RK45 substep does not advance time".into(),
                ));
            }
            // Use the represented interval rather than a different h after rounding.
            h = next_time - time;
            let (candidate, error) = trial(model, time, &current, h)?;
            evaluations += 7;
            let mut scaled_error: f64 = 0.0;
            for (i, (&old, &new)) in current.iter().zip(&candidate).enumerate() {
                let atol = self
                    .config
                    .component_atol
                    .as_ref()
                    .map_or(self.config.atol, |values| values[i]);
                let relative = self.config.rtol * old.abs().max(new.abs());
                // Algebraically equal to error/(atol+relative), without overflow
                // when two finite tolerance terms have an overflowing sum.
                let scale = atol.max(relative);
                let normalized = (error[i].abs() / scale) / (atol / scale + relative / scale);
                if normalized.is_nan() {
                    return Err(PhysicsError::Model("RK45 scaled error is nonfinite".into()));
                }
                scaled_error = scaled_error.max(normalized);
            }
            if scaled_error <= 1.0 {
                current = candidate;
                time = next_time;
                diagnostics.accepted_substeps += 1;
                diagnostics.max_scaled_error = diagnostics.max_scaled_error.max(scaled_error);
            } else {
                diagnostics.rejected_substeps += 1;
                if diagnostics.rejected_substeps > self.config.max_rejections {
                    return Err(PhysicsError::Model(
                        "RK45 rejected-step budget exhausted".into(),
                    ));
                }
                if h <= self.config.min_step_s {
                    return Err(PhysicsError::Model(
                        "RK45 tolerance cannot be met at minimum step".into(),
                    ));
                }
            }
            let factor = if scaled_error == 0.0 {
                5.0
            } else {
                (0.9 * scaled_error.powf(-0.2)).clamp(0.1, 5.0)
            };
            h = (h * factor).max(self.config.min_step_s).min(end - time);
        }
        Ok(AdaptiveStepResult {
            step: StepResult {
                state: current,
                diagnostics: StepDiagnostics {
                    derivative_evaluations: evaluations,
                    // Dimensionless max normalized local estimate over accepted
                    // substeps, not an absolute error in mixed physical units.
                    estimated_local_error: Some(diagnostics.max_scaled_error),
                },
            },
            diagnostics,
        })
    }
}

impl Stepper for AdaptiveRk45 {
    fn id(&self) -> &'static str {
        "dormand-prince-54"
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
        self.advance_with_diagnostics(model, time_s, state, dt_s)
            .map(|result| result.step)
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
const A: [[f64; 7]; 7] = [
    [0.0; 7],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0, 0.0],
    [
        19372.0 / 6561.0,
        -25360.0 / 2187.0,
        64448.0 / 6561.0,
        -212.0 / 729.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        9017.0 / 3168.0,
        -355.0 / 33.0,
        46732.0 / 5247.0,
        49.0 / 176.0,
        -5103.0 / 18656.0,
        0.0,
        0.0,
    ],
    [
        35.0 / 384.0,
        0.0,
        500.0 / 1113.0,
        125.0 / 192.0,
        -2187.0 / 6784.0,
        11.0 / 84.0,
        0.0,
    ],
];
const B5: [f64; 7] = [
    35.0 / 384.0,
    0.0,
    500.0 / 1113.0,
    125.0 / 192.0,
    -2187.0 / 6784.0,
    11.0 / 84.0,
    0.0,
];
const B4: [f64; 7] = [
    5179.0 / 57600.0,
    0.0,
    7571.0 / 16695.0,
    393.0 / 640.0,
    -92097.0 / 339200.0,
    187.0 / 2100.0,
    1.0 / 40.0,
];

fn trial(model: &dyn OdeModel, time: f64, state: &[f64], h: f64) -> Result<(Vec<f64>, Vec<f64>)> {
    let n = state.len();
    let mut k = vec![vec![0.0; n]; 7];
    for stage in 0..7 {
        let mut y = state.to_vec();
        for (i, value) in y.iter_mut().enumerate() {
            let sum: f64 = (0..stage).map(|j| A[stage][j] * k[j][i]).sum();
            *value += h * sum;
        }
        validate_state(n, &y)?;
        let stage_time = time + C[stage] * h;
        validate_time(stage_time)?;
        model.derivative(stage_time, &y, &mut k[stage])?;
        validate_derivative(n, &k[stage])?;
    }
    let mut candidate = state.to_vec();
    let mut error = vec![0.0; n];
    for i in 0..n {
        candidate[i] += h * (0..7).map(|j| B5[j] * k[j][i]).sum::<f64>();
        error[i] = h * (0..7).map(|j| (B5[j] - B4[j]) * k[j][i]).sum::<f64>();
    }
    validate_state(n, &candidate)?;
    validate_state(n, &error)?;
    Ok((candidate, error))
}
