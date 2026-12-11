//! Planar rotating-frame ODEs, with SI `[x,y,vx,vy]` in a right-handed local
//! frame (+z normal, positive rotation counterclockwise). Coriolis acceleration
//! is `-2 Ω×v`; centrifugal acceleration is `-Ω×(Ω×r)`. The platform origin is
//! inertial, Ω constant. Foucault keeps only vertical Ω=Ωearth sin(latitude),
//! isotropic small-angle restoring acceleration -g*r/L, and drops centrifugal
//! and horizontal-Earth-rotation terms. This is a local linear approximation,
//! not a full spherical-Earth pendulum. References/equations/limits are in
//! docs/experiments/frames.md. Generic RK4 is not energy preserving. All output
//! is simulated; exact reference channels are comparisons, not evolution.
use physica_core::{
    Dimension, MechanicalSystem, ModelMetadata, ModelParameter, Observable, OdeModel, ParameterSet,
    PhysicsError, Result, StateVariable, validate_state, validate_time,
};

/// Two distinct rotating-frame experiments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameExperiment {
    Coriolis,
    Foucault,
}
impl FrameExperiment {
    pub const ALL: [Self; 2] = [Self::Coriolis, Self::Foucault];
    pub const fn id(self) -> &'static str {
        match self {
            Self::Coriolis => "classical.coriolis",
            Self::Foucault => "classical.foucault",
        }
    }
    pub const fn title(self) -> &'static str {
        match self {
            Self::Coriolis => "Motion on a rotating platform",
            Self::Foucault => "Foucault pendulum",
        }
    }
}

