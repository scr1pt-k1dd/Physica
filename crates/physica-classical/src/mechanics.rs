//! Distinct classical-mechanics experiments with explicit SI state and outputs.
//!
//! Each experiment supplies its own equations and parameter dimensions, not a
//! renamed oscillator preset. Cartesian frames have +x right and +y up. Angular
//! coordinates are radians counterclockwise from the downward vertical. State
//! is `[q..., v...]`; equations are evaluated in simulation seconds. Full
//! assumptions, references and validation cases are in
//! `docs/experiments/mechanics.md`. All observations are simulated.

use physica_core::{
    Dimension, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet, PhysicsError,
    Result, StateVariable, validate_state, validate_time,
};

const FORCE: Dimension = Dimension([1, 1, -2, 0, 0, 0, 0]);
const STIFFNESS: Dimension = Dimension([0, 1, -2, 0, 0, 0, 0]);
const MOMENTUM: Dimension = Dimension([1, 1, -1, 0, 0, 0, 0]);

/// Built-in mechanics models. Harmonic/damped/driven presets remain one separate
/// spring model and are not counted again in this set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MechanicsExperiment {
    Projectile,
    LinearDrag,
    QuadraticDrag,
    InclinedPlane,
    Atwood,
    DoublePendulum,
    CoupledOscillators,
    ElasticCollision,
}

impl MechanicsExperiment {
    pub const ALL: [Self; 8] = [
        Self::Projectile,
        Self::LinearDrag,
        Self::QuadraticDrag,
        Self::InclinedPlane,
        Self::Atwood,
        Self::DoublePendulum,
        Self::CoupledOscillators,
        Self::ElasticCollision,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Projectile => "classical.projectile",
            Self::LinearDrag => "classical.projectile-linear-drag",
            Self::QuadraticDrag => "classical.projectile-quadratic-drag",
            Self::InclinedPlane => "classical.inclined-plane",
            Self::Atwood => "classical.atwood-machine",
            Self::DoublePendulum => "classical.double-pendulum",
            Self::CoupledOscillators => "classical.coupled-oscillators",
            Self::ElasticCollision => "classical.elastic-contact",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Projectile => "Projectile in uniform gravity",
            Self::LinearDrag => "Projectile with linear air resistance",
            Self::QuadraticDrag => "Projectile with quadratic air resistance",
            Self::InclinedPlane => "Inclined plane with dry friction",
            Self::Atwood => "Atwood machine",
            Self::DoublePendulum => "Double pendulum",
            Self::CoupledOscillators => "Coupled spring oscillators",
            Self::ElasticCollision => "Elastic contact of two particles",
        }
    }

    /// Velocity-independent acceleration permits standard Verlet and
    /// leapfrog. Damping, Coulomb friction and double-pendulum velocity terms do
    /// not. The integration owner connects this fact to the core capability.
    pub const fn velocity_independent(self) -> bool {
        matches!(
            self,
            Self::Projectile | Self::Atwood | Self::CoupledOscillators | Self::ElasticCollision
        )
    }
}

/// An immutable metadata-validated model; no runtime state or numerical method.
pub struct MechanicsModel {
    kind: MechanicsExperiment,
    metadata: ModelMetadata,
    parameters: ParameterSet,
}

impl MechanicsModel {
    pub fn new(kind: MechanicsExperiment) -> Result<Self> {
        let metadata = metadata(kind);
        let parameters = metadata.default_parameters();
        let model = Self {
            kind,
            metadata,
            parameters,
        };
        model.validate_domain()?;
        Ok(model)
    }

    pub fn kind(&self) -> MechanicsExperiment {
        self.kind
    }

    fn p(&self, key: &str) -> Result<f64> {
        self.parameters
            .get(key)
            .ok_or_else(|| PhysicsError::UnknownParameter(key.into()))
    }

    fn validate_domain(&self) -> Result<()> {
        self.metadata.validate_parameters(&self.parameters)?;
        if self.kind == MechanicsExperiment::InclinedPlane {
            let angle = self.p("incline_angle")?;
            let friction = self.p("friction_coefficient")?;
            // This slip-only model deliberately excludes a stopping event.
            if angle.sin() < friction * angle.cos() {
                return Err(PhysicsError::InvalidParameter {
                    key: "friction_coefficient".into(),
                    reason: "downhill sliding requires tan(incline_angle) >= friction_coefficient; stopping or stiction needs an event solver".into(),
                });
            }
        }
        if self.kind == MechanicsExperiment::ElasticCollision
            && self.p("initial_position_1")? >= self.p("initial_position_2")?
        {
            return Err(PhysicsError::InvalidParameter {
                key: "initial_position_2".into(),
                reason: "particle centers must be ordered x1 < x2".into(),
            });
        }
        Ok(())
    }

