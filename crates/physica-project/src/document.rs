//! Schema-3 authoring documents and explicit experiment migration.
//!
//! These documents retain initial conditions, not evolved state or solver caches.
//! Scene validation is structural; successful loading does not assert physical
//! activation, constraint satisfaction or accepted numerical accuracy.
use std::{collections::BTreeSet, fmt, path::Path};

use physica_core::{
    DataProvenance, Dimension, ModelMetadata, ParameterSet, ParameterValue, Result, Scene2d,
    SolverConfig,
};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::Value;

use crate::{
    CURRENT_SCHEMA_VERSION, MAX_PROJECT_BYTES, PhysicaProject,
    scene::{SceneDto, invalid, read_scalar, scalar},
};

/// Generic authoring-document version; legacy experiment APIs remain schema 2.
pub const CURRENT_DOCUMENT_SCHEMA_VERSION: u32 = 3;

/// Initial authoring content. No mutable simulation state is retained here.
#[derive(Clone, Debug, PartialEq)]
pub enum ProjectContent {
    Experiment {
        model_id: String,
        model_version: u32,
        parameters: ParameterSet,
    },
    Scene2d(Scene2d),
}
/// Numerical settings whose variant must agree with the authored content.
#[derive(Clone, Debug, PartialEq)]
pub enum DocumentRunSettings {
    Ode(SolverConfig),
    Scene2d(SceneRunSettings),
}

/// Declared fixed-step scene controls. Runtime must separately validate physical
/// suitability and achieved residuals; these values do not guarantee accuracy.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneRunSettings {
    pub solver_id: String,
    pub solver_version: u32,
    pub substeps: u32,
    pub velocity_iterations: u32,
    pub position_iterations: u32,
    pub position_tolerance_m: f64,
    pub velocity_tolerance_m_s: f64,
    pub restitution_cutoff_m_s: f64,
}
impl Default for SceneRunSettings {
    fn default() -> Self {
        Self {
            solver_id: "scene-sequential-impulse".into(),
            solver_version: 1,
            substeps: 4,
            velocity_iterations: 32,
            position_iterations: 16,
            position_tolerance_m: 1e-6,
            velocity_tolerance_m_s: 1e-6,
            restitution_cutoff_m_s: 0.0,
        }
    }
}
impl SceneRunSettings {
    /// Validate bounded controls and finite canonical SI tolerance values.
    pub fn validate(&self) -> Result<()> {
        if self.solver_id != "scene-sequential-impulse" || self.solver_version != 1 {
            return Err(invalid("unsupported scene solver ID/version"));
        }
        if !(1..=1024).contains(&self.substeps)
            || !(1..=256).contains(&self.velocity_iterations)
            || !(1..=256).contains(&self.position_iterations)
        {
            return Err(invalid(
                "scene substeps must be 1..=1024 and iteration counts 1..=256",
            ));
        }
        if !self.position_tolerance_m.is_finite()
            || self.position_tolerance_m <= 0.0
            || !self.velocity_tolerance_m_s.is_finite()
            || self.velocity_tolerance_m_s <= 0.0
            || !self.restitution_cutoff_m_s.is_finite()
            || self.restitution_cutoff_m_s < 0.0
        {
            return Err(invalid(
                "scene tolerances must be finite/positive and restitution cutoff finite/nonnegative",
            ));
        }
        Ok(())
    }
}

