//! Closed, built-in experiment templates. Presets author SI inputs; they never
//! evaluate equations. Values and run limits follow docs/experiments/oscillator.md.

use physica_classical::{
    MechanicsExperiment, MechanicsModel, OscillatorModel, OscillatorParameters, PendulumModel,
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
}

impl Experiment {
    pub const ALL: [Self; 12] = [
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
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Pendulum => "pendulum",
            Self::Harmonic => "harmonic",
            Self::Damped => "damped",
            Self::Driven => "driven",
            Self::Mechanics(kind) => kind.id(),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Pendulum => "Nonlinear simple pendulum",
            Self::Harmonic => "Harmonic oscillator",
            Self::Damped => "Damped oscillator",
            Self::Driven => "Driven oscillator",
            Self::Mechanics(kind) => kind.title(),
        }
    }

    pub fn project(self) -> Result<PhysicaProject> {
        let (model, id, dt_s, max_steps): (Box<dyn OdeModel>, _, _, _) = match self {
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
        .chain(MechanicsExperiment::ALL.into_iter().map(|kind| kind.id()))
        .map(|id| model_for(id, 1).map(|model| model.metadata().clone()))
        .collect()
}