/// Immutable, metadata-validated constant-rate rotating-frame model.
pub struct FrameModel {
    kind: FrameExperiment,
    metadata: ModelMetadata,
    parameters: ParameterSet,
}
impl FrameModel {
    pub fn new(kind: FrameExperiment) -> Result<Self> {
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
    fn p(&self, key: &str) -> Result<f64> {
        self.parameters
            .get(key)
            .ok_or_else(|| PhysicsError::UnknownParameter(key.into()))
    }
    fn omega(&self) -> Result<f64> {
        if self.kind == FrameExperiment::Coriolis {
            self.p("rotation_rate")
        } else {
            Ok(self.p("earth_rotation_rate")? * self.p("latitude")?.sin())
        }
    }
    fn restoring(&self) -> Result<f64> {
        if self.kind == FrameExperiment::Coriolis {
            Ok(0.0)
        } else {
            Ok(self.p("gravity")? / self.p("length")?)
        }
    }
    fn validate_domain(&self) -> Result<()> {
        self.metadata.validate_parameters(&self.parameters)?;
        if self.kind == FrameExperiment::Foucault {
            let length = self.p("length")?;
            let frequency = self.restoring()?.sqrt();
            let displacement = self.p("initial_x")?.hypot(self.p("initial_y")?);
            let speed = self
                .p("initial_velocity_x")?
                .hypot(self.p("initial_velocity_y")?);
            // E=.5m(v²+omega0²*r²) is conserved by these exact equations;
            // this bound guarantees the authored motion stays in the linear regime.
            if displacement.hypot(speed / frequency) > 0.1 * length {
                return Err(PhysicsError::InvalidParameter {
                    key: "initial_x".into(),
                    reason: "linear Foucault approximation requires sqrt(r0²+v0²/(g/L)) <= 0.1 L"
                        .into(),
                });
            }
            if self.p("earth_rotation_rate")? > 0.1 * frequency {
                return Err(PhysicsError::InvalidParameter {
                    key: "earth_rotation_rate".into(),
                    reason: "Foucault approximation requires Omega_planet <= 0.1 sqrt(g/L)".into(),
                });
            }
        }
        Ok(())
    }
    fn acceleration(&self, state: &[f64]) -> Result<[f64; 2]> {
        let omega = self.omega()?;
        let coefficient = if self.kind == FrameExperiment::Coriolis {
            omega * omega
        } else {
            -self.restoring()?
        };
        let result = [
            coefficient * state[0] + 2.0 * omega * state[3],
            coefficient * state[1] - 2.0 * omega * state[2],
        ];
        validate_state(2, &result)?;
        Ok(result)
    }
    fn reference(&self, t: f64) -> Result<[f64; 4]> {
        let w = self.omega()?;
        let x = self.p("initial_x")?;
        let y = self.p("initial_y")?;
        let vx = self.p("initial_velocity_x")?;
        let vy = self.p("initial_velocity_y")?;
        let (u, du) = if self.kind == FrameExperiment::Coriolis {
            let inertial_v = [vx - w * y, vy + w * x];
            ([x + inertial_v[0] * t, y + inertial_v[1] * t], inertial_v)
        } else {
            let nu = (self.restoring()? + w * w).sqrt();
            let (s, c) = (nu * t).sin_cos();
            let a = [vx - w * y, vy + w * x];
            (
                [x * c + a[0] * s / nu, y * c + a[1] * s / nu],
                [-nu * x * s + a[0] * c, -nu * y * s + a[1] * c],
            )
        };
        let q = rotate(-w * t, u);
        let d = rotate(-w * t, du);
        let result = [q[0], q[1], d[0] + w * q[1], d[1] - w * q[0]];
        validate_state(4, &result)?;
        Ok(result)
    }
}
fn rotate(angle: f64, q: [f64; 2]) -> [f64; 2] {
    let (s, c) = angle.sin_cos();
    [c * q[0] - s * q[1], s * q[0] + c * q[1]]
}
impl OdeModel for FrameModel {
    fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
    fn parameters(&self) -> &ParameterSet {
        &self.parameters
    }
    fn mechanical_system(&self) -> Option<MechanicalSystem> {
        Some(MechanicalSystem {
            degrees_of_freedom: 2,
            velocity_independent: false,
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
        let result = vec![
            self.p("initial_x")?,
            self.p("initial_y")?,
            self.p("initial_velocity_x")?,
            self.p("initial_velocity_y")?,
        ];
        validate_state(4, &result)?;
        Ok(result)
    }
    fn derivative(&self, time_s: f64, state: &[f64], output: &mut [f64]) -> Result<()> {
        validate_time(time_s)?;
        validate_state(4, state)?;
        if output.len() != 4 {
            return Err(PhysicsError::DerivativeDimension {
                expected: 4,
                actual: output.len(),
            });
        }
        let a = self.acceleration(state)?;
        output.copy_from_slice(&[state[2], state[3], a[0], a[1]]);
        Ok(())
    }
    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<Observable>> {
        validate_time(time_s)?;
        validate_state(4, state)?;
        let a = self.acceleration(state)?;
        let m = self.p("mass")?;
        let w = self.omega()?;
        let mut result = Vec::new();
        for (prefix, values, dimension, unit) in [
            (
                "position",
                [state[0], state[1], 0.0],
                Dimension::LENGTH,
                "m",
            ),
            (
                "velocity",
                [state[2], state[3], 0.0],
                Dimension::velocity(),
                "m/s",
            ),
            (
                "acceleration",
                [a[0], a[1], 0.0],
                Dimension::acceleration(),
                "m/s^2",
            ),
            (
                "force",
                [m * a[0], m * a[1], 0.0],
                Dimension([1, 1, -2, 0, 0, 0, 0]),
                "N",
            ),
        ] {
            for (axis, value) in ["x", "y", "z"].iter().zip(values) {
                result.push(observable(
                    &format!("{prefix}_{axis}"),
                    &format!("Rotating-frame {prefix} {axis}"),
                    value,
                    dimension,
                    unit,
                ));
            }
        }
        let r2 = state[0] * state[0] + state[1] * state[1];
        let kinetic = 0.5 * m * (state[2] * state[2] + state[3] * state[3]);
        let potential = 0.5
            * m
            * if self.kind == FrameExperiment::Coriolis {
                -w * w * r2
            } else {
                self.restoring()? * r2
            };
        result.push(observable(
            "kinetic_energy",
            "Rotating-frame kinetic energy",
            kinetic,
            Dimension::energy(),
            "J",
        ));
        result.push(observable(
            "potential_energy",
            "Effective potential energy",
            potential,
            Dimension::energy(),
            "J",
        ));
        result.push(observable(
            "total_energy",
            "Rotating-frame energy",
            kinetic + potential,
            Dimension::energy(),
            "J",
        ));
        result.push(observable(
            "frame_rotation_rate",
            "Vertical frame rotation",
            w,
            Dimension::inverse_time(),
            "rad/s",
        ));
        if self.kind == FrameExperiment::Coriolis {
            let q = rotate(w * time_s, [state[0], state[1]]);
            let v = rotate(
                w * time_s,
                [state[2] - w * state[1], state[3] + w * state[0]],
            );
            for (axis, value) in ["x", "y"].iter().zip(q) {
                result.push(observable(
                    &format!("inertial_position_{axis}"),
                    &format!("Inertial position {axis}"),
                    value,
                    Dimension::LENGTH,
                    "m",
                ));
            }
            result.push(observable(
                "inertial_kinetic_energy",
                "Inertial kinetic energy",
                0.5 * m * (v[0] * v[0] + v[1] * v[1]),
                Dimension::energy(),
                "J",
            ));
        } else {
            result.push(observable(
                "precession_rate",
                "Signed slow-plane precession",
                -w,
                Dimension::inverse_time(),
                "rad/s",
            ));
        }
        let r = self.reference(time_s)?;
        for (id, value, dimension, unit) in [
            ("position_x", r[0], Dimension::LENGTH, "m"),
            ("position_y", r[1], Dimension::LENGTH, "m"),
            ("velocity_x", r[2], Dimension::velocity(), "m/s"),
            ("velocity_y", r[3], Dimension::velocity(), "m/s"),
        ] {
            result.push(observable(
                &format!("reference_{id}"),
                &format!("Exact linear-model {id}"),
                value,
                dimension,
                unit,
            ));
        }
        if let Some(index) = result.iter().position(|x| !x.value_si.is_finite()) {
            return Err(PhysicsError::NonFinite {
                context: "rotating-frame observation",
                index,
            });
        }
        Ok(result)
    }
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
fn metadata(kind: FrameExperiment) -> ModelMetadata {
    let mut parameters = vec![
        parameter("mass", "Mass", Dimension::MASS, "kg", 1.0, [0.001, 1e6]),
        parameter(
            "initial_x",
            "Initial local x",
            Dimension::LENGTH,
            "m",
            if kind == FrameExperiment::Coriolis {
                1.0
            } else {
                0.3
            },
            [-1e6, 1e6],
        ),
        parameter(
            "initial_y",
            "Initial local y",
            Dimension::LENGTH,
            "m",
            0.0,
            [-1e6, 1e6],
        ),
        parameter(
            "initial_velocity_x",
            "Initial local vx",
            Dimension::velocity(),
            "m/s",
            0.0,
            [-1e6, 1e6],
        ),
        parameter(
            "initial_velocity_y",
            "Initial local vy",
            Dimension::velocity(),
            "m/s",
            0.0,
            [-1e6, 1e6],
        ),
    ];
    if kind == FrameExperiment::Coriolis {
        parameters.push(parameter(
            "rotation_rate",
            "Platform angular rate",
            Dimension::inverse_time(),
            "rad/s",
            0.5,
            [-10.0, 10.0],
        ));
    } else {
        parameters.extend([
            parameter(
                "earth_rotation_rate",
                "Planet angular rate",
                Dimension::inverse_time(),
                "rad/s",
                7.292115e-5,
                [0.0, 1.0],
            ),
            parameter(
                "latitude",
                "Latitude (north positive)",
                Dimension::DIMENSIONLESS,
                "rad",
                std::f64::consts::FRAC_PI_4,
                [-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2],
            ),
            parameter(
                "length",
                "Pendulum length",
                Dimension::LENGTH,
                "m",
                10.0,
                [0.01, 1e6],
            ),
            parameter(
                "gravity",
                "Gravity magnitude",
                Dimension::acceleration(),
                "m/s^2",
                9.81,
                [0.001, 100.0],
            ),
        ]);
    }
    ModelMetadata {
        id:kind.id().into(),version:1,title:kind.title().into(),
        description: if kind==FrameExperiment::Coriolis {"Free particle viewed on a constant-rate rotating platform; exact inertial straight-line comparison."} else {"Local linear Foucault pendulum; latitude-dependent clockwise precession in the northern hemisphere."}.into(),
        assumptions:vec!["Simulated data; SI state [x,y,vx,vy], right-handed local x/y with +z normal.".into(),
            if kind==FrameExperiment::Coriolis {"No physical force; origin inertial, constant positive rate counterclockwise. Apparent Coriolis/centrifugal forces shown in the rotating frame."} else {"Small angle energy amplitude <=0.1 L, Omega_planet<=0.1 sqrt(g/L); vertical Coriolis retained, horizontal rotation/centrifugal/curvature neglected. Changing planet rate is an idealized simulation."}.into(),
            "RK4/explicit methods need step refinement; no exact numerical energy conservation guarantee.".into()],
        references:vec!["https://farside.ph.utexas.edu/teaching/336k/Newtonhtml/node72.html".into(),"https://en.wikipedia.org/wiki/Foucault_pendulum#Theory".into()],
        parameters,state:[("x",Dimension::LENGTH,"m"),("y",Dimension::LENGTH,"m"),("vx",Dimension::velocity(),"m/s"),("vy",Dimension::velocity(),"m/s")].into_iter().map(|(id,dimension,unit)|StateVariable{id:id.into(),label:id.into(),dimension,unit:unit.into()}).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_integrators::{Rk4, Stepper};
    fn evolved(model: &dyn OdeModel, dt: f64, n: usize) -> Vec<f64> {
        let mut state = model.initial_state().expect("initial");
        for i in 0..n {
            state = Rk4
                .advance(model, i as f64 * dt, &state, dt)
                .expect("step")
                .state;
        }
        state
    }
    fn value(model: &dyn OdeModel, time: f64, state: &[f64], id: &str) -> f64 {
        model
            .observe(time, state)
            .expect("observations")
            .iter()
            .find(|o| o.id == id)
            .expect("channel")
            .value_si
    }
    #[test]
    fn rotating_free_particle_matches_inertial_transform_and_fourth_order_refinement() {
        let model = FrameModel::new(FrameExperiment::Coriolis).expect("model");
        let exact = model.reference(4.0).expect("reference");
        let mut errors = vec![];
        for dt in [0.2, 0.1, 0.05] {
            let state = evolved(&model, dt, (4.0 / dt).round() as usize);
            errors.push(
                state
                    .iter()
                    .zip(exact)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f64::max),
            );
            let x = value(&model, 4.0, &state, "inertial_position_x");
            let y = value(&model, 4.0, &state, "inertial_position_y");
            assert!((x - 1.0).abs() < 1e-4 && (y - 2.0).abs() < 1e-4);
        }
        assert!(
            errors[0] / errors[1] > 14.0 && errors[1] / errors[2] > 14.0,
            "{errors:?}"
        );
    }
    #[test]
    fn foucault_hemispheres_equator_and_exact_reference() {
        let base = FrameModel::new(FrameExperiment::Foucault).expect("model");
        for latitude in [-0.8, 0.0, 0.8] {
            let mut p = base.parameters().clone();
            p.set_from_metadata(base.metadata(), "latitude", latitude)
                .expect("latitude");
            p.set_from_metadata(base.metadata(), "earth_rotation_rate", 0.05)
                .expect("rate");
            let model = base.with_parameters(p).expect("domain");
            let state = evolved(&*model, 0.01, 1000);
            let rate = value(&*model, 10.0, &state, "precession_rate");
            assert!((rate + 0.05 * latitude.sin()).abs() < 1e-15);
            for (i, id) in ["position_x", "position_y", "velocity_x", "velocity_y"]
                .iter()
                .enumerate()
            {
                assert!(
                    (state[i] - value(&*model, 10.0, &state, &format!("reference_{id}"))).abs()
                        < 1e-9
                );
            }
            let e0 = value(
                &*model,
                0.0,
                &model.initial_state().expect("initial"),
                "total_energy",
            );
            assert!((value(&*model, 10.0, &state, "total_energy") - e0).abs() < 1e-10);
        }
    }
    #[test]
    fn boundaries_reject_nonfinite_mismatched_and_nonlocal_inputs() {
        for kind in FrameExperiment::ALL {
            let model = FrameModel::new(kind).expect("model");
            assert!(
                !model
                    .mechanical_system()
                    .expect("mechanical")
                    .velocity_independent
            );
            assert!(model.derivative(0.0, &[0.0; 3], &mut [0.0; 4]).is_err());
            assert!(model.derivative(0.0, &[0.0; 4], &mut [0.0; 3]).is_err());
            assert!(model.observe(f64::INFINITY, &[0.0; 4]).is_err());
            assert!(model.observe(0.0, &[f64::NAN; 4]).is_err());
            assert!(model.observe(0.0, &[f64::MAX; 4]).is_err());
        }
        let model = FrameModel::new(FrameExperiment::Foucault).expect("model");
        let mut equatorial = model.parameters().clone();
        equatorial
            .set_from_metadata(model.metadata(), "latitude", 0.0)
            .expect("latitude");
        equatorial
            .set_from_metadata(model.metadata(), "earth_rotation_rate", 1.0)
            .expect("rate");
        assert!(model.with_parameters(equatorial).is_err());
        let mut p = model.parameters().clone();
        p.set_from_metadata(model.metadata(), "initial_x", 2.0)
            .expect("metadata range");
        assert!(model.with_parameters(p).is_err());
    }
}
