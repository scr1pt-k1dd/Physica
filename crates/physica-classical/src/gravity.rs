//! SI Newtonian gravity and a physical-unit circular restricted three-body model.
//!
//! Planar right-handed x/y frame, +z out of plane. States are `[q..., v...]`.
//! The two-body state is relative r=r2-r1; observations are barycentric. Three
//! massive bodies use inertial Cartesian positions. CR3BP uses the barycentric
//! frame rotating counterclockwise with n=sqrt(G*(m1+m2)/a^3); its test body does
//! not react back on the primaries. No softening, collisions or event location:
//! any evaluated separation <= minimum_separation returns an error. Finite-step
//! methods can skip an encounter, so convergence and appropriate dt remain the
//! caller's responsibility. Equations, anomaly references, assumptions and units
//! are documented in docs/experiments/gravity.md. All readings are simulated.

use physica_core::{
    Dimension, MechanicalSystem, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet,
    PhysicsError, Result, StateVariable, validate_state, validate_time,
};

const G_DIM: Dimension = Dimension([3, -1, -2, 0, 0, 0, 0]);
const SPECIFIC_ENERGY: Dimension = Dimension([2, 0, -2, 0, 0, 0, 0]);
const ANGULAR_MOMENTUM: Dimension = Dimension([2, 1, -1, 0, 0, 0, 0]);
const MOMENTUM: Dimension = Dimension([1, 1, -1, 0, 0, 0, 0]);
const G_DEFAULT: f64 = 6.67430e-11;

/// Distinct gravity experiments; scattering additionally enforces an unbound
/// domain and exposes asymptotic quantities and a hyperbolic anomaly reference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GravityExperiment {
    Kepler,
    ThreeBody,
    Scattering,
    RestrictedThreeBody,
}

impl GravityExperiment {
    pub const ALL: [Self; 4] = [
        Self::Kepler,
        Self::ThreeBody,
        Self::Scattering,
        Self::RestrictedThreeBody,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Kepler => "classical.kepler-orbit",
            Self::ThreeBody => "classical.three-body-gravity",
            Self::Scattering => "classical.gravity-scattering",
            Self::RestrictedThreeBody => "classical.restricted-three-body",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Kepler => "Two-body Kepler orbit",
            Self::ThreeBody => "Newtonian three-body gravity",
            Self::Scattering => "Hyperbolic gravitational scattering",
            Self::RestrictedThreeBody => "Circular restricted three-body problem",
        }
    }
}

/// Immutable physical parameters and stable state/observation metadata.
pub struct GravityModel {
    kind: GravityExperiment,
    metadata: ModelMetadata,
    parameters: ParameterSet,
}

#[derive(Clone, Copy)]
struct Body {
    r: [f64; 2],
    v: [f64; 2],
    a: [f64; 2],
    mass: f64,
}

#[derive(Clone, Copy)]
struct Elements {
    mu: f64,
    epsilon: f64,
    h: f64,
    eccentricity: f64,
    p: [f64; 2],
    q: [f64; 2],
}

