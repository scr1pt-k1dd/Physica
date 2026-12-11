//! Persistable solver choices. Implementations live in physica-integrators.
use serde::{Deserialize, Serialize};

use crate::{PhysicsError, Result};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolverMethod {
    #[default]
    Rk4,
    SemiImplicitEuler,
    VelocityVerlet,
    Leapfrog,
    AdaptiveRk45,
}

impl SolverMethod {
    pub const ALL: [Self; 5] = [
        Self::Rk4,
        Self::SemiImplicitEuler,
        Self::VelocityVerlet,
        Self::Leapfrog,
        Self::AdaptiveRk45,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rk4 => "Runge–Kutta 4",
            Self::SemiImplicitEuler => "Semi-implicit Euler",
            Self::VelocityVerlet => "Velocity Verlet",
            Self::Leapfrog => "Leapfrog",
            Self::AdaptiveRk45 => "Adaptive RK 5(4)",
        }
    }
}

/// Local error tolerances use each state component's canonical SI unit.
/// Macro output intervals remain uniformly spaced; adaptive substeps are internal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolverConfig {
    pub method: SolverMethod,
    pub relative_tolerance: f64,
    pub absolute_tolerance: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_tolerances: Option<Vec<f64>>,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            method: SolverMethod::Rk4,
            relative_tolerance: 1e-7,
            absolute_tolerance: 1e-9,
            component_tolerances: None,
        }
    }
}

impl SolverConfig {
    pub fn validate(&self, state_dimension: usize) -> Result<()> {
        if !self.relative_tolerance.is_finite()
            || self.relative_tolerance <= 0.0
            || self.relative_tolerance > 1.0
            || !self.absolute_tolerance.is_finite()
            || self.absolute_tolerance <= 0.0
            || self.component_tolerances.as_ref().is_some_and(|values| {
                values.len() != state_dimension
                    || values.iter().any(|x| !x.is_finite() || *x <= 0.0)
            })
        {
            return Err(PhysicsError::Model(
                "invalid solver tolerances or component count".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SolverDiagnostics {
    pub derivative_evaluations: u32,
    pub accepted_substeps: u32,
    pub rejected_substeps: u32,
    /// Dimensionless normalized local estimate; no global-error guarantee.
    pub scaled_local_error: Option<f64>,
}
