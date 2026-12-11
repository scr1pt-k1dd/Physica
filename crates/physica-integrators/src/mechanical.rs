//! Explicit second-order methods; no inference from state-vector length.
//!
//! Euler updates `v += h*a(t,q,v)`, then `q += h*v_new` (first order).
//! Velocity Verlet uses kick-drift-kick; synchronized leapfrog uses
//! drift-kick-drift. The latter methods are second order for sufficiently smooth
//! velocity-independent acceleration. For conservative separable Hamiltonians
//! they are symplectic; the capability alone does not establish those assumptions.
//! No method localizes discontinuities or solves stiff equations.
//! Reference: Hairer, Lubich & Wanner, Geometric Numerical Integration,
//! 2nd ed. (2006), chapters I–II: symplectic Euler and Störmer–Verlet splitting.

use physica_core::{OdeModel, PhysicsError, Result, validate_state, validate_time};

use crate::{StepDiagnostics, StepResult, Stepper, validate_derivative};

/// Kick the velocities, then drift positions with their updated velocities.
#[derive(Clone, Copy, Debug, Default)]
pub struct SemiImplicitEuler;

/// Synchronized kick-drift-kick Verlet for velocity-independent acceleration.
#[derive(Clone, Copy, Debug, Default)]
pub struct VelocityVerlet;

/// Synchronized drift-kick-drift leapfrog. Both q and v are returned at t+h;
/// no hidden half-step velocity or startup/checkpoint state is retained.
#[derive(Clone, Copy, Debug, Default)]
pub struct Leapfrog;

fn validate_mechanical(
    model: &dyn OdeModel,
    time_s: f64,
    state: &[f64],
    dt_s: f64,
    require_velocity_independence: bool,
) -> Result<usize> {
    validate_time(time_s)?;
    if !dt_s.is_finite() || dt_s <= 0.0 {
        return Err(PhysicsError::InvalidTime(
            "mechanical step must be finite and positive".into(),
        ));
    }
    let end = time_s + dt_s;
    validate_time(end)?;
    if end <= time_s {
        return Err(PhysicsError::InvalidTime(
            "mechanical step does not advance representable time".into(),
        ));
    }
    let capability = model.mechanical_system().ok_or_else(|| {
        PhysicsError::Model("method requires an explicitly declared second-order system".into())
    })?;
    let n = capability.degrees_of_freedom;
    let expected = n
        .checked_mul(2)
        .filter(|_| n > 0)
        .ok_or_else(|| PhysicsError::Model("mechanical degrees of freedom are invalid".into()))?;
    if expected != model.metadata().state.len() {
        return Err(PhysicsError::Model(
            "mechanical capability and state metadata disagree".into(),
        ));
    }
    for i in 0..n {
        let position_dimension = model.metadata().state[i].dimension;
        let velocity_dimension = model.metadata().state[n + i].dimension;
        let mut expected_velocity = position_dimension.0;
        expected_velocity[2] = expected_velocity[2].checked_sub(1).ok_or_else(|| {
            PhysicsError::Model(
                "mechanical position time exponent cannot represent a velocity".into(),
            )
        })?;
        if velocity_dimension.0 != expected_velocity {
            return Err(PhysicsError::Model(
                "mechanical coordinate and velocity dimensions disagree".into(),
            ));
        }
    }
    validate_state(expected, state)?;
    if require_velocity_independence && !capability.velocity_independent {
        return Err(PhysicsError::Model(
            "Verlet/leapfrog requires acceleration independent of velocity".into(),
        ));
    }
    Ok(n)
}

fn derivative(model: &dyn OdeModel, time_s: f64, state: &[f64]) -> Result<Vec<f64>> {
    validate_state(model.metadata().state.len(), state)?;
    let mut result = vec![0.0; state.len()];
    model.derivative(time_s, state, &mut result)?;
    validate_derivative(state.len(), &result)?;
    Ok(result)
}

fn result(state: Vec<f64>, evaluations: u32) -> Result<StepResult> {
    validate_state(state.len(), &state)?;
    Ok(StepResult {
        state,
        diagnostics: StepDiagnostics {
            derivative_evaluations: evaluations,
            estimated_local_error: None,
        },
    })
}

impl Stepper for SemiImplicitEuler {
    fn id(&self) -> &'static str {
        "semi-implicit-euler"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn advance(&self, model: &dyn OdeModel, t: f64, state: &[f64], h: f64) -> Result<StepResult> {
        let n = validate_mechanical(model, t, state, h, false)?;
        let d = derivative(model, t, state)?;
        let mut next = state.to_vec();
        for i in 0..n {
            next[n + i] = state[n + i] + h * d[n + i];
            next[i] = state[i] + h * next[n + i];
        }
        result(next, 1)
    }
}

impl Stepper for VelocityVerlet {
    fn id(&self) -> &'static str {
        "velocity-verlet"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn advance(&self, model: &dyn OdeModel, t: f64, state: &[f64], h: f64) -> Result<StepResult> {
        let n = validate_mechanical(model, t, state, h, true)?;
        let first = derivative(model, t, state)?;
        let mut next = state.to_vec();
        for i in 0..n {
            next[n + i] = state[n + i] + (0.5 * h) * first[n + i];
            next[i] = state[i] + h * next[n + i];
        }
        let last = derivative(model, t + h, &next)?;
        for i in 0..n {
            next[n + i] += (0.5 * h) * last[n + i];
        }
        result(next, 2)
    }
}

impl Stepper for Leapfrog {
    fn id(&self) -> &'static str {
        "leapfrog-dkd"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn advance(&self, model: &dyn OdeModel, t: f64, state: &[f64], h: f64) -> Result<StepResult> {
        let n = validate_mechanical(model, t, state, h, true)?;
        let middle_time = t + 0.5 * h;
        validate_time(middle_time)?;
        let mut next = state.to_vec();
        for i in 0..n {
            next[i] = state[i] + (0.5 * h) * state[n + i];
        }
        let middle = derivative(model, middle_time, &next)?;
        for i in 0..n {
            next[n + i] = state[n + i] + h * middle[n + i];
            next[i] += (0.5 * h) * next[n + i];
        }
        result(next, 1)
    }
}
