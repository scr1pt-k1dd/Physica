use serde::{Deserialize, Serialize};

use crate::Dimension;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataProvenance {
    Simulated,
    Experimental,
    Imported,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observable {
    pub id: String,
    pub label: String,
    pub value_si: f64,
    pub dimension: Dimension,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservationSample {
    pub time_s: f64,
    pub values: Vec<Observable>,
    pub provenance: DataProvenance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunMetadata {
    pub model_id: String,
    pub model_version: u32,
    pub solver_id: String,
    pub solver_version: String,
    #[serde(default)]
    pub solver_config: crate::SolverConfig,
    pub dt_s: f64,
    pub build_version: String,
    pub provenance: DataProvenance,
}