/// Schema-3 initial authoring document; public values use canonical SI.
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicaDocument {
    pub format: String,
    pub schema_version: u32,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub content: ProjectContent,
    pub run_settings: DocumentRunSettings,
    /// Fixed macro output interval in canonical seconds, never wall-clock time.
    pub dt_s: f64,
    pub max_steps: Option<u64>,
    pub data_provenance: DataProvenance,
}
impl PhysicaDocument {
    /// Wrap an already decoded experiment without changing any initial values.
    /// Call [`Self::validate`] before use or encode through [`document_to_json`].
    pub fn from_experiment(project: PhysicaProject) -> Result<Self> {
        if project.format != "physica" || project.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(invalid(
                "experiment wrapping requires a decoded schema-2 project",
            ));
        }
        Ok(Self {
            format: project.format,
            schema_version: CURRENT_DOCUMENT_SCHEMA_VERSION,
            project_id: project.project_id,
            title: project.title,
            description: project.description,
            content: ProjectContent::Experiment {
                model_id: project.model_id,
                model_version: project.model_version,
                parameters: project.parameters,
            },
            run_settings: DocumentRunSettings::Ode(project.solver),
            dt_s: project.dt_s,
            max_steps: project.max_steps,
            data_provenance: project.data_provenance,
        })
    }
    /// Recover the legacy experiment wrapper. Scene content returns an actionable
    /// error; it is never reinterpreted as a built-in experiment.
    pub fn into_experiment(self) -> Result<PhysicaProject> {
        if self.format != "physica" || self.schema_version != CURRENT_DOCUMENT_SCHEMA_VERSION {
            return Err(invalid(
                "experiment conversion requires a schema-3 document",
            ));
        }
        match (self.content, self.run_settings) {
            (
                ProjectContent::Experiment {
                    model_id,
                    model_version,
                    parameters,
                },
                DocumentRunSettings::Ode(solver),
            ) => Ok(PhysicaProject {
                format: self.format,
                schema_version: CURRENT_SCHEMA_VERSION,
                project_id: self.project_id,
                title: self.title,
                description: self.description,
                model_id,
                model_version,
                parameters,
                solver,
                dt_s: self.dt_s,
                max_steps: self.max_steps,
                data_provenance: self.data_provenance,
            }),
            (ProjectContent::Scene2d(_), _) => Err(invalid(
                "scene content requires the generic document APIs; use document_from_json or load_document",
            )),
            _ => Err(invalid("content and run_settings tags do not match")),
        }
    }
    /// Validate metadata, content/settings agreement and bounded authored values.
    /// This performs no physical compilation, stepping or checkpoint restore.
    pub fn validate(&self, models: &[ModelMetadata]) -> Result<()> {
        if self.format != "physica" || self.schema_version != CURRENT_DOCUMENT_SCHEMA_VERSION {
            return Err(invalid("unsupported document format/schema version"));
        }
        if self.project_id.is_empty()
            || self.project_id.len() > 128
            || self.title.len() > 512
            || self.description.len() > 16384
        {
            return Err(invalid("project identity/title/description exceeds bounds"));
        }
        if !self.dt_s.is_finite() || self.dt_s <= 0.0 || self.max_steps == Some(0) {
            return Err(invalid(
                "dt_s must be finite positive seconds and max_steps positive when present",
            ));
        }
        if self.data_provenance != DataProvenance::Simulated {
            return Err(invalid("authoring documents create only simulated runs"));
        }
        match (&self.content, &self.run_settings) {
            (ProjectContent::Scene2d(scene), DocumentRunSettings::Scene2d(settings)) => {
                scene.validate()?;
                settings.validate()
            }
            (
                ProjectContent::Experiment {
                    model_id,
                    model_version,
                    ..
                },
                DocumentRunSettings::Ode(_),
            ) => {
                let mut matching = models
                    .iter()
                    .filter(|m| m.id == *model_id && m.version == *model_version);
                let model = matching.next().ok_or_else(|| {
                    invalid(format!(
                        "unsupported experiment {model_id} v{model_version}"
                    ))
                })?;
                if matching.next().is_some() {
                    return Err(invalid("ambiguous supported experiment metadata"));
                }
                self.clone().into_experiment()?.validate(model)
            }
            _ => Err(invalid("content and run_settings tags do not match")),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentDto {
    format: String,
    schema_version: u32,
    project_id: String,
    title: String,
    description: String,
    content: ContentDto,
    run_settings: SettingsDto,
    dt_s: f64,
    max_steps: Option<u64>,
    data_provenance: DataProvenance,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ContentDto {
    Experiment {
        model_id: String,
        model_version: u32,
        parameters: ParameterSet,
    },
    Scene2d {
        scene: SceneDto,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SettingsDto {
    Ode { solver: SolverConfig },
    Scene2d { settings: SceneSettingsDto },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneSettingsDto {
    solver_id: String,
    solver_version: u32,
    substeps: u32,
    velocity_iterations: u32,
    position_iterations: u32,
    position_tolerance: ParameterValue,
    velocity_tolerance: ParameterValue,
    restitution_cutoff: ParameterValue,
}
impl From<&SceneRunSettings> for SceneSettingsDto {
    fn from(s: &SceneRunSettings) -> Self {
        Self {
            solver_id: s.solver_id.clone(),
            solver_version: s.solver_version,
            substeps: s.substeps,
            velocity_iterations: s.velocity_iterations,
            position_iterations: s.position_iterations,
            position_tolerance: scalar(s.position_tolerance_m, Dimension::LENGTH, "m"),
            velocity_tolerance: scalar(s.velocity_tolerance_m_s, Dimension::velocity(), "m/s"),
            restitution_cutoff: scalar(s.restitution_cutoff_m_s, Dimension::velocity(), "m/s"),
        }
    }
}
impl SceneSettingsDto {
    fn domain(self) -> Result<SceneRunSettings> {
        Ok(SceneRunSettings {
            solver_id: self.solver_id,
            solver_version: self.solver_version,
            substeps: self.substeps,
            velocity_iterations: self.velocity_iterations,
            position_iterations: self.position_iterations,
            position_tolerance_m: read_scalar(
                self.position_tolerance,
                Dimension::LENGTH,
                "m",
                "position tolerance",
            )?,
            velocity_tolerance_m_s: read_scalar(
                self.velocity_tolerance,
                Dimension::velocity(),
                "m/s",
                "velocity tolerance",
            )?,
            restitution_cutoff_m_s: read_scalar(
                self.restitution_cutoff,
                Dimension::velocity(),
                "m/s",
                "restitution cutoff",
            )?,
        })
    }
}
impl From<&PhysicaDocument> for DocumentDto {
    fn from(d: &PhysicaDocument) -> Self {
        Self {
            format: d.format.clone(),
            schema_version: d.schema_version,
            project_id: d.project_id.clone(),
            title: d.title.clone(),
            description: d.description.clone(),
            content: match &d.content {
                ProjectContent::Experiment {
                    model_id,
                    model_version,
                    parameters,
                } => ContentDto::Experiment {
                    model_id: model_id.clone(),
                    model_version: *model_version,
                    parameters: parameters.clone(),
                },
                ProjectContent::Scene2d(scene) => ContentDto::Scene2d {
                    scene: scene.into(),
                },
            },
            run_settings: match &d.run_settings {
                DocumentRunSettings::Ode(solver) => SettingsDto::Ode {
                    solver: solver.clone(),
                },
                DocumentRunSettings::Scene2d(settings) => SettingsDto::Scene2d {
                    settings: settings.into(),
                },
            },
            dt_s: d.dt_s,
            max_steps: d.max_steps,
            data_provenance: d.data_provenance,
        }
    }
}
impl DocumentDto {
    fn domain(self) -> Result<PhysicaDocument> {
        Ok(PhysicaDocument {
            format: self.format,
            schema_version: self.schema_version,
            project_id: self.project_id,
            title: self.title,
            description: self.description,
            content: match self.content {
                ContentDto::Experiment {
                    model_id,
                    model_version,
                    parameters,
                } => ProjectContent::Experiment {
                    model_id,
                    model_version,
                    parameters,
                },
                ContentDto::Scene2d { scene } => ProjectContent::Scene2d(scene.domain()?),
            },
            run_settings: match self.run_settings {
                SettingsDto::Ode { solver } => DocumentRunSettings::Ode(solver),
                SettingsDto::Scene2d { settings } => {
                    DocumentRunSettings::Scene2d(settings.domain()?)
                }
            },
            dt_s: self.dt_s,
            max_steps: self.max_steps,
            data_provenance: self.data_provenance,
        })
    }
}

/// Decode strict schema 3 or migrate schema 1/2 experiments; no source is rewritten.
pub fn document_from_json(bytes: &[u8], models: &[ModelMetadata]) -> Result<PhysicaDocument> {
    let value = strict_json_value(bytes)?;
    let document = match value.get("schema_version").and_then(Value::as_u64) {
        Some(1 | 2) => PhysicaDocument::from_experiment(crate::decode_project(bytes)?)?,
        Some(3) => decode_v3(value)?,
        _ => return Err(invalid("unsupported document schema version")),
    };
    document.validate(models)?;
    Ok(document)
}
/// Encode validated authored state, retaining explicit SI metadata in schema 3.
pub fn document_to_json(document: &PhysicaDocument, models: &[ModelMetadata]) -> Result<Vec<u8>> {
    document.validate(models)?;
    let bytes = serde_json::to_vec_pretty(&DocumentDto::from(document))
        .map_err(|e| invalid(format!("cannot encode: {e}")))?;
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err(invalid("encoded document exceeds 8 MiB limit"));
    }
    Ok(bytes)
}
/// Load at most 8 MiB and validate an initial authoring document.
pub fn load_document(path: &Path, models: &[ModelMetadata]) -> Result<PhysicaDocument> {
    document_from_json(&crate::read_project(path)?, models)
}
/// Validate and atomically replace a document using the existing sibling-temp I/O.
/// Validation/encoding failure leaves destination bytes untouched. Crash durability
/// limits are identical to [`crate::save_atomic`].
pub fn save_document_atomic(
    path: &Path,
    document: &PhysicaDocument,
    models: &[ModelMetadata],
) -> Result<()> {
    crate::save_bytes_atomic(path, &document_to_json(document, models)?)
}
fn decode_v3(value: Value) -> Result<PhysicaDocument> {
    serde_json::from_value::<DocumentDto>(value)
        .map_err(|e| invalid(format!("invalid schema 3: {e}")))?
        .domain()
}
pub(crate) fn experiment_project_from_value(value: Value) -> Result<PhysicaProject> {
    decode_v3(value)?.into_experiment()
}

/// Reject duplicate object keys before serde's internally tagged enum/value
/// buffering can discard them. The normal JSON recursion guard remains enabled.
pub(crate) fn strict_json_value(bytes: &[u8]) -> Result<Value> {
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err(invalid("project file exceeds 8 MiB limit"));
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = StrictValue::deserialize(&mut deserializer)
        .map_err(|e| invalid(format!("invalid JSON: {e}")))?;
    deserializer
        .end()
        .map_err(|e| invalid(format!("invalid JSON suffix: {e}")))?;
    Ok(value.0)
}
struct StrictValue(Value);
impl<'de> Deserialize<'de> for StrictValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct StrictVisitor;
        impl<'de> Visitor<'de> for StrictVisitor {
            type Value = StrictValue;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON without duplicate object fields")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::Bool(v)))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::Number(v.into())))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::Number(v.into())))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> std::result::Result<Self::Value, E> {
                serde_json::Number::from_f64(v)
                    .map(|n| StrictValue(Value::Number(n)))
                    .ok_or_else(|| E::custom("nonfinite JSON number"))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::String(v.into())))
            }
            fn visit_string<E: de::Error>(self, v: String) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::String(v)))
            }
            fn visit_unit<E: de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::Null))
            }
            fn visit_none<E: de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(StrictValue(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut access: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = access.next_element::<StrictValue>()? {
                    values.push(value.0);
                }
                Ok(StrictValue(Value::Array(values)))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut access: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut names = BTreeSet::new();
                let mut values = serde_json::Map::new();
                while let Some(name) = access.next_key::<String>()? {
                    if !names.insert(name.clone()) {
                        return Err(de::Error::custom(format!("duplicate field `{name}`")));
                    }
                    let value = access.next_value::<StrictValue>()?;
                    values.insert(name, value.0);
                }
                Ok(StrictValue(Value::Object(values)))
            }
        }
        deserializer.deserialize_any(StrictVisitor)
    }
}