    fn acceleration(&self, q: &[f64], v: &[f64]) -> Result<Vec<f64>> {
        use MechanicsExperiment as M;
        let result = match self.kind {
            M::Projectile | M::LinearDrag | M::QuadraticDrag => {
                let g = self.p("gravity")?;
                let drag = match self.kind {
                    M::LinearDrag => self.p("drag_coefficient")? / self.p("mass")?,
                    M::QuadraticDrag => {
                        self.p("drag_coefficient")? * v[0].hypot(v[1]) / self.p("mass")?
                    }
                    _ => 0.0,
                };
                vec![-drag * v[0], -g - drag * v[1]]
            }
            M::InclinedPlane => {
                let g = self.p("gravity")?;
                let angle = self.p("incline_angle")?;
                let friction = self.p("friction_coefficient")?;
                if v[0] < 0.0 {
                    return Err(PhysicsError::InvalidState(
                        "inclined-plane sliding branch requires downhill velocity".into(),
                    ));
                }
                // Use the same subtraction as parameter validation, before
                // multiplying by g; otherwise rounding at the limiting slope
                // can introduce an unsupported negative acceleration.
                vec![g * (angle.sin() - friction * angle.cos())]
            }
            M::Atwood => {
                let m1 = self.p("mass_1")?;
                let m2 = self.p("mass_2")?;
                vec![(m1 - m2) * self.p("gravity")? / (m1 + m2)]
            }
            M::DoublePendulum => {
                let (m1, m2, l1, l2, g) = (
                    self.p("mass_1")?,
                    self.p("mass_2")?,
                    self.p("length_1")?,
                    self.p("length_2")?,
                    self.p("gravity")?,
                );
                let delta = q[0] - q[1];
                let (s, c) = delta.sin_cos();
                let b1 = -(m1 + m2) * g * q[0].sin() - m2 * l2 * v[1].powi(2) * s;
                let b2 = -g * q[1].sin() + l1 * v[0].powi(2) * s;
                let denominator = m1 + m2 * s * s;
                vec![
                    (b1 - m2 * c * b2) / (l1 * denominator),
                    ((m1 + m2) * b2 - c * b1) / (l2 * denominator),
                ]
            }
            M::CoupledOscillators => {
                let (m1, m2, kl, kc, kr) = (
                    self.p("mass_1")?,
                    self.p("mass_2")?,
                    self.p("stiffness_left")?,
                    self.p("stiffness_coupling")?,
                    self.p("stiffness_right")?,
                );
                vec![
                    (-(kl + kc) * q[0] + kc * q[1]) / m1,
                    (kc * q[0] - (kr + kc) * q[1]) / m2,
                ]
            }
            M::ElasticCollision => {
                if q[1] <= q[0] {
                    return Err(PhysicsError::InvalidState(
                        "elastic-contact centers crossed; decrease timestep or impact energy relative to stiffness".into(),
                    ));
                }
                let overlap = (self.p("radius_1")? + self.p("radius_2")? - (q[1] - q[0])).max(0.0);
                let force = self.p("contact_stiffness")? * overlap;
                vec![-force / self.p("mass_1")?, force / self.p("mass_2")?]
            }
        };
        validate_state(q.len(), &result)?;
        Ok(result)
    }

