//! Closed, built-in experiment templates. Presets author SI inputs; they never
//! evaluate equations. Values and run limits follow docs/experiments/oscillator.md.

use physica_classical::{
    FrameExperiment, FrameModel, GravityExperiment, GravityModel, MechanicsExperiment,
    MechanicsModel, OscillatorModel, OscillatorParameters, PendulumModel, RotationExperiment,
    RotationModel,
};
use physica_core::{DataProvenance, ModelMetadata, OdeModel, PhysicsError, Result};
use physica_project::PhysicaProject;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Experiment {
    Pendulum,
    Harmonic,
    Damped,
    Driven,
    Mechanics(MechanicsExperiment),
    Frame(FrameExperiment),
    Rotation(RotationExperiment),
    Gravity(GravityExperiment),
}

impl Experiment {
    pub const ALL: [Self; 22] = [
        Self::Pendulum,
        Self::Harmonic,
        Self::Damped,
        Self::Driven,
        Self::Mechanics(MechanicsExperiment::Projectile),
        Self::Mechanics(MechanicsExperiment::LinearDrag),
        Self::Mechanics(MechanicsExperiment::QuadraticDrag),
        Self::Mechanics(MechanicsExperiment::InclinedPlane),
        Self::Mechanics(MechanicsExperiment::Atwood),
        Self::Mechanics(MechanicsExperiment::DoublePendulum),
        Self::Mechanics(MechanicsExperiment::CoupledOscillators),
        Self::Mechanics(MechanicsExperiment::ElasticCollision),
        Self::Gravity(GravityExperiment::Kepler),
        Self::Gravity(GravityExperiment::ThreeBody),
        Self::Gravity(GravityExperiment::Scattering),
        Self::Gravity(GravityExperiment::RestrictedThreeBody),
        Self::Rotation(RotationExperiment::RollingBody),
        Self::Rotation(RotationExperiment::TorsionPendulum),
        Self::Rotation(RotationExperiment::EulerTop),
        Self::Rotation(RotationExperiment::HeavyTop),
        Self::Frame(FrameExperiment::Coriolis),
        Self::Frame(FrameExperiment::Foucault),
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Pendulum => "pendulum",
            Self::Harmonic => "harmonic",
            Self::Damped => "damped",
            Self::Driven => "driven",
            Self::Mechanics(kind) => kind.id(),
            Self::Frame(kind) => kind.id(),
            Self::Gravity(kind) => kind.id(),
            Self::Rotation(kind) => kind.id(),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Pendulum => "Nonlinear simple pendulum",
            Self::Harmonic => "Harmonic oscillator",
            Self::Damped => "Damped oscillator",
            Self::Driven => "Driven oscillator",
            Self::Mechanics(kind) => kind.title(),
            Self::Frame(kind) => kind.title(),
            Self::Gravity(kind) => kind.title(),
            Self::Rotation(kind) => kind.title(),
        }
    }

    pub fn project(self) -> Result<PhysicaProject> {
        let (model, id, dt_s, max_steps): (Box<dyn OdeModel>, _, _, _) = match self {
            Self::Rotation(kind) => (
                Box::new(RotationModel::new(kind)?),
                kind.id(),
                match kind {
                    RotationExperiment::RollingBody | RotationExperiment::EulerTop => 0.002,
                    RotationExperiment::TorsionPendulum => 0.005,
                    RotationExperiment::HeavyTop => 0.002,
                },
                match kind {
                    RotationExperiment::RollingBody => 1500,
                    RotationExperiment::TorsionPendulum => 2000,
                    RotationExperiment::EulerTop => 5000,
                    RotationExperiment::HeavyTop => 5000,
                },
            ),
            Self::Gravity(kind) => (
                Box::new(GravityModel::new(kind)?),
                kind.id(),
                if kind == GravityExperiment::Scattering {
                    0.005
                } else {
                    0.01
                },
                match kind {
                    GravityExperiment::Kepler => 8000,
                    GravityExperiment::ThreeBody => 4000,
                    GravityExperiment::Scattering | GravityExperiment::RestrictedThreeBody => 6000,
                },
            ),
            Self::Frame(kind) => (
                Box::new(FrameModel::new(kind)?),
                kind.id(),
                if kind == FrameExperiment::Foucault {
                    0.02
                } else {
                    0.005
                },
                5000,
            ),
            Self::Mechanics(kind) => (
                Box::new(MechanicsModel::new(kind)?),
                kind.id(),
                if kind == MechanicsExperiment::ElasticCollision {
                    0.0005
                } else {
                    0.002
                },
                if kind == MechanicsExperiment::ElasticCollision {
                    4000
                } else {
                    5000
                },
            ),
            Self::Pendulum => (
                Box::new(PendulumModel::new(Default::default())?),
                "pendulum-workbench",
                0.01,
                20_000,
            ),
            Self::Harmonic | Self::Damped | Self::Driven => {
                let parameters = match self {
                    Self::Driven => OscillatorParameters {
                        damping_coefficient_n_s_m: 0.8,
                        drive_amplitude_n: 0.8,
                        drive_angular_frequency_rad_s: 4.0,
                        initial_position_m: 0.0,
                        ..Default::default()
                    },
                    Self::Damped => OscillatorParameters {
                        damping_coefficient_n_s_m: 0.8,
                        ..Default::default()
                    },
                    _ => OscillatorParameters::default(),
                };
                let id = match self {
                    Self::Harmonic => "oscillator.harmonic",
                    Self::Damped => "oscillator.damped",
                    _ => "oscillator.driven",
                };
                (
                    Box::new(OscillatorModel::new(parameters)?),
                    id,
                    0.005,
                    if self == Self::Driven { 4_000 } else { 2_000 },
                )
            }
        };
        Ok(PhysicaProject {
            format: "physica".into(),
            schema_version: physica_project::CURRENT_SCHEMA_VERSION,
            project_id: id.into(),
            title: self.title().into(),
            description: "Built-in experiment · simulated data".into(),
            model_id: model.metadata().id.clone(),
            model_version: model.metadata().version,
            parameters: model.parameters().clone(),
            solver: Default::default(),
            dt_s,
            max_steps: Some(max_steps),
            data_provenance: DataProvenance::Simulated,
        })
    }
}

