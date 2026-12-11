//! Bounded educational rigid-body rotation models; all outputs are simulated.
//!
//! Right-handed inertial world frame: +z up. Quaternion state is scalar-first
//! active body-to-world Hamilton rotation. Tops obey q'=q*(0,omega_body)/2 and
//! I*omega' = torque_body - omega cross (I*omega), with diagonal principal I.
//! Heavy-top pivot is fixed and CM is +length*body_e3; gravity is -m*g*world_ez.
//! Rolling uses distance s downhill on an xz incline and theta=s/r about +y;
//! torsion uses angle about +z, I*theta''=-kappa*theta (unwrapped radians).
//!
//! These smooth ODEs contain no impacts, frictional slip or rolling resistance.
//! Rolling accepts only sufficient static friction for ideal no-slip motion.
//! Top attitude is integrated without state projection; observations normalize
//! a copy for geometry and gravity torque when |norm(q)-1|<=1e-3 and reject
//! greater drift. The norm is explicitly
//! observed, so generic RK4/adaptive integration is not claimed norm-preserving.
//! Units, inertia realizability, validity limits, equations and references:
//! docs/experiments/rotation.md; Goldstein et al., Classical Mechanics, ch. 5;
//! OpenStax University Physics 1, chs. 10–11, 15.
use physica_core::{
    Dimension, MechanicalSystem, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet,
    PhysicsError, Result, StateVariable, validate_state, validate_time,
};

const INERTIA: Dimension = Dimension([2, 1, 0, 0, 0, 0, 0]);
const ANGULAR_MOMENTUM: Dimension = Dimension([2, 1, -1, 0, 0, 0, 0]);
const FORCE: Dimension = Dimension([1, 1, -2, 0, 0, 0, 0]);

/// Four mathematically distinct rotational experiments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RotationExperiment {
    RollingBody,
    TorsionPendulum,
    EulerTop,
    HeavyTop,
}
impl RotationExperiment {
    pub const ALL: [Self; 4] = [
        Self::RollingBody,
        Self::TorsionPendulum,
        Self::EulerTop,
        Self::HeavyTop,
    ];
    pub const fn id(self) -> &'static str {
        match self {
            Self::RollingBody => "classical.rolling-body",
            Self::TorsionPendulum => "classical.torsion-pendulum",
            Self::EulerTop => "classical.euler-top",
            Self::HeavyTop => "classical.heavy-top",
        }
    }
    pub const fn title(self) -> &'static str {
        match self {
            Self::RollingBody => "Rigid body rolling without slip",
            Self::TorsionPendulum => "Torsion pendulum",
            Self::EulerTop => "Torque-free asymmetric Euler top",
            Self::HeavyTop => "Heavy top about a fixed pivot",
        }
    }
    fn is_top(self) -> bool {
        matches!(self, Self::EulerTop | Self::HeavyTop)
    }
}