    fn cartesian(&self, q: &[f64], v: &[f64], a: &[f64]) -> Result<Vec<Particle>> {
        use MechanicsExperiment as M;
        Ok(match self.kind {
            M::Projectile | M::LinearDrag | M::QuadraticDrag => vec![Particle {
                position: [q[0], q[1]],
                velocity: [v[0], v[1]],
                acceleration: [a[0], a[1]],
                mass: self.p("mass")?,
            }],
            M::InclinedPlane => {
                let (s, c) = self.p("incline_angle")?.sin_cos();
                vec![Particle {
                    position: [q[0] * c, -q[0] * s],
                    velocity: [v[0] * c, -v[0] * s],
                    acceleration: [a[0] * c, -a[0] * s],
                    mass: self.p("mass")?,
                }]
            }
            M::Atwood => vec![
                Particle {
                    position: [-0.35, -1.0 - q[0]],
                    velocity: [0.0, -v[0]],
                    acceleration: [0.0, -a[0]],
                    mass: self.p("mass_1")?,
                },
                Particle {
                    position: [0.35, -1.0 + q[0]],
                    velocity: [0.0, v[0]],
                    acceleration: [0.0, a[0]],
                    mass: self.p("mass_2")?,
                },
            ],
            M::DoublePendulum => {
                let (l1, l2) = (self.p("length_1")?, self.p("length_2")?);
                let (s1, c1) = q[0].sin_cos();
                let (s2, c2) = q[1].sin_cos();
                let first = Particle {
                    position: [l1 * s1, -l1 * c1],
                    velocity: [l1 * v[0] * c1, l1 * v[0] * s1],
                    acceleration: [
                        l1 * (a[0] * c1 - v[0].powi(2) * s1),
                        l1 * (a[0] * s1 + v[0].powi(2) * c1),
                    ],
                    mass: self.p("mass_1")?,
                };
                let second = Particle {
                    position: [first.position[0] + l2 * s2, first.position[1] - l2 * c2],
                    velocity: [
                        first.velocity[0] + l2 * v[1] * c2,
                        first.velocity[1] + l2 * v[1] * s2,
                    ],
                    acceleration: [
                        first.acceleration[0] + l2 * (a[1] * c2 - v[1].powi(2) * s2),
                        first.acceleration[1] + l2 * (a[1] * s2 + v[1].powi(2) * c2),
                    ],
                    mass: self.p("mass_2")?,
                };
                vec![first, second]
            }
            M::CoupledOscillators | M::ElasticCollision => {
                let offsets = if self.kind == M::CoupledOscillators {
                    [-0.75, 0.75]
                } else {
                    [0.0, 0.0]
                };
                vec![
                    Particle {
                        position: [q[0] + offsets[0], 0.0],
                        velocity: [v[0], 0.0],
                        acceleration: [a[0], 0.0],
                        mass: self.p("mass_1")?,
                    },
                    Particle {
                        position: [q[1] + offsets[1], 0.0],
                        velocity: [v[1], 0.0],
                        acceleration: [a[1], 0.0],
                        mass: self.p("mass_2")?,
                    },
                ]
            }
        })
    }

    fn energies(&self, q: &[f64], particles: &[Particle]) -> Result<(f64, f64)> {
        let kinetic = particles
            .iter()
            .map(|body| 0.5 * body.mass * (body.velocity[0].powi(2) + body.velocity[1].powi(2)))
            .sum();
        use MechanicsExperiment as M;
        let potential = match self.kind {
            M::Projectile | M::LinearDrag | M::QuadraticDrag | M::InclinedPlane => {
                self.p("mass")? * self.p("gravity")? * particles[0].position[1]
            }
            M::Atwood => (self.p("mass_2")? - self.p("mass_1")?) * self.p("gravity")? * q[0],
            M::DoublePendulum => {
                let (m1, m2, l1, l2, g) = (
                    self.p("mass_1")?,
                    self.p("mass_2")?,
                    self.p("length_1")?,
                    self.p("length_2")?,
                    self.p("gravity")?,
                );
                (m1 + m2) * g * l1 * 2.0 * (0.5 * q[0]).sin().powi(2)
                    + m2 * g * l2 * 2.0 * (0.5 * q[1]).sin().powi(2)
            }
            M::CoupledOscillators => {
                0.5 * (self.p("stiffness_left")? * q[0].powi(2)
                    + self.p("stiffness_coupling")? * (q[1] - q[0]).powi(2)
                    + self.p("stiffness_right")? * q[1].powi(2))
            }
            M::ElasticCollision => {
                let overlap = (self.p("radius_1")? + self.p("radius_2")? - (q[1] - q[0])).max(0.0);
                0.5 * self.p("contact_stiffness")? * overlap.powi(2)
            }
        };
        Ok((kinetic, potential))
    }