impl GravityModel {
    pub fn new(kind: GravityExperiment) -> Result<Self> {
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

    pub fn kind(&self) -> GravityExperiment {
        self.kind
    }

    fn p(&self, key: &str) -> Result<f64> {
        self.parameters
            .get(key)
            .ok_or_else(|| PhysicsError::UnknownParameter(key.into()))
    }

    fn raw_initial_state(&self) -> Result<Vec<f64>> {
        let mut state = Vec::new();
        if self.kind == GravityExperiment::ThreeBody {
            for prefix in ["initial_position", "initial_velocity"] {
                for i in 1..=3 {
                    for axis in ["x", "y"] {
                        state.push(self.p(&format!("{prefix}_{i}_{axis}"))?);
                    }
                }
            }
        } else {
            for key in [
                "initial_x",
                "initial_y",
                "initial_velocity_x",
                "initial_velocity_y",
            ] {
                state.push(self.p(key)?);
            }
        }
        validate_state(self.metadata.state.len(), &state)?;
        Ok(state)
    }

    fn validate_domain(&self) -> Result<()> {
        self.metadata.validate_parameters(&self.parameters)?;
        let state = self.raw_initial_state()?;
        self.accelerations(&state)?;
        if matches!(
            self.kind,
            GravityExperiment::Kepler | GravityExperiment::Scattering
        ) {
            let e = self.elements(&state)?;
            let scale = e.mu / norm([state[0], state[1]]);
            let bound = self.kind == GravityExperiment::Kepler;
            if (bound && e.epsilon >= -1e-10 * scale) || (!bound && e.epsilon <= 1e-10 * scale) {
                return Err(PhysicsError::InvalidParameter {
                    key: "initial_velocity_x".into(),
                    reason: if bound { "Kepler requires a bound, non-parabolic ellipse" }
                        else { "scattering requires positive hyperbolic specific energy, away from the parabolic limit" }.into(),
                });
            }
            let periapsis = e.h * e.h / (e.mu * (1.0 + e.eccentricity));
            if !periapsis.is_finite() || periapsis <= self.p("minimum_separation")? {
                return Err(PhysicsError::InvalidParameter {
                    key: "minimum_separation".into(),
                    reason: "authored orbit must have nonzero angular momentum and periapsis beyond the stopping separation".into(),
                });
            }
            if (bound && e.eccentricity >= 1.0) || (!bound && e.eccentricity <= 1.0) {
                return Err(invalid(
                    "orbital elements are unresolved near the parabolic or radial limit",
                ));
            }
        }
        self.observe(0.0, &state)?;
        Ok(())
    }

    fn distance(&self, r: [f64; 2]) -> Result<f64> {
        let d = norm(r);
        if !d.is_finite() || d <= self.p("minimum_separation")? {
            return Err(invalid(
                "gravitational separation is non-finite or at/below minimum_separation; no softening or collision response is provided",
            ));
        }
        Ok(d)
    }

    fn masses(&self) -> Result<[f64; 3]> {
        Ok([
            self.p("mass_1")?,
            self.p("mass_2")?,
            if self.kind == GravityExperiment::ThreeBody {
                self.p("mass_3")?
            } else {
                0.0
            },
        ])
    }

    fn rotating_geometry(&self) -> Result<(f64, [f64; 2])> {
        let m = self.masses()?;
        let separation = self.p("primary_separation")?;
        let mass_fraction = m[1] / (m[0] + m[1]);
        Ok((
            (self.p("gravitational_constant")? * (m[0] + m[1]) / separation.powi(3)).sqrt(),
            [
                -mass_fraction * separation,
                (1.0 - mass_fraction) * separation,
            ],
        ))
    }

    fn accelerations(&self, state: &[f64]) -> Result<Vec<f64>> {
        validate_state(self.metadata.state.len(), state)?;
        let g = self.p("gravitational_constant")?;
        let m = self.masses()?;
        let mut a = vec![0.0; state.len() / 2];
        match self.kind {
            GravityExperiment::Kepler | GravityExperiment::Scattering => {
                let r = [state[0], state[1]];
                let d = self.distance(r)?;
                let magnitude = g * (m[0] + m[1]) / d / d;
                for axis in 0..2 {
                    a[axis] = -magnitude * r[axis] / d;
                }
            }
            GravityExperiment::ThreeBody => {
                for i in 0..3 {
                    for j in i + 1..3 {
                        let r = [
                            state[2 * j] - state[2 * i],
                            state[2 * j + 1] - state[2 * i + 1],
                        ];
                        let d = self.distance(r)?;
                        let factor = g / d / d;
                        for axis in 0..2 {
                            let direction = r[axis] / d;
                            a[2 * i + axis] += factor * m[j] * direction;
                            a[2 * j + axis] -= factor * m[i] * direction;
                        }
                    }
                }
            }
            GravityExperiment::RestrictedThreeBody => {
                let (n, primary_x) = self.rotating_geometry()?;
                a[0] = n * n * state[0] + 2.0 * n * state[3];
                a[1] = n * n * state[1] - 2.0 * n * state[2];
                for i in 0..2 {
                    let r = [state[0] - primary_x[i], state[1]];
                    let d = self.distance(r)?;
                    let magnitude = g * m[i] / d / d;
                    for axis in 0..2 {
                        a[axis] -= magnitude * r[axis] / d;
                    }
                }
                if self.p("minimum_separation")? >= self.p("primary_separation")? {
                    return Err(invalid(
                        "primary separation must exceed the stopping separation",
                    ));
                }
            }
        }
        validate_state(state.len() / 2, &a)?;
        Ok(a)
    }

    fn elements(&self, state: &[f64]) -> Result<Elements> {
        let r = [state[0], state[1]];
        let v = [state[2], state[3]];
        let d = self.distance(r)?;
        let m = self.masses()?;
        let mu = self.p("gravitational_constant")? * (m[0] + m[1]);
        let speed2 = dot(v, v);
        let epsilon = 0.5 * speed2 - mu / d;
        let h = cross(r, v);
        let rv = dot(r, v);
        let ev = [
            (speed2 - mu / d) * r[0] / mu - rv * v[0] / mu,
            (speed2 - mu / d) * r[1] / mu - rv * v[1] / mu,
        ];
        let eccentricity = norm(ev);
        let p = if eccentricity > 0.0 {
            [ev[0] / eccentricity, ev[1] / eccentricity]
        } else {
            [r[0] / d, r[1] / d]
        };
        let direction = if h < 0.0 { -1.0 } else { 1.0 };
        let q = [-direction * p[1], direction * p[0]];
        validate_state(4, &[mu, epsilon, h, eccentricity])?;
        Ok(Elements {
            mu,
            epsilon,
            h,
            eccentricity,
            p,
            q,
        })
    }

    fn reference_relative(&self, time_s: f64) -> Result<([f64; 2], [f64; 2])> {
        let initial = self.raw_initial_state()?;
        let e = self.elements(&initial)?;
        let r0 = [initial[0], initial[1]];
        let a = e.mu / (2.0 * e.epsilon.abs());
        let n = (e.mu / a.powi(3)).sqrt();
        let eccentricity = e.eccentricity;
        let (along_p, along_q, velocity_p, velocity_q) = if self.kind == GravityExperiment::Kepler {
            let b = (1.0 - eccentricity * eccentricity).sqrt();
            let initial_anomaly = (dot(r0, e.q) / (a * b)).atan2(dot(r0, e.p) / a + eccentricity);
            let mean = initial_anomaly - eccentricity * initial_anomaly.sin() + n * time_s;
            validate_state(1, &[mean])?;
            let target = mean.rem_euclid(std::f64::consts::TAU);
            let (mut low, mut high) = (0.0, std::f64::consts::TAU);
            for _ in 0..80 {
                let mid = 0.5 * (low + high);
                if mid - eccentricity * mid.sin() < target {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let anomaly = 0.5 * (low + high);
            let rate = n / (1.0 - eccentricity * anomaly.cos());
            (
                a * (anomaly.cos() - eccentricity),
                a * b * anomaly.sin(),
                -a * anomaly.sin() * rate,
                a * b * anomaly.cos() * rate,
            )
        } else {
            let b = (eccentricity * eccentricity - 1.0).sqrt();
            let initial_anomaly = (dot(r0, e.q) / (a * b)).asinh();
            let mean = eccentricity * initial_anomaly.sinh() - initial_anomaly + n * time_s;
            validate_state(1, &[mean])?;
            let target = mean.abs();
            let (mut low, mut high) = (0.0, (target / eccentricity).asinh() + 1.0);
            for _ in 0..16 {
                if eccentricity * high.sinh() - high >= target {
                    break;
                }
                high *= 2.0;
            }
            if !high.is_finite() || high > 700.0 || eccentricity * high.sinh() - high < target {
                return Err(invalid(
                    "hyperbolic reference anomaly exceeded its finite evaluation domain",
                ));
            }
            for _ in 0..100 {
                let mid = 0.5 * (low + high);
                if eccentricity * mid.sinh() - mid < target {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let anomaly = mean.signum() * 0.5 * (low + high);
            let rate = n / (eccentricity * anomaly.cosh() - 1.0);
            (
                a * (eccentricity - anomaly.cosh()),
                a * b * anomaly.sinh(),
                -a * anomaly.sinh() * rate,
                a * b * anomaly.cosh() * rate,
            )
        };
        let r = [
            along_p * e.p[0] + along_q * e.q[0],
            along_p * e.p[1] + along_q * e.q[1],
        ];
        let v = [
            velocity_p * e.p[0] + velocity_q * e.q[0],
            velocity_p * e.p[1] + velocity_q * e.q[1],
        ];
        validate_state(4, &[r[0], r[1], v[0], v[1]])?;
        Ok((r, v))
    }

    fn bodies(&self, state: &[f64], acceleration: &[f64]) -> Result<Vec<Body>> {
        let m = self.masses()?;
        Ok(match self.kind {
            GravityExperiment::Kepler | GravityExperiment::Scattering => {
                let total = m[0] + m[1];
                (0..2)
                    .map(|i| {
                        let fraction = if i == 0 { -m[1] / total } else { m[0] / total };
                        Body {
                            r: [fraction * state[0], fraction * state[1]],
                            v: [fraction * state[2], fraction * state[3]],
                            a: [fraction * acceleration[0], fraction * acceleration[1]],
                            mass: m[i],
                        }
                    })
                    .collect()
            }
            GravityExperiment::ThreeBody => (0..3)
                .map(|i| Body {
                    r: [state[2 * i], state[2 * i + 1]],
                    v: [state[6 + 2 * i], state[7 + 2 * i]],
                    a: [acceleration[2 * i], acceleration[2 * i + 1]],
                    mass: m[i],
                })
                .collect(),
            GravityExperiment::RestrictedThreeBody => {
                let (_, primary_x) = self.rotating_geometry()?;
                vec![
                    Body {
                        r: [state[0], state[1]],
                        v: [state[2], state[3]],
                        a: [acceleration[0], acceleration[1]],
                        mass: self.p("test_mass")?,
                    },
                    Body {
                        r: [primary_x[0], 0.0],
                        v: [0.0; 2],
                        a: [0.0; 2],
                        mass: m[0],
                    },
                    Body {
                        r: [primary_x[1], 0.0],
                        v: [0.0; 2],
                        a: [0.0; 2],
                        mass: m[1],
                    },
                ]
            }
        })
    }
}

impl OdeModel for GravityModel {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }
    fn mechanical_system(&self) -> Option<MechanicalSystem> {
        Some(MechanicalSystem {
            degrees_of_freedom: self.metadata.state.len() / 2,
            velocity_independent: self.kind != GravityExperiment::RestrictedThreeBody,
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
        self.raw_initial_state()
    }
    fn derivative(&self, time_s: f64, state: &[f64], output: &mut [f64]) -> Result<()> {
        validate_time(time_s)?;
        let a = self.accelerations(state)?;
        if output.len() != state.len() {
            return Err(PhysicsError::DerivativeDimension {
                expected: state.len(),
                actual: output.len(),
            });
        }
        let n = state.len() / 2;
        output[..n].copy_from_slice(&state[n..]);
        output[n..].copy_from_slice(&a);
        Ok(())
    }
    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<Observable>> {
        validate_time(time_s)?;
        let acceleration = self.accelerations(state)?;
        let bodies = self.bodies(state, &acceleration)?;
        let mut result = Vec::new();
        for (i, body) in bodies.iter().enumerate() {
            let suffix = if i == 0 {
                String::new()
            } else {
                (i + 1).to_string()
            };
            for (j, axis) in ["x", "y", "z"].iter().enumerate() {
                for (prefix, value, dimension, unit) in [
                    (
                        "position",
                        if j < 2 { body.r[j] } else { 0.0 },
                        Dimension::LENGTH,
                        "m",
                    ),
                    (
                        "velocity",
                        if j < 2 { body.v[j] } else { 0.0 },
                        Dimension::velocity(),
                        "m/s",
                    ),
                    (
                        "acceleration",
                        if j < 2 { body.a[j] } else { 0.0 },
                        Dimension::acceleration(),
                        "m/s^2",
                    ),
                ] {
                    result.push(observable(
                        &format!("{prefix}{suffix}_{axis}"),
                        value,
                        dimension,
                        unit,
                    ));
                }
            }
        }
        if self.kind == GravityExperiment::RestrictedThreeBody {
            let (n, primary_x) = self.rotating_geometry()?;
            let r = [state[0], state[1]];
            let potential = self.p("gravitational_constant")?
                * (self.p("mass_1")? / self.distance([r[0] - primary_x[0], r[1]])?
                    + self.p("mass_2")? / self.distance([r[0] - primary_x[1], r[1]])?);
            let jacobi =
                n * n * dot(r, r) + 2.0 * potential - state[2] * state[2] - state[3] * state[3];
            let test_mass = self.p("test_mass")?;
            result.extend([
                observable("jacobi_constant", jacobi, SPECIFIC_ENERGY, "m^2/s^2"),
                observable("rotation_rate", n, Dimension::inverse_time(), "rad/s"),
                observable(
                    "rotating_kinetic_energy",
                    0.5 * test_mass * (state[2] * state[2] + state[3] * state[3]),
                    Dimension::energy(),
                    "J",
                ),
                observable(
                    "effective_potential_energy",
                    -test_mass * (potential + 0.5 * n * n * dot(r, r)),
                    Dimension::energy(),
                    "J",
                ),
                observable(
                    "jacobi_energy",
                    -0.5 * test_mass * jacobi,
                    Dimension::energy(),
                    "J",
                ),
            ]);
        } else {
            let kinetic: f64 = bodies.iter().map(|b| 0.5 * b.mass * dot(b.v, b.v)).sum();
            let mut potential = 0.0;
            let g = self.p("gravitational_constant")?;
            for i in 0..bodies.len() {
                for j in i + 1..bodies.len() {
                    let r = [
                        bodies[j].r[0] - bodies[i].r[0],
                        bodies[j].r[1] - bodies[i].r[1],
                    ];
                    potential -= g * bodies[i].mass * bodies[j].mass / self.distance(r)?;
                }
            }
            let angular_momentum: f64 = bodies.iter().map(|b| b.mass * cross(b.r, b.v)).sum();
            result.extend([
                observable("kinetic_energy", kinetic, Dimension::energy(), "J"),
                observable("potential_energy", potential, Dimension::energy(), "J"),
                observable(
                    "total_energy",
                    kinetic + potential,
                    Dimension::energy(),
                    "J",
                ),
                observable(
                    "angular_momentum_z",
                    angular_momentum,
                    ANGULAR_MOMENTUM,
                    "kg*m^2/s",
                ),
            ]);
            let total_mass: f64 = bodies.iter().map(|b| b.mass).sum();
            for (axis, j) in ["x", "y"].iter().zip(0..2) {
                result.push(observable(
                    &format!("barycenter_{axis}"),
                    bodies.iter().map(|b| b.mass * b.r[j]).sum::<f64>() / total_mass,
                    Dimension::LENGTH,
                    "m",
                ));
                result.push(observable(
                    &format!("momentum_{axis}"),
                    bodies.iter().map(|b| b.mass * b.v[j]).sum(),
                    MOMENTUM,
                    "kg*m/s",
                ));
            }
            if matches!(
                self.kind,
                GravityExperiment::Kepler | GravityExperiment::Scattering
            ) {
                let e = self.elements(state)?;
                result.extend([
                    observable(
                        "eccentricity",
                        e.eccentricity,
                        Dimension::DIMENSIONLESS,
                        "1",
                    ),
                    observable(
                        "specific_orbital_energy",
                        e.epsilon,
                        SPECIFIC_ENERGY,
                        "m^2/s^2",
                    ),
                    observable(
                        "relative_separation",
                        norm([state[0], state[1]]),
                        Dimension::LENGTH,
                        "m",
                    ),
                ]);
                if self.kind == GravityExperiment::Kepler && e.epsilon < 0.0 {
                    let a = -e.mu / (2.0 * e.epsilon);
                    result.push(observable(
                        "osculating_period",
                        std::f64::consts::TAU * (a.powi(3) / e.mu).sqrt(),
                        Dimension::TIME,
                        "s",
                    ));
                }
                if self.kind == GravityExperiment::Scattering {
                    if e.epsilon <= 0.0 || e.eccentricity <= 1.0 {
                        return Err(invalid(
                            "scattering numerical state left the resolvable hyperbolic domain; reduce timestep",
                        ));
                    }
                    result.extend([
                        observable(
                            "asymptotic_speed",
                            (2.0 * e.epsilon).sqrt(),
                            Dimension::velocity(),
                            "m/s",
                        ),
                        observable(
                            "asymptotic_deflection",
                            2.0 * (1.0 / e.eccentricity).asin(),
                            Dimension::DIMENSIONLESS,
                            "rad",
                        ),
                        observable(
                            "impact_parameter",
                            e.h.abs() / (2.0 * e.epsilon).sqrt(),
                            Dimension::LENGTH,
                            "m",
                        ),
                    ]);
                }
                let (r, v) = self.reference_relative(time_s)?;
                let m = self.masses()?;
                for i in 0..2 {
                    let suffix = if i == 0 { "" } else { "2" };
                    let fraction = if i == 0 {
                        -m[1] / (m[0] + m[1])
                    } else {
                        m[0] / (m[0] + m[1])
                    };
                    for (axis, j) in ["x", "y", "z"].iter().zip(0..3) {
                        result.push(observable(
                            &format!("reference_position{suffix}_{axis}"),
                            if j < 2 { fraction * r[j] } else { 0.0 },
                            Dimension::LENGTH,
                            "m",
                        ));
                        result.push(observable(
                            &format!("reference_velocity{suffix}_{axis}"),
                            if j < 2 { fraction * v[j] } else { 0.0 },
                            Dimension::velocity(),
                            "m/s",
                        ));
                    }
                }
            }
        }
        if let Some(index) = result.iter().position(|o| !o.value_si.is_finite()) {
            return Err(PhysicsError::NonFinite {
                context: "gravity observation",
                index,
            });
        }
        Ok(result)
    }
}

fn invalid(message: &str) -> PhysicsError {
    PhysicsError::InvalidState(message.into())
}
fn norm(r: [f64; 2]) -> f64 {
    r[0].hypot(r[1])
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn observable(id: &str, value_si: f64, dimension: Dimension, unit: &str) -> Observable {
    Observable {
        id: id.into(),
        label: id.replace('_', " "),
        value_si,
        dimension,
        unit: unit.into(),
    }
}
fn parameter(
    id: &str,
    dimension: Dimension,
    unit: &str,
    default_si: f64,
    bounds: [f64; 2],
) -> ModelParameter {
    ModelParameter {
        id: id.into(),
        label: id.replace('_', " "),
        description: format!("{}; canonical SI {unit}", id.replace('_', " ")),
        dimension,
        unit: unit.into(),
        default_si,
        min_si: Some(bounds[0]),
        max_si: Some(bounds[1]),
    }
}
fn metadata(kind: GravityExperiment) -> ModelMetadata {
    let mut parameters = vec![
        parameter(
            "gravitational_constant",
            G_DIM,
            "m^3/(kg*s^2)",
            G_DEFAULT,
            [1e-15, 1e-3],
        ),
        parameter("mass_1", Dimension::MASS, "kg", 1e11, [1e6, 1e20]),
        parameter("mass_2", Dimension::MASS, "kg", 1e10, [1e6, 1e20]),
        parameter(
            "minimum_separation",
            Dimension::LENGTH,
            "m",
            0.1,
            [1e-6, 1e6],
        ),
    ];
    let mut state = Vec::new();
    if kind == GravityExperiment::ThreeBody {
        parameters[2].default_si = 1e11;
        parameters.push(parameter(
            "mass_3",
            Dimension::MASS,
            "kg",
            1e11,
            [1e6, 1e20],
        ));
        let n = (3.0 * G_DEFAULT * 1e11 / (75.0_f64.sqrt().powi(3))).sqrt();
        let initial = [
            [5.0, 0.0],
            [-2.5, 75.0_f64.sqrt() / 2.0],
            [-2.5, -75.0_f64.sqrt() / 2.0],
        ];
        for (prefix, dimension, unit) in [
            ("position", Dimension::LENGTH, "m"),
            ("velocity", Dimension::velocity(), "m/s"),
        ] {
            for (i, r) in initial.iter().enumerate() {
                let value = if prefix == "position" {
                    *r
                } else {
                    [-n * r[1], n * r[0]]
                };
                for (j, axis) in ["x", "y"].iter().enumerate() {
                    let id = format!("{prefix}_{}_{axis}", i + 1);
                    parameters.push(parameter(
                        &format!("initial_{id}"),
                        dimension,
                        unit,
                        value[j],
                        [-1e8, 1e8],
                    ));
                    state.push(StateVariable {
                        id: id.clone(),
                        label: id,
                        dimension,
                        unit: unit.into(),
                    });
                }
            }
        }
    } else {
        let (x, y, vx, vy) = match kind {
            GravityExperiment::Kepler => (10.0, 0.0, 0.0, 0.75),
            GravityExperiment::Scattering => (-12.0, 3.0, 1.5, 0.0),
            _ => {
                parameters[1].default_si = 9e10;
                parameters.push(parameter(
                    "primary_separation",
                    Dimension::LENGTH,
                    "m",
                    10.0,
                    [1e-3, 1e8],
                ));
                parameters.push(parameter(
                    "test_mass",
                    Dimension::MASS,
                    "kg",
                    1.0,
                    [1e-12, 1e6],
                ));
                (4.0, 8.2, 0.0, 0.0)
            }
        };
        for (id, dimension, unit, value) in [
            ("x", Dimension::LENGTH, "m", x),
            ("y", Dimension::LENGTH, "m", y),
            ("velocity_x", Dimension::velocity(), "m/s", vx),
            ("velocity_y", Dimension::velocity(), "m/s", vy),
        ] {
            parameters.push(parameter(
                &format!("initial_{id}"),
                dimension,
                unit,
                value,
                [-1e8, 1e8],
            ));
            state.push(StateVariable {
                id: id.into(),
                label: id.into(),
                dimension,
                unit: unit.into(),
            });
        }
    }
    let equation = match kind {
        GravityExperiment::Kepler => {
            "r'=v; r''=-G(m1+m2)r/|r|^3, relative bound ellipse; observed bodies about stationary barycenter"
        }
        GravityExperiment::Scattering => {
            "r'=v; r''=-G(m1+m2)r/|r|^3, epsilon>0; eccentricity, v_infinity and angle=2 asin(1/e)"
        }
        GravityExperiment::ThreeBody => {
            "ri'=vi; ri''=sum(j!=i) G*mj*(rj-ri)/|rj-ri|^3; inertial plane"
        }
        GravityExperiment::RestrictedThreeBody => {
            "x''=2n*y'+n^2*x-sum G*mi*(x-xi)/ri^3; y''=-2n*x'+n^2*y-sum G*mi*y/ri^3; n=sqrt(G*(m1+m2)/a^3)"
        }
    };
    ModelMetadata {
        id:kind.id().into(),version:1,title:kind.title().into(),description:equation.into(),
        assumptions:vec![
            "Simulated Newtonian point particles; SI masses, metres and seconds; no relativity, finite radii, drag or hidden softening. Planar x/y coordinates with +z out of plane.".into(),
            "Each evaluated separation must exceed minimum_separation. Errors stop acceptance; no exact impact time or continuous collision detection. Use timestep refinement; close encounters can be skipped by a coarse method.".into(),
            if kind==GravityExperiment::RestrictedThreeBody {
                "Barycentric counterclockwise rotating frame. Body 1 is the passive test particle; bodies 2/3 are stationary primaries in this frame, not inertial rest. Test mass scales diagnostics only; no backreaction. Jacobi energy is rotating effective energy, not inertial mechanical energy.".into()
            } else if kind==GravityExperiment::ThreeBody {
                "Planar inertial frame, three reciprocal inverse-square pair interactions. Chaotic trajectories are assessed over finite horizons; no long-horizon bitwise or energy guarantee.".into()
            } else {
                "Relative state r=r2-r1; plotted body 1/2 use an inertial stationary barycenter. Elliptic/hyperbolic reference uses authored initial elements at t=0. Nonradial periapsis must exceed stopping separation; parabolic/near-parabolic inputs are excluded.".into()
            },
        ],
        references:vec![
            "https://openstax.org/books/university-physics-volume-1/pages/13-5-keplers-laws-of-planetary-motion".into(),
            "https://orbital-mechanics.space/the-n-body-problem/circular-restricted-three-body-problem.html".into(),
            "https://orbital-mechanics.space/time-since-periapsis-and-keplers-equation/hyperbolic-trajectories.html".into(),
        ],parameters,state,
    }
}

#[cfg(test)]
mod tests;
