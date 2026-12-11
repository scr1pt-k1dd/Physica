//! Dedicated bounded planar stepping data. Contacts are not smooth ODEs.
//!
//! Body order is ascending stable ID. Unilateral gaps use C >= 0, J*u=Cdot,
//! and nonnegative impulses update u += M^-1 J^T lambda. Physical evaluations
//! belong to classical; numerical updates belong to integrators.
use crate::{EntityId, PhysicsError, Result};

#[derive(Clone, Debug, PartialEq)]
pub struct SceneBodyState2d {
    pub id: EntityId,
    pub position_m: [f64; 2],
    pub angle_rad: f64,
    pub velocity_m_s: [f64; 2],
    pub angular_velocity_rad_s: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SceneState2d {
    pub bodies: Vec<SceneBodyState2d>,
}
impl SceneState2d {
    /// Validate finite bounded records and strict stable-ID order, not physics.
    pub fn validate(&self) -> Result<()> {
        if self.bodies.is_empty() || self.bodies.len() > 16 {
            return Err(PhysicsError::InvalidState(
                "scene state needs 1..=16 bodies".into(),
            ));
        }
        let mut previous = 0;
        for body in &self.bodies {
            if body.id.0 <= previous {
                return Err(PhysicsError::InvalidState(
                    "scene state IDs must be nonzero and ascending".into(),
                ));
            }
            previous = body.id.0;
            if body
                .position_m
                .into_iter()
                .chain(body.velocity_m_s)
                .chain([body.angle_rad, body.angular_velocity_rad_s])
                .any(|v| !v.is_finite())
            {
                return Err(PhysicsError::InvalidState(format!(
                    "scene body {} has nonfinite state",
                    body.id.0
                )));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneMass2d {
    /// kg^-1, zero for fixed bodies.
    pub inverse_mass_kg: f64,
    /// (kg m²)^-1, zero for points/fixed bodies.
    pub inverse_inertia_kg_m2: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneWrench2d {
    pub force_n: [f64; 2],
    pub torque_n_m: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneJacobianBody2d {
    pub body_index: usize,
    /// Dimensionless coefficients multiplying m/s linear velocity.
    pub linear: [f64; 2],
    /// Metres, multiplying angular velocity in rad/s.
    pub angular_m: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneJacobian2d {
    pub a: SceneJacobianBody2d,
    pub b: Option<SceneJacobianBody2d>,
}
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SceneRowId2d {
    /// Link ID, or lower body ID for contact.
    pub first: EntityId,
    /// Higher body ID for contact; None for links.
    pub second: Option<EntityId>,
    /// Hinge component 0/1; zero for distance rows/contact.
    pub axis: u8,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneConstraintKind2d {
    Bilateral,
    Thread,
    DiskContact {
        tangent: SceneJacobian2d,
        restitution: f64,
        friction: f64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneConstraintRow2d {
    pub id: SceneRowId2d,
    pub gap_m: f64,
    pub jacobian: SceneJacobian2d,
    pub kind: SceneConstraintKind2d,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SceneSolverSettings2d {
    pub substeps: u32,
    pub velocity_iterations: u32,
    pub position_iterations: u32,
    pub position_tolerance_m: f64,
    pub velocity_tolerance_m_s: f64,
    pub restitution_cutoff_m_s: f64,
}
impl Default for SceneSolverSettings2d {
    fn default() -> Self {
        Self {
            substeps: 4,
            velocity_iterations: 32,
            position_iterations: 16,
            position_tolerance_m: 1e-6,
            velocity_tolerance_m_s: 1e-6,
            restitution_cutoff_m_s: 0.0,
        }
    }
}
impl SceneSolverSettings2d {
    pub fn validate(&self) -> Result<()> {
        if !(1..=1024).contains(&self.substeps)
            || !(1..=256).contains(&self.velocity_iterations)
            || !(1..=256).contains(&self.position_iterations)
            || !self.position_tolerance_m.is_finite()
            || self.position_tolerance_m <= 0.0
            || !self.velocity_tolerance_m_s.is_finite()
            || self.velocity_tolerance_m_s <= 0.0
            || !self.restitution_cutoff_m_s.is_finite()
            || self.restitution_cutoff_m_s < 0.0
        {
            return Err(PhysicsError::Model(
                "invalid bounded scene solver settings".into(),
            ));
        }
        Ok(())
    }
}
/// Immutable physical evaluations. Implementations must preserve body/row order,
/// finite values and fixed/point restrictions, rejecting unsupported geometry.
/// `rows` returns every link and collidable pair, including positive gaps, at
/// most 152 rows. A tangent is attached to its contact, never a separate row.
pub trait SceneDynamics2d: Send + Sync {
    fn masses(&self) -> &[SceneMass2d];
    fn initial_state(&self) -> Result<SceneState2d>;
    fn validate_activation(
        &self,
        state: &SceneState2d,
        settings: &SceneSolverSettings2d,
    ) -> Result<()>;
    fn forces(&self, time_s: f64, state: &SceneState2d) -> Result<Vec<SceneWrench2d>>;
    fn rows(&self, state: &SceneState2d) -> Result<Vec<SceneConstraintRow2d>>;
    fn validate_motion(
        &self,
        from: &SceneState2d,
        trial: &SceneState2d,
        projected: &SceneState2d,
        position_tolerance_m: f64,
    ) -> Result<()>;
}
/// Accumulated macro-step impulses at each stable row, in N s.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneRowImpulse2d {
    pub id: SceneRowId2d,
    pub normal_n_s: f64,
    pub tangent_n_s: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneStepDiagnostics2d {
    pub substeps: u32,
    pub position_sweeps: u32,
    pub velocity_sweeps: u32,
    pub maximum_rows: usize,
    pub contacts: usize,
    pub maximum_position_residual_m: f64,
    pub maximum_velocity_residual_m_s: f64,
    pub maximum_friction_residual_m_s: f64,
    pub maximum_position_correction_m: f64,
    pub cumulative_position_correction_m: f64,
    pub maximum_angular_correction_rad: f64,
    pub impulses: Vec<SceneRowImpulse2d>,
    /// Total constraint/contact linear impulse per ID-ordered body, N s.
    pub body_impulses_n_s: Vec<[f64; 2]>,
    /// Total angular impulse per ID-ordered body, N m s.
    pub body_angular_impulses_n_m_s: Vec<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SceneStepResult2d {
    pub state: SceneState2d,
    pub diagnostics: SceneStepDiagnostics2d,
}