    /// Exact trajectories use authored initial conditions at t=0. These are
    /// comparison channels, never an alternate numerical evolution path.
    fn reference_particles(&self, time_s: f64) -> Result<Vec<([f64; 2], [f64; 2])>> {
        use MechanicsExperiment as M;
        if time_s < 0.0 {
            return Ok(Vec::new());
        }
        let reference = match self.kind {
            M::Projectile | M::LinearDrag => {
                let g = self.p("gravity")?;
                let vx = self.p("initial_velocity_x")?;
                let vy = self.p("initial_velocity_y")?;
                let rate = if self.kind == M::LinearDrag {
                    self.p("drag_coefficient")? / self.p("mass")?
                } else {
                    0.0
                };
                let z = rate * time_s;
                // phi = integral(exp(-rate*t)); psi = integral(phi).
                // Their series avoids cancellation and gives the exact zero-
                // drag limit. For |z| <= 1e-3 the first omitted relative term
                // is below 4e-22; reference arithmetic still uses f64.
                let (phi, psi) = if z.abs() <= 1e-3 {
                    let phi_factor = 1.0
                        + z * (-0.5
                            + z * (1.0 / 6.0 + z * (-1.0 / 24.0 + z * (1.0 / 120.0 - z / 720.0))));
                    let psi_factor = 0.5
                        + z * (-1.0 / 6.0
                            + z * (1.0 / 24.0
                                + z * (-1.0 / 120.0 + z * (1.0 / 720.0 - z / 5040.0))));
                    (time_s * phi_factor, time_s * time_s * psi_factor)
                } else {
                    let phi = -(-z).exp_m1() / rate;
                    (phi, (time_s - phi) / rate)
                };
                vec![(
                    [
                        self.p("initial_x")? + vx * phi,
                        self.p("initial_y")? + vy * phi - g * psi,
                    ],
                    [vx * (-z).exp(), vy * (-z).exp() - g * phi],
                )]
            }
            M::InclinedPlane | M::Atwood => {
                let a = self.acceleration(&[0.0], &[0.0])?[0];
                let q = self.p("initial_position")?
                    + self.p("initial_velocity")? * time_s
                    + 0.5 * a * time_s * time_s;
                let v = self.p("initial_velocity")? + a * time_s;
                if self.kind == M::InclinedPlane {
                    let (s, c) = self.p("incline_angle")?.sin_cos();
                    vec![([q * c, -q * s], [v * c, -v * s])]
                } else {
                    vec![([-0.35, -1.0 - q], [0.0, -v]), ([0.35, -1.0 + q], [0.0, v])]
                }
            }
            _ => Vec::new(),
        };
        Ok(reference)
    }
}