/// Immutable authored model. Evolved state belongs exclusively to runtime.
pub struct RotationModel {
    kind: RotationExperiment,
    metadata: ModelMetadata,
    parameters: ParameterSet,
}
impl RotationModel {
    pub fn new(kind: RotationExperiment) -> Result<Self> {
        let metadata = metadata(kind);
        let model = Self {
            kind,
            parameters: metadata.default_parameters(),
            metadata,
        };
        model.validate_parameters()?;
        Ok(model)
    }
    pub fn kind(&self) -> RotationExperiment {
        self.kind
    }
    fn p(&self, id: &str) -> Result<f64> {
        self.parameters
            .get(id)
            .ok_or_else(|| PhysicsError::UnknownParameter(id.into()))
    }
    fn validate_parameters(&self) -> Result<()> {
        self.metadata.validate_parameters(&self.parameters)?;
        if self.kind == RotationExperiment::RollingBody {
            let b = self.p("inertia_ratio")?;
            let required = b / (1.0 + b) * self.p("incline_angle")?.tan();
            if self.p("static_friction")? < required {
                return Err(invalid_parameter(
                    "static_friction",
                    "ideal no-slip motion requires mu_s >= beta*tan(alpha)/(1+beta)",
                ));
            }
        }
        if self.kind.is_top() {
            let mut inertia = self.inertias()?;
            if self.kind == RotationExperiment::HeavyTop {
                let parallel = self.p("mass")? * self.p("length")?.powi(2);
                inertia[0] -= parallel;
                inertia[1] -= parallel;
            }
            // The covariance of a nonnegative mass distribution implies the
            // three triangle inequalities. Heavy-top inputs are pivot inertias;
            // enforce realizability after undoing the parallel-axis shift.
            if inertia.iter().any(|i| *i < 0.0)
                || (0..3).any(|i| inertia[i] > inertia[(i + 1) % 3] + inertia[(i + 2) % 3])
            {
                return Err(invalid_parameter(
                    "inertia_1",
                    "principal inertias must describe a realizable mass distribution; heavy-top moments are about the pivot with CM on +body e3",
                ));
            }
        }
        Ok(())
    }
    fn inertias(&self) -> Result<[f64; 3]> {
        Ok([
            self.p("inertia_1")?,
            self.p("inertia_2")?,
            self.p("inertia_3")?,
        ])
    }
    fn scalar_acceleration(&self, angle: f64) -> Result<f64> {
        if self.kind == RotationExperiment::RollingBody {
            Ok(self.p("gravity")? * self.p("incline_angle")?.sin()
                / (1.0 + self.p("inertia_ratio")?))
        } else {
            Ok(-self.p("torsion_constant")? / self.p("inertia")? * angle)
        }
    }
    fn top_dynamics(&self, state: &[f64]) -> Result<TopState> {
        let q = unit_quaternion(&state[..4])?;
        let axes = quaternion_axes(q);
        let omega = [state[4], state[5], state[6]];
        let inertia = self.inertias()?;
        let lbody = std::array::from_fn(|i| inertia[i] * omega[i]);
        let torque = if self.kind == RotationExperiment::HeavyTop {
            // R^T F = dot(each body axis in world, gravity_world).
            let mg = self.p("mass")? * self.p("gravity")?;
            cross(
                [0.0, 0.0, self.p("length")?],
                std::array::from_fn(|i| -mg * axes[i][2]),
            )
        } else {
            [0.0; 3]
        };
        let gyroscopic = cross(omega, lbody);
        let alpha = std::array::from_fn(|i| (torque[i] - gyroscopic[i]) / inertia[i]);
        validate_state(3, &alpha)?;
        Ok(TopState {
            axes,
            omega,
            alpha,
            lbody,
            torque,
        })
    }
}
impl OdeModel for RotationModel {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }
    fn with_parameters(&self, parameters: ParameterSet) -> Result<Box<dyn OdeModel>> {
        let candidate = Self {
            kind: self.kind,
            metadata: self.metadata.clone(),
            parameters,
        };
        candidate.validate_parameters()?;
        Ok(Box::new(candidate))
    }
    fn mechanical_system(&self) -> Option<MechanicalSystem> {
        (!self.kind.is_top()).then_some(MechanicalSystem {
            degrees_of_freedom: 1,
            velocity_independent: true,
        })
    }
    fn initial_state(&self) -> Result<Vec<f64>> {
        let state = if self.kind.is_top() {
            let q = euler_quaternion(
                self.p("initial_roll")?,
                self.p("initial_pitch")?,
                self.p("initial_yaw")?,
            );
            vec![
                q[0],
                q[1],
                q[2],
                q[3],
                self.p("initial_omega_1")?,
                self.p("initial_omega_2")?,
                self.p("initial_omega_3")?,
            ]
        } else {
            vec![self.p("initial_coordinate")?, self.p("initial_velocity")?]
        };
        validate_state(self.metadata.state.len(), &state)?;
        Ok(state)
    }
    fn derivative(&self, time_s: f64, state: &[f64], output: &mut [f64]) -> Result<()> {
        validate_time(time_s)?;
        validate_state(self.metadata.state.len(), state)?;
        if output.len() != state.len() {
            return Err(PhysicsError::DerivativeDimension {
                expected: state.len(),
                actual: output.len(),
            });
        }
        if self.kind.is_top() {
            let top = self.top_dynamics(state)?;
            // Use the actual quaternion for the linear quaternion ODE; the
            // normalized observation copy never projects evolved state.
            let [w, x, y, z] = [state[0], state[1], state[2], state[3]];
            let [a, b, c] = top.omega;
            output[..4].copy_from_slice(&[
                -0.5 * (x * a + y * b + z * c),
                0.5 * (w * a + y * c - z * b),
                0.5 * (w * b + z * a - x * c),
                0.5 * (w * c + x * b - y * a),
            ]);
            output[4..].copy_from_slice(&top.alpha);
        } else {
            output[0] = state[1];
            output[1] = self.scalar_acceleration(state[0])?;
        }
        validate_state(state.len(), output)
    }
    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<Observable>> {
        validate_time(time_s)?;
        validate_state(self.metadata.state.len(), state)?;
        let mut out = Vec::new();
        let (
            position,
            velocity,
            acceleration,
            axes,
            inertia,
            kinetic,
            potential,
            angular_momentum,
            torque,
        ) = if self.kind.is_top() {
            let top = self.top_dynamics(state)?;
            let radius = if self.kind == RotationExperiment::HeavyTop {
                self.p("length")?
            } else {
                0.0
            };
            let r = [0.0, 0.0, radius];
            let position = rotate(top.axes, r);
            let velocity = rotate(top.axes, cross(top.omega, r));
            let acceleration = rotate(
                top.axes,
                add(cross(top.alpha, r), cross(top.omega, cross(top.omega, r))),
            );
            let kinetic = 0.5 * dot(top.omega, top.lbody);
            let potential = if self.kind == RotationExperiment::HeavyTop {
                self.p("mass")? * self.p("gravity")? * position[2]
            } else {
                0.0
            };
            out.push(observable(
                "quaternion_norm",
                "Quaternion norm (unprojected)",
                quaternion_norm(&state[..4]),
                Dimension::DIMENSIONLESS,
                "1",
            ));
            for i in 0..3 {
                out.push(observable(
                    &format!("angular_velocity_{}", i + 1),
                    &format!("Body angular velocity {}", i + 1),
                    top.omega[i],
                    Dimension::inverse_time(),
                    "rad/s",
                ));
                out.push(observable(
                    &format!("angular_acceleration_{}", i + 1),
                    &format!("Body angular acceleration {}", i + 1),
                    top.alpha[i],
                    Dimension([0, 0, -2, 0, 0, 0, 0]),
                    "rad/s^2",
                ));
            }
            (
                position,
                velocity,
                acceleration,
                top.axes,
                self.inertias()?,
                kinetic,
                potential,
                rotate(top.axes, top.lbody),
                rotate(top.axes, top.torque),
            )
        } else if self.kind == RotationExperiment::RollingBody {
            let (s, c) = self.p("incline_angle")?.sin_cos();
            let tangent = [c, 0.0, -s];
            let normal = [s, 0.0, c];
            let r = self.p("radius")?;
            let mass = self.p("mass")?;
            let beta = self.p("inertia_ratio")?;
            let a = self.scalar_acceleration(state[0])?;
            let theta = state[0] / r;
            let axes = quaternion_axes([(0.5 * theta).cos(), 0.0, (0.5 * theta).sin(), 0.0]);
            let i = beta * mass * r * r;
            let position = add(scale(tangent, state[0]), scale(normal, r));
            let velocity = scale(tangent, state[1]);
            let acceleration = scale(tangent, a);
            out.push(observable(
                "angle",
                "Rolling angle about +y",
                theta,
                Dimension::DIMENSIONLESS,
                "rad",
            ));
            out.push(observable(
                "angular_velocity",
                "Rolling angular velocity",
                state[1] / r,
                Dimension::inverse_time(),
                "rad/s",
            ));
            out.push(observable(
                "static_friction_force",
                "Required uphill static friction",
                mass * self.p("gravity")? * s * beta / (1.0 + beta),
                FORCE,
                "N",
            ));
            out.push(observable(
                "normal_force",
                "Normal contact force",
                mass * self.p("gravity")? * c,
                FORCE,
                "N",
            ));
            let qref = self.p("initial_coordinate")?
                + self.p("initial_velocity")? * time_s
                + 0.5 * a * time_s * time_s;
            let vref = self.p("initial_velocity")? + a * time_s;
            append_vector(
                &mut out,
                "reference_position",
                "Reference position",
                add(scale(tangent, qref), scale(normal, r)),
                Dimension::LENGTH,
                "m",
            );
            append_vector(
                &mut out,
                "reference_velocity",
                "Reference velocity",
                scale(tangent, vref),
                Dimension::velocity(),
                "m/s",
            );
            (
                position,
                velocity,
                acceleration,
                axes,
                [0.5 * i, i, 0.5 * i],
                0.5 * mass * (1.0 + beta) * state[1] * state[1],
                mass * self.p("gravity")? * position[2],
                [0.0, i * state[1] / r, 0.0],
                [0.0, i * a / r, 0.0],
            )
        } else {
            let theta = state[0];
            let omega = state[1];
            let alpha = self.scalar_acceleration(theta)?;
            let r = self.p("marker_radius")?;
            let i = self.p("inertia")?;
            let k = self.p("torsion_constant")?;
            let axes = quaternion_axes([(0.5 * theta).cos(), 0.0, 0.0, (0.5 * theta).sin()]);
            // Marker location on the rotor, not the fixed rotor CM.
            let position = [r * theta.cos(), r * theta.sin(), 0.0];
            let velocity = [-omega * position[1], omega * position[0], 0.0];
            let acceleration = [
                -alpha * position[1] - omega * omega * position[0],
                alpha * position[0] - omega * omega * position[1],
                0.0,
            ];
            out.push(observable(
                "angle",
                "Torsion angle",
                theta,
                Dimension::DIMENSIONLESS,
                "rad",
            ));
            out.push(observable(
                "angular_velocity",
                "Torsion angular velocity",
                omega,
                Dimension::inverse_time(),
                "rad/s",
            ));
            let f = (k / i).sqrt();
            let phase = f * time_s;
            let reference = self.p("initial_coordinate")? * phase.cos()
                + self.p("initial_velocity")? / f * phase.sin();
            out.push(observable(
                "reference_angle",
                "Analytical torsion angle",
                reference,
                Dimension::DIMENSIONLESS,
                "rad",
            ));
            (
                [position[0], position[1], 0.0],
                velocity,
                acceleration,
                axes,
                [i / 2.0, i / 2.0, i],
                0.5 * i * omega * omega,
                0.5 * k * theta * theta,
                [0.0, 0.0, i * omega],
                [0.0, 0.0, -k * theta],
            )
        };
        append_vector(
            &mut out,
            "position",
            "Position",
            position,
            Dimension::LENGTH,
            "m",
        );
        append_vector(
            &mut out,
            "velocity",
            "Velocity",
            velocity,
            Dimension::velocity(),
            "m/s",
        );
        append_vector(
            &mut out,
            "acceleration",
            "Acceleration",
            acceleration,
            Dimension::acceleration(),
            "m/s^2",
        );
        for (i, axis) in axes.iter().enumerate() {
            append_vector(
                &mut out,
                &format!("body_axis{}", i + 1),
                &format!("Body principal axis {}", i + 1),
                *axis,
                Dimension::DIMENSIONLESS,
                "1",
            );
            out.push(observable(
                &format!("inertia_{}", i + 1),
                &format!("Principal inertia {}", i + 1),
                inertia[i],
                INERTIA,
                "kg*m^2",
            ));
        }
        // R diag(I) R^T about the same reference point as the principal
        // moments: CM for rolling/free top/rotor, fixed pivot for heavy top.
        for (a, name_a) in ["x", "y", "z"].into_iter().enumerate() {
            for (b, name_b) in ["x", "y", "z"].into_iter().enumerate().skip(a) {
                let component = (0..3).map(|k| inertia[k] * axes[k][a] * axes[k][b]).sum();
                out.push(observable(
                    &format!("inertia_{name_a}{name_b}"),
                    &format!("World inertia {name_a}{name_b}"),
                    component,
                    INERTIA,
                    "kg*m^2",
                ));
            }
        }
        out.push(observable(
            "angular_momentum_norm",
            "Angular momentum magnitude",
            angular_momentum[0]
                .hypot(angular_momentum[1])
                .hypot(angular_momentum[2]),
            ANGULAR_MOMENTUM,
            "kg*m^2/s",
        ));
        append_vector(
            &mut out,
            "angular_momentum",
            "Angular momentum",
            angular_momentum,
            ANGULAR_MOMENTUM,
            "kg*m^2/s",
        );
        append_vector(
            &mut out,
            "torque",
            "Applied torque",
            torque,
            Dimension::energy(),
            "N*m",
        );
        out.push(observable(
            "kinetic_energy",
            "Kinetic energy",
            kinetic,
            Dimension::energy(),
            "J",
        ));
        out.push(observable(
            "potential_energy",
            "Potential energy",
            potential,
            Dimension::energy(),
            "J",
        ));
        out.push(observable(
            "total_energy",
            "Total mechanical energy",
            kinetic + potential,
            Dimension::energy(),
            "J",
        ));
        if let Some(index) = out.iter().position(|v| !v.value_si.is_finite()) {
            return Err(PhysicsError::NonFinite {
                context: "rotation observation",
                index,
            });
        }
        Ok(out)
    }
}
struct TopState {
    axes: [[f64; 3]; 3],
    omega: [f64; 3],
    alpha: [f64; 3],
    lbody: [f64; 3],
    torque: [f64; 3],
}
fn invalid_parameter(key: &str, reason: &str) -> PhysicsError {
    PhysicsError::InvalidParameter {
        key: key.into(),
        reason: reason.into(),
    }
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|x| x * s)
}
fn rotate(axes: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| axes[0][i] * v[0] + axes[1][i] * v[1] + axes[2][i] * v[2])
}
fn quaternion_norm(q: &[f64]) -> f64 {
    q[0].hypot(q[1]).hypot(q[2]).hypot(q[3])
}
fn unit_quaternion(q: &[f64]) -> Result<[f64; 4]> {
    let norm = quaternion_norm(q);
    if !norm.is_finite() || (norm - 1.0).abs() > 1e-3 {
        return Err(PhysicsError::InvalidState("top quaternion norm drift exceeds 1e-3; refine timestep/tolerances (state is not projected)".into()));
    }
    Ok(std::array::from_fn(|i| q[i] / norm))
}
// Columns of R(q): the body principal axes expressed in world components.
fn quaternion_axes(q: [f64; 4]) -> [[f64; 3]; 3] {
    let [w, x, y, z] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
        ],
        [
            2.0 * (x * y - w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + w * x),
        ],
        [
            2.0 * (x * z + w * y),
            2.0 * (y * z - w * x),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}