pub(crate) fn model_for(id: &str, version: u32) -> Result<Box<dyn OdeModel>> {
    if version == 1 {
        if let Some(kind) = GravityExperiment::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
        {
            return Ok(Box::new(GravityModel::new(kind)?));
        }
        if let Some(kind) = RotationExperiment::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
        {
            return Ok(Box::new(RotationModel::new(kind)?));
        }
        if let Some(kind) = FrameExperiment::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
        {
            return Ok(Box::new(FrameModel::new(kind)?));
        }
        if let Some(kind) = MechanicsExperiment::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
        {
            return Ok(Box::new(MechanicsModel::new(kind)?));
        }
        match id {
            PendulumModel::ID => return Ok(Box::new(PendulumModel::new(Default::default())?)),
            OscillatorModel::ID => return Ok(Box::new(OscillatorModel::new(Default::default())?)),
            _ => {}
        }
    }
    Err(PhysicsError::Model(format!(
        "unsupported built-in model {id} v{version}"
    )))
}

pub(crate) fn supported_metadata() -> Result<Vec<ModelMetadata>> {
    [PendulumModel::ID, OscillatorModel::ID]
        .into_iter()
        .chain(GravityExperiment::ALL.into_iter().map(|kind| kind.id()))
        .chain(RotationExperiment::ALL.into_iter().map(|kind| kind.id()))
        .chain(FrameExperiment::ALL.into_iter().map(|kind| kind.id()))
        .chain(MechanicsExperiment::ALL.into_iter().map(|kind| kind.id()))
        .map(|id| model_for(id, 1).map(|model| model.metadata().clone()))
        .collect()
}