impl OdeModel for MechanicsModel {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }

    fn mechanical_system(&self) -> Option<physica_core::MechanicalSystem> {
        Some(physica_core::MechanicalSystem {
            degrees_of_freedom: self.metadata.state.len() / 2,
            velocity_independent: self.kind.velocity_independent(),
        })
    }

    fn with_parameters(&self, parameters: ParameterSet) -> Result<Box<dyn OdeModel>> {
        let candidate = Self {
            kind: self.kind,
            metadata: self.metadata.clone(),
            parameters,
        };
        candidate.validate_domain()?;
        Ok(Box::new(candidate))
    }

    fn initial_state(&self) -> Result<Vec<f64>> {
        use MechanicsExperiment as M;
        let state = match self.kind {
            M::Projectile | M::LinearDrag | M::QuadraticDrag => vec![
                self.p("initial_x")?,
                self.p("initial_y")?,
                self.p("initial_velocity_x")?,
                self.p("initial_velocity_y")?,
            ],
            M::InclinedPlane | M::Atwood => {
                vec![self.p("initial_position")?, self.p("initial_velocity")?]
            }
            M::DoublePendulum => vec![
                self.p("initial_angle_1")?,
                self.p("initial_angle_2")?,
                self.p("initial_angular_velocity_1")?,
                self.p("initial_angular_velocity_2")?,
            ],
            M::CoupledOscillators | M::ElasticCollision => vec![
                self.p("initial_position_1")?,
                self.p("initial_position_2")?,
                self.p("initial_velocity_1")?,
                self.p("initial_velocity_2")?,
            ],
        };
        validate_state(self.metadata.state.len(), &state)?;
        Ok(state)
    }

    fn derivative(&self, time_s: f64, state: &[f64], output: &mut [f64]) -> Result<()> {
        validate_time(time_s)?;
        let dimension = self.metadata.state.len();
        validate_state(dimension, state)?;
        if output.len() != dimension {
            return Err(PhysicsError::DerivativeDimension {
                expected: dimension,
                actual: output.len(),
            });
        }
        let (q, v) = state.split_at(dimension / 2);
        let a = self.acceleration(q, v)?;
        output[..v.len()].copy_from_slice(v);
        output[v.len()..].copy_from_slice(&a);
        Ok(())
    }

    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<Observable>> {
        validate_time(time_s)?;
        validate_state(self.metadata.state.len(), state)?;
        let (q, v) = state.split_at(state.len() / 2);
        let a = self.acceleration(q, v)?;
        let particles = self.cartesian(q, v, &a)?;
        let (kinetic, potential) = self.energies(q, &particles)?;
        let mut result = Vec::new();
        for (index, body) in particles.iter().enumerate() {
            let suffix = if index == 0 {
                String::new()
            } else {
                "2".into()
            };
            for (axis, coordinate) in ["x", "y"].into_iter().zip(0..2) {
                result.push(observable(
                    &format!("position{suffix}_{axis}"),
                    &format!("Position {} {axis}", index + 1),
                    body.position[coordinate],
                    Dimension::LENGTH,
                    "m",
                ));
                result.push(observable(
                    &format!("velocity{suffix}_{axis}"),
                    &format!("Velocity {} {axis}", index + 1),
                    body.velocity[coordinate],
                    Dimension::velocity(),
                    "m/s",
                ));
                result.push(observable(
                    &format!("acceleration{suffix}_{axis}"),
                    &format!("Acceleration {} {axis}", index + 1),
                    body.acceleration[coordinate],
                    Dimension::acceleration(),
                    "m/s^2",
                ));
            }
        }
        result.extend([
            observable(
                "kinetic_energy",
                "Kinetic energy",
                kinetic,
                Dimension::energy(),
                "J",
            ),
            observable(
                "potential_energy",
                "Potential energy",
                potential,
                Dimension::energy(),
                "J",
            ),
            observable(
                "total_energy",
                "Mechanical energy",
                kinetic + potential,
                Dimension::energy(),
                "J",
            ),
        ]);
        if self.kind == MechanicsExperiment::DoublePendulum {
            result.extend([
                observable(
                    "angle",
                    "First angle",
                    q[0],
                    Dimension::DIMENSIONLESS,
                    "rad",
                ),
                observable(
                    "angle_2",
                    "Second angle",
                    q[1],
                    Dimension::DIMENSIONLESS,
                    "rad",
                ),
                observable(
                    "angular_velocity",
                    "First angular velocity",
                    v[0],
                    Dimension::inverse_time(),
                    "rad/s",
                ),
                observable(
                    "angular_velocity_2",
                    "Second angular velocity",
                    v[1],
                    Dimension::inverse_time(),
                    "rad/s",
                ),
            ]);
        }
        if self.kind == MechanicsExperiment::ElasticCollision {
            let momentum = particles
                .iter()
                .map(|body| body.mass * body.velocity[0])
                .sum();
            let overlap = (self.p("radius_1")? + self.p("radius_2")? - (q[1] - q[0])).max(0.0);
            result.push(observable(
                "momentum_x",
                "Total horizontal momentum",
                momentum,
                MOMENTUM,
                "kg*m/s",
            ));
            result.push(observable(
                "contact_force",
                "Compressive contact force",
                self.p("contact_stiffness")? * overlap,
                FORCE,
                "N",
            ));
        }
        if self.kind == MechanicsExperiment::Atwood {
            let tension = 2.0 * self.p("mass_1")? * self.p("mass_2")? * self.p("gravity")?
                / (self.p("mass_1")? + self.p("mass_2")?);
            result.push(observable("tension", "String tension", tension, FORCE, "N"));
        }
        for (index, (position, velocity)) in self.reference_particles(time_s)?.iter().enumerate() {
            let suffix = if index == 0 { "" } else { "2" };
            for (axis, coordinate) in ["x", "y"].into_iter().zip(0..2) {
                result.push(observable(
                    &format!("reference_position{suffix}_{axis}"),
                    &format!("Analytical position {} {axis}", index + 1),
                    position[coordinate],
                    Dimension::LENGTH,
                    "m",
                ));
                result.push(observable(
                    &format!("reference_velocity{suffix}_{axis}"),
                    &format!("Analytical velocity {} {axis}", index + 1),
                    velocity[coordinate],
                    Dimension::velocity(),
                    "m/s",
                ));
            }
        }
        if let Some(index) = result.iter().position(|value| !value.value_si.is_finite()) {
            return Err(PhysicsError::NonFinite {
                context: "mechanics observation",
                index,
            });
        }
        Ok(result)
    }
}