fn euler_quaternion(roll: f64, pitch: f64, yaw: f64) -> [f64; 4] {
    let (sr, cr) = (0.5 * roll).sin_cos();
    let (sp, cp) = (0.5 * pitch).sin_cos();
    let (sy, cy) = (0.5 * yaw).sin_cos();
    [
        cr * cp * cy + sr * sp * sy,
        sr * cp * cy - cr * sp * sy,
        cr * sp * cy + sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
    ]
}
fn observable(
    id: &str,
    label: &str,
    value_si: f64,
    dimension: Dimension,
    unit: &str,
) -> Observable {
    Observable {
        id: id.into(),
        label: label.into(),
        value_si,
        dimension,
        unit: unit.into(),
    }
}
fn append_vector(
    out: &mut Vec<Observable>,
    id: &str,
    label: &str,
    v: [f64; 3],
    dimension: Dimension,
    unit: &str,
) {
    for (axis, value) in ["x", "y", "z"].into_iter().zip(v) {
        out.push(observable(
            &format!("{id}_{axis}"),
            &format!("{label} {axis}"),
            value,
            dimension,
            unit,
        ));
    }
}
fn parameter(
    id: &str,
    label: &str,
    dimension: Dimension,
    unit: &str,
    default_si: f64,
    bounds: [f64; 2],
) -> ModelParameter {
    ModelParameter {
        id: id.into(),
        label: label.into(),
        description: format!("{label}; canonical SI {unit}"),
        dimension,
        unit: unit.into(),
        default_si,
        min_si: Some(bounds[0]),
        max_si: Some(bounds[1]),
    }
}
fn variable(id: &str, dimension: Dimension, unit: &str) -> StateVariable {
    StateVariable {
        id: id.into(),
        label: id.replace('_', " "),
        dimension,
        unit: unit.into(),
    }
}
fn metadata(kind: RotationExperiment) -> ModelMetadata {
    let mut parameters = Vec::new();
    let mut assumptions = vec![
        "All observations are simulated; +z up in a right-handed inertial frame.".into(),
        "Finite input bounds describe educational scale, not certified material limits.".into(),
    ];
    let state = if kind.is_top() {
        for (id, label, default) in [
            ("inertia_1", "Principal inertia I1", 0.3),
            (
                "inertia_2",
                "Principal inertia I2",
                if kind == RotationExperiment::EulerTop {
                    0.2
                } else {
                    0.3
                },
            ),
            ("inertia_3", "Principal inertia I3", 0.1),
        ] {
            parameters.push(parameter(
                id,
                label,
                INERTIA,
                "kg*m^2",
                default,
                [0.0001, 100.0],
            ));
        }
        for (id, label, default) in [
            ("initial_roll", "Initial roll about x", 0.0),
            ("initial_pitch", "Initial pitch about y", 0.4),
            ("initial_yaw", "Initial yaw about z", 0.0),
        ] {
            parameters.push(parameter(
                id,
                label,
                Dimension::DIMENSIONLESS,
                "rad",
                default,
                [-std::f64::consts::PI, std::f64::consts::PI],
            ));
        }
        for (id, label, default) in [
            ("initial_omega_1", "Initial body omega 1", 0.1),
            ("initial_omega_2", "Initial body omega 2", 0.2),
            (
                "initial_omega_3",
                "Initial body omega 3",
                if kind == RotationExperiment::EulerTop {
                    3.0
                } else {
                    20.0
                },
            ),
        ] {
            parameters.push(parameter(
                id,
                label,
                Dimension::inverse_time(),
                "rad/s",
                default,
                [-100.0, 100.0],
            ));
        }
        if kind == RotationExperiment::HeavyTop {
            parameters.push(parameter(
                "mass",
                "Mass",
                Dimension::MASS,
                "kg",
                1.0,
                [0.01, 100.0],
            ));
            parameters.push(parameter(
                "length",
                "Pivot to center of mass",
                Dimension::LENGTH,
                "m",
                0.4,
                [0.001, 10.0],
            ));
            parameters.push(parameter(
                "gravity",
                "Gravity magnitude",
                Dimension::acceleration(),
                "m/s^2",
                9.81,
                [0.0, 100.0],
            ));
            assumptions.push("Fixed frictionless pivot; CM=+length*body_e3; I1/I2/I3 are pivot inertias. Gravity torque r_body cross R^T(0,0,-mg). Inertias after subtracting parallel-axis shift must be realizable.".into());
        } else {
            assumptions.push("Torque-free rigid body with CM fixed in the displayed frame; principal inertias satisfy triangle inequalities.".into());
        }
        assumptions.push("State [qw,qx,qy,qz,omega1,omega2,omega3]; q body→world. Initial attitude Rz(yaw) Ry(pitch) Rx(roll). No evolved-state normalization; norm drift >1e-3 stops the run. Geometry and gravity torque use a normalized copy; evolved quaternion state is not projected.".into());
        vec![
            variable("quaternion_w", Dimension::DIMENSIONLESS, "1"),
            variable("quaternion_x", Dimension::DIMENSIONLESS, "1"),
            variable("quaternion_y", Dimension::DIMENSIONLESS, "1"),
            variable("quaternion_z", Dimension::DIMENSIONLESS, "1"),
            variable("omega_1", Dimension::inverse_time(), "rad/s"),
            variable("omega_2", Dimension::inverse_time(), "rad/s"),
            variable("omega_3", Dimension::inverse_time(), "rad/s"),
        ]
    } else if kind == RotationExperiment::RollingBody {
        parameters = vec![
            parameter("mass", "Mass", Dimension::MASS, "kg", 1.0, [0.01, 100.0]),
            parameter(
                "radius",
                "Rolling radius",
                Dimension::LENGTH,
                "m",
                0.2,
                [0.001, 10.0],
            ),
            parameter(
                "inertia_ratio",
                "I/(mass*radius^2)",
                Dimension::DIMENSIONLESS,
                "1",
                0.5,
                [0.01, 1.0],
            ),
            parameter(
                "incline_angle",
                "Downhill incline angle",
                Dimension::DIMENSIONLESS,
                "rad",
                0.3,
                [0.0, 1.4],
            ),
            parameter(
                "static_friction",
                "Static friction coefficient",
                Dimension::DIMENSIONLESS,
                "1",
                1.0,
                [0.0, 10.0],
            ),
            parameter(
                "gravity",
                "Gravity magnitude",
                Dimension::acceleration(),
                "m/s^2",
                9.81,
                [0.0, 100.0],
            ),
            parameter(
                "initial_coordinate",
                "Initial downhill distance",
                Dimension::LENGTH,
                "m",
                0.0,
                [-100.0, 100.0],
            ),
            parameter(
                "initial_velocity",
                "Initial downhill velocity",
                Dimension::velocity(),
                "m/s",
                0.0,
                [-100.0, 100.0],
            ),
        ];
        assumptions.push("Ideal thin axisymmetric lamina in body xz plane, symmetry axis body y; I_y=beta*m*r² and I_x=I_z=I_y/2. Plane tangent (cos(alpha),0,-sin(alpha)), normal (sin(alpha),0,cos(alpha)); center=s*tangent+r*normal. Angle=s/r about +y; a=g*sin(alpha)/(1+beta).".into());
        assumptions.push("No slip/rolling loss/finite plane edge; mu_s must be >= beta*tan(alpha)/(1+beta). Static friction points uphill even for initial uphill motion; no dissipation. Rotational momentum is about CM, not world origin.".into());
        vec![
            variable("downhill_distance", Dimension::LENGTH, "m"),
            variable("downhill_velocity", Dimension::velocity(), "m/s"),
        ]
    } else {
        parameters = vec![
            parameter(
                "inertia",
                "Rotor axial inertia",
                INERTIA,
                "kg*m^2",
                0.1,
                [0.0001, 100.0],
            ),
            parameter(
                "torsion_constant",
                "Torsional stiffness",
                Dimension::energy(),
                "N*m/rad",
                0.4,
                [0.0001, 100.0],
            ),
            parameter(
                "marker_radius",
                "Rotor marker radius",
                Dimension::LENGTH,
                "m",
                0.3,
                [0.001, 10.0],
            ),
            parameter(
                "initial_coordinate",
                "Initial torsion angle",
                Dimension::DIMENSIONLESS,
                "rad",
                0.5,
                [-10.0, 10.0],
            ),
            parameter(
                "initial_velocity",
                "Initial angular velocity",
                Dimension::inverse_time(),
                "rad/s",
                0.0,
                [-100.0, 100.0],
            ),
        ];
        assumptions.push("Linear ideal torsion fiber about fixed +z axis, theta''=-(kappa/I)*theta; angles unwrapped, no damping/plasticity/stops. The position/velocity/acceleration channels track a marker at authored radius, not the fixed CM. Principal inertias describe a thin axisymmetric rotor I_x=I_y=I_z/2.".into());
        vec![
            variable("angle", Dimension::DIMENSIONLESS, "rad"),
            variable("angular_velocity", Dimension::inverse_time(), "rad/s"),
        ]
    };
    ModelMetadata {id:kind.id().into(),version:1,title:kind.title().into(),description:"Headless rigid-body rotation with SI observations. Read docs/experiments/rotation.md for equations, sign conventions, references and limits.".into(),assumptions,references:vec!["https://openstax.org/books/university-physics-volume-1/pages/11-1-rolling-motion".into(),"https://phys.libretexts.org/Bookshelves/Classical_Mechanics/Variational_Principles_in_Classical_Mechanics_(Cline)/13%3A_Rigid-body_Rotation".into()],parameters,state}
}

#[cfg(test)]
mod tests;
