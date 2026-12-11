use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Dimension, PhysicsError, Result};

/// A validated SI-canonical parameter set. Dimensions and display units are
/// supplied by model metadata and are checked before values enter a model.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ParameterSet(BTreeMap<String, ParameterValue>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterValue {
    pub value_si: f64,
    pub dimension: Dimension,
    pub unit: String,
}

impl ParameterSet {
    pub fn from_metadata(
        metadata: &ModelMetadata,
        values: impl IntoIterator<Item = (String, f64)>,
    ) -> Result<Self> {
        let mut set = Self::default();
        for (key, value_si) in values {
            let spec = metadata
                .parameters
                .iter()
                .find(|spec| spec.id == key)
                .ok_or_else(|| PhysicsError::UnknownParameter(key.clone()))?;
            set.0.insert(
                key,
                ParameterValue {
                    value_si,
                    dimension: spec.dimension,
                    unit: spec.unit.clone(),
                },
            );
        }
        metadata.validate_parameters(&set)?;
        Ok(set)
    }

    pub fn get(&self, key: &str) -> Option<f64> {
        self.0.get(key).map(|value| value.value_si)
    }

    pub fn get_typed(&self, key: &str) -> Option<&ParameterValue> {
        self.0.get(key)
    }

    pub fn set_from_metadata(
        &mut self,
        metadata: &ModelMetadata,
        key: &str,
        value_si: f64,
    ) -> Result<()> {
        let spec = metadata
            .parameters
            .iter()
            .find(|spec| spec.id == key)
            .ok_or_else(|| PhysicsError::UnknownParameter(key.to_owned()))?;
        let mut candidate = self.clone();
        candidate.0.insert(
            key.to_owned(),
            ParameterValue {
                value_si,
                dimension: spec.dimension,
                unit: spec.unit.clone(),
            },
        );
        metadata.validate_parameters(&candidate)?;
        *self = candidate;
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &ParameterValue)> + '_ {
        self.0.iter().map(|(key, value)| (key.as_str(), value))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelParameter {
    pub id: String,
    pub label: String,
    pub description: String,
    pub dimension: Dimension,
    /// Canonical SI unit used in storage; e.g. `m`, `kg`, `m/s^2`, or `rad`.
    pub unit: String,
    pub default_si: f64,
    pub min_si: Option<f64>,
    pub max_si: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateVariable {
    pub id: String,
    pub label: String,
    pub dimension: Dimension,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelMetadata {
    pub id: String,
    pub version: u32,
    pub title: String,
    pub description: String,
    pub assumptions: Vec<String>,
    pub references: Vec<String>,
    pub parameters: Vec<ModelParameter>,
    pub state: Vec<StateVariable>,
}

impl ModelMetadata {
    pub fn validate_parameters(&self, parameters: &ParameterSet) -> Result<()> {
        for (key, _) in parameters.iter() {
            if !self.parameters.iter().any(|spec| spec.id == key) {
                return Err(PhysicsError::UnknownParameter(key.to_owned()));
            }
        }
        for spec in &self.parameters {
            let value =
                parameters
                    .get_typed(&spec.id)
                    .ok_or_else(|| PhysicsError::InvalidParameter {
                        key: spec.id.clone(),
                        reason: "required value is missing".to_owned(),
                    })?;
            if !value.value_si.is_finite() {
                return Err(PhysicsError::InvalidParameter {
                    key: spec.id.clone(),
                    reason: "value must be finite".to_owned(),
                });
            }
            if value.dimension != spec.dimension || value.unit != spec.unit {
                return Err(PhysicsError::InvalidParameter {
                    key: spec.id.clone(),
                    reason: format!(
                        "dimension/unit mismatch: expected {} {:?}, received {} {:?}",
                        spec.unit, spec.dimension, value.unit, value.dimension
                    ),
                });
            }
            if spec.min_si.is_some_and(|min| value.value_si < min) {
                return Err(PhysicsError::InvalidParameter {
                    key: spec.id.clone(),
                    reason: format!("value {} is below the minimum", value.value_si),
                });
            }
            if spec.max_si.is_some_and(|max| value.value_si > max) {
                return Err(PhysicsError::InvalidParameter {
                    key: spec.id.clone(),
                    reason: format!("value {} is above the maximum", value.value_si),
                });
            }
        }
        Ok(())
    }

    pub fn default_parameters(&self) -> ParameterSet {
        ParameterSet(
            self.parameters
                .iter()
                .map(|spec| {
                    (
                        spec.id.clone(),
                        ParameterValue {
                            value_si: spec.default_si,
                            dimension: spec.dimension,
                            unit: spec.unit.clone(),
                        },
                    )
                })
                .collect(),
        )
    }
}

/// Explicit capability for second-order mechanical systems with synchronized
/// SI state `[q_0, ..., q_(n-1), v_0, ..., v_(n-1)]` and `dq_i/dt = v_i`.
///
/// A model opts in only when that layout and equation hold for its complete
/// state. Coordinates may be angular or translational, as their metadata states.
/// `velocity_independent` asserts that every acceleration depends only on
/// coordinates and time, permitting position-based Verlet/leapfrog methods.
/// It does not assert Hamiltonian structure, conservativity, or symplecticity.
/// In particular, standard double-pendulum angle coordinates do not satisfy
/// velocity independence; viscous damping and magnetic forces do not either.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MechanicalSystem {
    pub degrees_of_freedom: usize,
    pub velocity_independent: bool,
}

/// Object-safe interface for a continuous ordinary differential equation.
///
/// State components are stored in the SI-canonical units declared in
/// [`ModelMetadata::state`]. Models with PDE, impulsive contact, discrete or stochastic
/// evolution must use their own capability rather than pretending to be ODEs.
pub trait OdeModel: Send + Sync {
    fn metadata(&self) -> &ModelMetadata;
    fn parameters(&self) -> &ParameterSet;
    fn with_parameters(&self, parameters: ParameterSet) -> Result<Box<dyn OdeModel>>;
    fn initial_state(&self) -> Result<Vec<f64>>;
    fn derivative(&self, time_s: f64, state: &[f64], output: &mut [f64]) -> Result<()>;
    fn observe(&self, time_s: f64, state: &[f64]) -> Result<Vec<crate::Observable>>;

    /// Declare second-order layout and acceleration requirements explicitly.
    /// An even state-vector length alone never establishes this capability.
    fn mechanical_system(&self) -> Option<MechanicalSystem> {
        None
    }
}

pub fn validate_state(expected_len: usize, state: &[f64]) -> Result<()> {
    if state.len() != expected_len {
        return Err(PhysicsError::StateDimension {
            expected: expected_len,
            actual: state.len(),
        });
    }
    if let Some(index) = state.iter().position(|value| !value.is_finite()) {
        return Err(PhysicsError::NonFinite {
            context: "state",
            index,
        });
    }
    Ok(())
}

pub fn validate_time(time_s: f64) -> Result<()> {
    if !time_s.is_finite() {
        return Err(PhysicsError::InvalidTime(
            "time must be finite seconds".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ModelMetadata, ModelParameter, ParameterSet, StateVariable};
    use crate::Dimension;

    fn metadata() -> ModelMetadata {
        ModelMetadata {
            id: "test.units".into(),
            version: 1,
            title: "Unit validation".into(),
            description: "Parameter dimension test".into(),
            assumptions: Vec::new(),
            references: Vec::new(),
            parameters: vec![ModelParameter {
                id: "length".into(),
                label: "Length".into(),
                description: "Length in meters".into(),
                dimension: Dimension::LENGTH,
                unit: "m".into(),
                default_si: 1.0,
                min_si: Some(0.0),
                max_si: None,
            }],
            state: vec![StateVariable {
                id: "x".into(),
                label: "Position".into(),
                dimension: Dimension::LENGTH,
                unit: "m".into(),
            }],
        }
    }

    #[test]
    fn parameter_set_carries_explicit_unit_and_dimension() {
        let metadata = metadata();
        let parameters = metadata.default_parameters();
        metadata
            .validate_parameters(&parameters)
            .expect("valid defaults");
        let value = parameters.get_typed("length").expect("length value");
        assert_eq!(value.dimension, Dimension::LENGTH);
        assert_eq!(value.unit, "m");
    }

    #[test]
    fn dimension_mismatch_is_rejected() {
        let metadata = metadata();
        let mut parameters = metadata.default_parameters();
        parameters
            .0
            .get_mut("length")
            .expect("parameter exists")
            .dimension = Dimension::MASS;
        assert!(metadata.validate_parameters(&parameters).is_err());
    }

    #[test]
    fn invalid_parameter_update_is_transactional() {
        let metadata = metadata();
        let mut parameters = metadata.default_parameters();
        assert!(
            parameters
                .set_from_metadata(&metadata, "length", -1.0)
                .is_err()
        );
        assert_eq!(parameters.get("length"), Some(1.0));
        assert!(ParameterSet::from_metadata(&metadata, [("missing".into(), 1.0)]).is_err());
    }
}