struct Particle {
    position: [f64; 2],
    velocity: [f64; 2],
    acceleration: [f64; 2],
    mass: f64,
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

fn state(id: &str, dimension: Dimension, unit: &str) -> StateVariable {
    StateVariable {
        id: id.into(),
        label: id.replace('_', " "),
        dimension,
        unit: unit.into(),
    }
}

fn metadata(kind: MechanicsExperiment) -> ModelMetadata {
    use MechanicsExperiment as M;
    let mass = || parameter("mass", "Mass", Dimension::MASS, "kg", 1.0, [0.01, 100.0]);
    let gravity = || {
        parameter(
            "gravity",
            "Gravity magnitude",
            Dimension::acceleration(),
            "m/s^2",
            9.81,
            [0.01, 100.0],
        )
    };
    let masses = || {
        vec![
            parameter(
                "mass_1",
                "First mass",
                Dimension::MASS,
                "kg",
                1.0,
                [0.05, 100.0],
            ),
            parameter(
                "mass_2",
                "Second mass",
                Dimension::MASS,
                "kg",
                1.0,
                [0.05, 100.0],
            ),
        ]
    };
    let linear_state = || {
        vec![
            state("position", Dimension::LENGTH, "m"),
            state("velocity", Dimension::velocity(), "m/s"),
        ]
    };
    let pair_state = || {
        vec![
            state("position_1", Dimension::LENGTH, "m"),
            state("position_2", Dimension::LENGTH, "m"),
            state("velocity_1", Dimension::velocity(), "m/s"),
            state("velocity_2", Dimension::velocity(), "m/s"),
        ]
    };
    let (parameters, state_schema, equation, assumptions, reference) = match kind {
        M::Projectile | M::LinearDrag | M::QuadraticDrag => {
            let mut parameters = vec![
                mass(),
                gravity(),
                parameter(
                    "initial_x",
                    "Initial x",
                    Dimension::LENGTH,
                    "m",
                    0.0,
                    [-1000.0, 1000.0],
                ),
                parameter(
                    "initial_y",
                    "Initial y",
                    Dimension::LENGTH,
                    "m",
                    1.0,
                    [-1000.0, 1000.0],
                ),
                parameter(
                    "initial_velocity_x",
                    "Initial horizontal velocity",
                    Dimension::velocity(),
                    "m/s",
                    4.0,
                    [-100.0, 100.0],
                ),
                parameter(
                    "initial_velocity_y",
                    "Initial vertical velocity",
                    Dimension::velocity(),
                    "m/s",
                    6.0,
                    [-100.0, 100.0],
                ),
            ];
            let equation = match kind {
                M::LinearDrag => {
                    parameters.push(parameter(
                        "drag_coefficient",
                        "Linear drag coefficient",
                        Dimension([0, 1, -1, 0, 0, 0, 0]),
                        "kg/s",
                        0.3,
                        [0.0, 10.0],
                    ));
                    "r'=v; m v'=(0,-m g)-b v; E'= -b |v|^2"
                }
                M::QuadraticDrag => {
                    parameters.push(parameter(
                        "drag_coefficient",
                        "Quadratic drag coefficient",
                        Dimension([-1, 1, 0, 0, 0, 0, 0]),
                        "kg/m",
                        0.05,
                        [0.0, 10.0],
                    ));
                    "r'=v; m v'=(0,-m g)-c |v| v; E'= -c |v|^3"
                }
                _ => "r'=v; v'=(0,-g); E=m |v|^2/2+m g y",
            };
            (
                parameters,
                vec![
                    state("position_x", Dimension::LENGTH, "m"),
                    state("position_y", Dimension::LENGTH, "m"),
                    state("velocity_x", Dimension::velocity(), "m/s"),
                    state("velocity_y", Dimension::velocity(), "m/s"),
                ],
                equation,
                "Point particle; constant uniform gravity, no buoyancy or wind. Drag is an ideal empirical law with constant coefficient. No ground, impact, landing or range event; motion continues below y=0.",
                "https://openstax.org/books/university-physics-volume-1/pages/6-4-drag-force-and-terminal-speed",
            )
        }
        M::InclinedPlane => {
            let parameters = vec![
                mass(),
                gravity(),
                parameter(
                    "incline_angle",
                    "Incline angle",
                    Dimension::DIMENSIONLESS,
                    "rad",
                    0.5,
                    [0.01, 1.55],
                ),
                parameter(
                    "friction_coefficient",
                    "Coulomb friction coefficient",
                    Dimension::DIMENSIONLESS,
                    "1",
                    0.2,
                    [0.0, 2.0],
                ),
                parameter(
                    "initial_position",
                    "Initial downhill coordinate",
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
                    [0.0, 100.0],
                ),
            ];
            (
                parameters,
                linear_state(),
                "s'=v; v'=g sin(alpha)-mu g cos(alpha) for supported downhill sliding; E'=-mu m g cos(alpha) v",
                "Infinite rigid straight incline, point mass, kinetic Coulomb friction. Requires downhill velocity and tan(alpha)>=mu. Stiction, stopping, reversal and event localization are not supported; parameter combinations requiring those transitions are rejected.",
                "https://openstax.org/books/university-physics-volume-1/pages/6-2-friction",
            )
        }
        M::Atwood => {
            let mut parameters = masses();
            parameters[0].default_si = 1.5;
            parameters.extend([
                gravity(),
                parameter(
                    "initial_position",
                    "Initial downward displacement of first mass",
                    Dimension::LENGTH,
                    "m",
                    0.0,
                    [-100.0, 100.0],
                ),
                parameter(
                    "initial_velocity",
                    "Initial downward velocity of first mass",
                    Dimension::velocity(),
                    "m/s",
                    0.0,
                    [-100.0, 100.0],
                ),
            ]);
            (
                parameters,
                linear_state(),
                "q'=v; q''=(m1-m2)g/(m1+m2); T=2 m1 m2 g/(m1+m2)",
                "Two point masses, massless inextensible taut string and frictionless massless pulley. q increases downward for mass 1 and upward for mass 2. Displacements are ideal unbounded coordinates; no rope end, impact or pulley inertia.",
                "https://openstax.org/books/university-physics-volume-1/pages/5-6-common-forces",
            )
        }
        M::DoublePendulum => {
            let mut parameters = masses();
            parameters.extend([
                gravity(),
                parameter(
                    "length_1",
                    "First rod length",
                    Dimension::LENGTH,
                    "m",
                    1.0,
                    [0.1, 10.0],
                ),
                parameter(
                    "length_2",
                    "Second rod length",
                    Dimension::LENGTH,
                    "m",
                    1.0,
                    [0.1, 10.0],
                ),
                parameter(
                    "initial_angle_1",
                    "Initial first angle",
                    Dimension::DIMENSIONLESS,
                    "rad",
                    1.0,
                    [-std::f64::consts::PI, std::f64::consts::PI],
                ),
                parameter(
                    "initial_angle_2",
                    "Initial second angle",
                    Dimension::DIMENSIONLESS,
                    "rad",
                    0.4,
                    [-std::f64::consts::PI, std::f64::consts::PI],
                ),
                parameter(
                    "initial_angular_velocity_1",
                    "Initial first angular velocity",
                    Dimension::inverse_time(),
                    "rad/s",
                    0.0,
                    [-20.0, 20.0],
                ),
                parameter(
                    "initial_angular_velocity_2",
                    "Initial second angular velocity",
                    Dimension::inverse_time(),
                    "rad/s",
                    0.0,
                    [-20.0, 20.0],
                ),
            ]);
            (
                parameters,
                vec![
                    state("angle_1", Dimension::DIMENSIONLESS, "rad"),
                    state("angle_2", Dimension::DIMENSIONLESS, "rad"),
                    state("angular_velocity_1", Dimension::inverse_time(), "rad/s"),
                    state("angular_velocity_2", Dimension::inverse_time(), "rad/s"),
                ],
                "(m1+m2)l1 a1+m2 l2 cos(delta)a2=-(m1+m2)g sin(theta1)-m2 l2 omega2^2 sin(delta); l1 cos(delta)a1+l2 a2=-g sin(theta2)+l1 omega1^2 sin(delta)",
                "Two point masses on massless rigid rods, frictionless hinges, fixed pivot, uniform gravity. Both absolute angles measured counterclockwise from downward vertical; delta=theta1-theta2. Nonlinear velocity-coupled accelerations: standard Verlet/leapfrog are inapplicable. Chaotic trajectories require finite-horizon convergence, not indefinite trajectory equality.",
                "https://www.myphysicslab.com/pendulum/double-pendulum-en.html",
            )
        }
        M::CoupledOscillators => {
            let mut parameters = masses();
            parameters.extend([
                parameter(
                    "stiffness_left",
                    "Left stiffness",
                    STIFFNESS,
                    "N/m",
                    4.0,
                    [0.01, 1000.0],
                ),
                parameter(
                    "stiffness_coupling",
                    "Coupling stiffness",
                    STIFFNESS,
                    "N/m",
                    2.0,
                    [0.0, 1000.0],
                ),
                parameter(
                    "stiffness_right",
                    "Right stiffness",
                    STIFFNESS,
                    "N/m",
                    4.0,
                    [0.01, 1000.0],
                ),
                parameter(
                    "initial_position_1",
                    "First initial displacement",
                    Dimension::LENGTH,
                    "m",
                    0.2,
                    [-10.0, 10.0],
                ),
                parameter(
                    "initial_position_2",
                    "Second initial displacement",
                    Dimension::LENGTH,
                    "m",
                    -0.2,
                    [-10.0, 10.0],
                ),
                parameter(
                    "initial_velocity_1",
                    "First initial velocity",
                    Dimension::velocity(),
                    "m/s",
                    0.0,
                    [-100.0, 100.0],
                ),
                parameter(
                    "initial_velocity_2",
                    "Second initial velocity",
                    Dimension::velocity(),
                    "m/s",
                    0.0,
                    [-100.0, 100.0],
                ),
            ]);
            (
                parameters,
                pair_state(),
                "m1 x1''=-(kl+kc)x1+kc x2; m2 x2''=kc x1-(kr+kc)x2",
                "Two point masses sliding on a horizontal frictionless rail; three ideal massless Hooke springs, fixed outer supports. q are displacements from equilibrium. Rendered rest offsets +/-0.75 m are schematic; masses may pass through each other, with no contact model.",
                "https://phys.libretexts.org/Bookshelves/Classical_Mechanics/Classical_Mechanics_(Tatum)/17%3A_Vibrating_Systems/17.03%3A_Coupled_Oscillations",
            )
        }
        M::ElasticCollision => {
            let mut parameters = masses();
            parameters.extend([
                parameter(
                    "radius_1",
                    "First contact radius",
                    Dimension::LENGTH,
                    "m",
                    0.1,
                    [0.01, 10.0],
                ),
                parameter(
                    "radius_2",
                    "Second contact radius",
                    Dimension::LENGTH,
                    "m",
                    0.1,
                    [0.01, 10.0],
                ),
                parameter(
                    "contact_stiffness",
                    "Contact stiffness",
                    STIFFNESS,
                    "N/m",
                    1000.0,
                    [1.0, 100000.0],
                ),
                parameter(
                    "initial_position_1",
                    "First initial center",
                    Dimension::LENGTH,
                    "m",
                    -0.5,
                    [-100.0, 100.0],
                ),
                parameter(
                    "initial_position_2",
                    "Second initial center",
                    Dimension::LENGTH,
                    "m",
                    0.5,
                    [-100.0, 100.0],
                ),
                parameter(
                    "initial_velocity_1",
                    "First initial velocity",
                    Dimension::velocity(),
                    "m/s",
                    1.0,
                    [-100.0, 100.0],
                ),
                parameter(
                    "initial_velocity_2",
                    "Second initial velocity",
                    Dimension::velocity(),
                    "m/s",
                    -1.0,
                    [-100.0, 100.0],
                ),
            ]);
            (
                parameters,
                pair_state(),
                "delta=max(0,r1+r2-(x2-x1)); F1=-k delta; F2=k delta; U=k delta^2/2",
                "One-dimensional ordered particle centers, finite-duration unilateral linear elastic contact; not instantaneous rigid collision or a calibrated Hertz material law. No dissipation, external forces, rotation or adhesion. Centers must not cross. Resolve contact frequency sqrt(k(1/m1+1/m2)); large timesteps can miss contact and invalidate results.",
                "https://openstax.org/books/university-physics-volume-1/pages/9-4-types-of-collisions",
            )
        }
    };
    ModelMetadata { id:kind.id().into(),version:1,title:kind.title().into(),description:format!("Simulated: {equation}"),assumptions:vec![assumptions.into(),"All values are canonical SI; output is simulated, not measured experimental data. No automatic numerical accuracy guarantee is implied by supported parameter bounds.".into()],references:vec![reference.into()],parameters,state:state_schema }
}

#[cfg(test)]
#[path = "mechanics_tests.rs"]
mod tests;
