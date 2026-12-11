//! Human-readable, versioned project documents. These are not simulation checkpoints.
#![forbid(unsafe_code)]

mod document;
mod export;
mod scene_export;
mod si_unit;
pub use scene_export::{save_scene_observations_csv, scene_observations_csv};
mod scene;
pub use document::{
    CURRENT_DOCUMENT_SCHEMA_VERSION, DocumentRunSettings, PhysicaDocument, ProjectContent,
    SceneRunSettings, document_from_json, document_to_json, load_document, save_document_atomic,
};
pub use export::{
    observations_csv, observations_csv_compact, save_observations_csv,
    save_observations_csv_compact,
};

use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use physica_core::{DataProvenance, ModelMetadata, ParameterSet, PhysicsError, Result};
use serde::{Deserialize, Serialize};

pub const CURRENT_SCHEMA_VERSION: u32 = 2;
pub const MAX_PROJECT_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicaProject {
    pub format: String,
    pub schema_version: u32,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub model_id: String,
    pub model_version: u32,
    pub parameters: ParameterSet,
    #[serde(default)]
    pub solver: physica_core::SolverConfig,
    pub dt_s: f64,
    pub max_steps: Option<u64>,
    pub data_provenance: DataProvenance,
}

impl PhysicaProject {
    pub fn validate(&self, metadata: &ModelMetadata) -> Result<()> {
        if self.format != "physica" {
            return Err(PhysicsError::Model(
                "unsupported project format identifier".into(),
            ));
        }
        if self.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(PhysicsError::Model(format!(
                "unsupported project schema version {}",
                self.schema_version
            )));
        }
        if self.project_id.is_empty() || self.project_id.len() > 128 {
            return Err(PhysicsError::Model(
                "project ID must be 1..=128 characters".into(),
            ));
        }
        if self.title.len() > 512 || self.description.len() > 16_384 {
            return Err(PhysicsError::Model(
                "project title or description exceeds size limit".into(),
            ));
        }
        if self.model_id != metadata.id || self.model_version != metadata.version {
            return Err(PhysicsError::Model(format!(
                "project model {} v{} does not match available model {} v{}",
                self.model_id, self.model_version, metadata.id, metadata.version
            )));
        }
        if !self.dt_s.is_finite() || self.dt_s <= 0.0 {
            return Err(PhysicsError::InvalidTime(
                "project timestep must be finite and positive seconds".into(),
            ));
        }
        if self.max_steps == Some(0) {
            return Err(PhysicsError::Model(
                "maximum step count must be positive when present".into(),
            ));
        }
        if self.data_provenance != DataProvenance::Simulated {
            return Err(PhysicsError::Model(
                "the current project schema only creates simulated runs".into(),
            ));
        }
        self.solver.validate(metadata.state.len())?;
        metadata.validate_parameters(&self.parameters)
    }
}

pub fn from_json(bytes: &[u8], metadata: &ModelMetadata) -> Result<PhysicaProject> {
    let project = decode_project(bytes)?;
    project.validate(metadata)?;
    Ok(project)
}

/// Decode a project and validate it against an exact model ID/version match.
/// The caller supplies supported schemas; this crate never constructs models.
/// Size, schema, provenance and parameter checks are identical to [`from_json`].
pub fn from_json_supported(bytes: &[u8], models: &[ModelMetadata]) -> Result<PhysicaProject> {
    let project = decode_project(bytes)?;
    let mut matches = models
        .iter()
        .filter(|model| model.id == project.model_id && model.version == project.model_version);
    let metadata = matches.next().ok_or_else(|| {
        PhysicsError::Model(format!(
            "unsupported project model {} v{}",
            project.model_id, project.model_version
        ))
    })?;
    if matches.next().is_some() {
        return Err(PhysicsError::Model(format!(
            "ambiguous supported model schema {} v{}",
            project.model_id, project.model_version
        )));
    }
    project.validate(metadata)?;
    Ok(project)
}

fn decode_project(bytes: &[u8]) -> Result<PhysicaProject> {
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err(PhysicsError::Model(
            "project file exceeds 8 MiB limit".into(),
        ));
    }
    let value = document::strict_json_value(bytes)?;
    if value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        == Some(3)
    {
        return document::experiment_project_from_value(value);
    }
    // serde_json retains its default recursion guard. Never enable unbounded_depth
    // for project files supplied by users.
    // Decode the original bytes into the typed DTO first, retaining serde's
    // duplicate known-field detection at every typed boundary.
    let mut project: PhysicaProject = serde_json::from_slice(bytes)
        .map_err(|error| PhysicsError::Model(format!("invalid project JSON: {error}")))?;
    if project.schema_version == 1 {
        if value.get("solver").is_some() {
            return Err(PhysicsError::Model(
                "schema 1 does not define a solver field".into(),
            ));
        }
        project.schema_version = CURRENT_SCHEMA_VERSION;
        project.solver = Default::default();
    } else if project.schema_version == CURRENT_SCHEMA_VERSION && value.get("solver").is_none() {
        return Err(PhysicsError::Model(
            "schema 2 requires explicit solver settings".into(),
        ));
    }
    Ok(project)
}

pub fn to_json(project: &PhysicaProject, metadata: &ModelMetadata) -> Result<Vec<u8>> {
    project.validate(metadata)?;
    let bytes = serde_json::to_vec_pretty(project)
        .map_err(|error| PhysicsError::Model(format!("cannot encode project: {error}")))?;
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err(PhysicsError::Model(
            "encoded project exceeds 8 MiB limit".into(),
        ));
    }
    Ok(bytes)
}

/// Save by creating a temporary sibling and replacing the destination only
/// after the full encoded document has been written and synced, and the handle
/// closed. Concurrent saves use separate files; the last successful replacement
/// wins. Existing temporary files are never truncated or removed.
///
/// Replacement follows [`std::fs::rename`], which supports replacing files on
/// Windows as well as Unix. Filesystem/platform errors are returned without first
/// deleting the destination. Parent-directory syncing and crash durability are
/// not guaranteed by this API.
pub fn save_atomic(path: &Path, project: &PhysicaProject, metadata: &ModelMetadata) -> Result<()> {
    let bytes = to_json(project, metadata)?;
    save_bytes_atomic(path, &bytes)
}

/// Shared replacement mechanism for already validated project/export bytes.
/// Callers enforce their own format and size limits before entering this helper.
/// The replacement and durability limits are the same as [`save_atomic`].
pub(crate) fn save_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    save_bytes_with_sequence(path, bytes, &TEMP_SEQUENCE).map_err(|error| {
        PhysicsError::Model(format!("failed to save file {}: {error}", path.display()))
    })
}

fn create_temporary_sibling(path: &Path, sequence: &AtomicU64) -> io::Result<(PathBuf, fs::File)> {
    let file_name = path.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "destination has no filename")
    })?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    // PID reuse or abandoned files can cause collisions. Exclusive creation is
    // the ownership boundary; a colliding entry belongs to somebody else.
    for _ in 0..128 {
        let index = sequence.fetch_add(1, Ordering::Relaxed);
        // A fixed prefix also works for non-UTF-8 or very long destination names.
        let temporary = parent.join(format!(".physica.{}.{index}.tmp", std::process::id()));
        if temporary.file_name() == Some(file_name) {
            continue;
        }
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "cannot create a unique project temporary file after 128 attempts",
    ))
}

fn save_bytes_with_sequence(path: &Path, bytes: &[u8], sequence: &AtomicU64) -> io::Result<()> {
    let (temporary, mut file) = create_temporary_sibling(path, sequence)?;
    let write_result = (|| -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    // Close even on write/sync failure before renaming or removing on Windows.
    drop(file);
    if let Err(error) = write_result.and_then(|()| fs::rename(&temporary, path)) {
        // This path is owned only after create_new succeeded above. In
        // particular, never clean up a candidate whose creation failed.
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

/// Load and validate at most [`MAX_PROJECT_BYTES`] of project JSON. Reading one
/// extra byte detects oversized files without trusting a separate metadata read.
pub fn load(path: &Path, metadata: &ModelMetadata) -> Result<PhysicaProject> {
    from_json(&read_project(path)?, metadata)
}

/// Read at most 8 MiB and validate against one exact supported model schema.
/// See [`from_json_supported`]; this does not create or restore a running session.
pub fn load_supported(path: &Path, models: &[ModelMetadata]) -> Result<PhysicaProject> {
    from_json_supported(&read_project(path)?, models)
}

fn read_project(path: &Path) -> Result<Vec<u8>> {
    let file = fs::File::open(path).map_err(|error| {
        PhysicsError::Model(format!("cannot read project {}: {error}", path.display()))
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_PROJECT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            PhysicsError::Model(format!("cannot read project {}: {error}", path.display()))
        })?;
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err(PhysicsError::Model(
            "project file exceeds 8 MiB limit".into(),
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use crate::CURRENT_SCHEMA_VERSION;
    use std::{
        fs, io,
        path::{Path, PathBuf},
        sync::{Barrier, atomic::AtomicU64},
        thread,
    };

    use physica_classical::{OscillatorModel, PendulumModel};
    use physica_core::{DataProvenance, Dimension, OdeModel};
    use serde_json::{Value, json};

    use super::{
        MAX_PROJECT_BYTES, PhysicaProject, create_temporary_sibling, from_json,
        from_json_supported, load, load_supported, save_atomic, save_bytes_atomic,
        save_bytes_with_sequence, to_json,
    };

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static SEQUENCE: AtomicU64 = AtomicU64::new(0);
            loop {
                let index = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "physica-project-test-{}-{index}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("cannot create test directory: {error}"),
                }
            }
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn assert_only(&self, path: &Path) {
            let entries: Vec<_> = fs::read_dir(self.path())
                .expect("read test directory")
                .map(|entry| entry.expect("directory entry").path())
                .collect();
            assert_eq!(entries, [path.to_path_buf()]);
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            // Only remove the directory that this fixture exclusively created.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn encoded_value(project: &PhysicaProject) -> Value {
        serde_json::to_value(project).expect("fixture JSON")
    }

    fn candidate_path(directory: &Path, index: u64) -> PathBuf {
        directory.join(format!(".physica.{}.{index}.tmp", std::process::id()))
    }

    fn fixture() -> (PendulumModel, PhysicaProject) {
        let model = PendulumModel::new(Default::default()).expect("model");
        let project = PhysicaProject {
            format: "physica".into(),
            schema_version: CURRENT_SCHEMA_VERSION,
            project_id: "test-project".into(),
            title: "Pendulum test".into(),
            description: String::new(),
            model_id: model.metadata().id.clone(),
            model_version: model.metadata().version,
            parameters: model.parameters().clone(),
            solver: Default::default(),
            dt_s: 0.001,
            max_steps: Some(1000),
            data_provenance: DataProvenance::Simulated,
        };
        (model, project)
    }

    #[test]
    fn project_round_trips_through_json() {
        let (model, project) = fixture();
        let encoded = to_json(&project, model.metadata()).expect("encode");
        assert_eq!(
            from_json(&encoded, model.metadata()).expect("decode"),
            project
        );
    }

    #[test]
    fn supported_loader_dispatches_by_both_model_id_and_version() {
        let directory = TestDirectory::new();
        let (pendulum, mut project) = fixture();
        let oscillator = OscillatorModel::new(Default::default()).expect("oscillator");
        let models = [pendulum.metadata().clone(), oscillator.metadata().clone()];
        for model in [&pendulum as &dyn OdeModel, &oscillator] {
            project.model_id = model.metadata().id.clone();
            project.model_version = model.metadata().version;
            project.parameters = model.parameters().clone();
            project.max_steps = None;
            let bytes = to_json(&project, model.metadata()).expect("encode");
            assert_eq!(
                from_json_supported(&bytes, &models).expect("dispatch"),
                project
            );
            let path = directory.path().join("model.physica");
            save_atomic(&path, &project, model.metadata()).expect("write project");
            assert_eq!(
                load_supported(&path, &models).expect("file dispatch"),
                project
            );
            assert!(from_json_supported(&bytes, &[]).is_err());
            let mut unavailable_version = model.metadata().clone();
            unavailable_version.version += 1;
            assert!(from_json_supported(&bytes, &[unavailable_version]).is_err());
            assert!(
                from_json_supported(
                    &bytes,
                    &[model.metadata().clone(), model.metadata().clone()]
                )
                .is_err()
            );
        }
    }

    #[test]
    fn supported_dispatch_retains_strict_schema_provenance_and_parameter_validation() {
        let (pendulum, mut project) = fixture();
        let oscillator = OscillatorModel::new(Default::default()).expect("oscillator");
        project.model_id = oscillator.metadata().id.clone();
        project.model_version = 1;
        project.parameters = oscillator.parameters().clone();
        let models = [pendulum.metadata().clone(), oscillator.metadata().clone()];
        let valid = encoded_value(&project);
        for (field, value) in [
            ("schema_version", json!(CURRENT_SCHEMA_VERSION + 1)),
            ("format", json!("other")),
            ("data_provenance", json!("experimental")),
            ("model_id", json!("unsupported.model")),
            ("model_version", json!(2)),
            ("dt_s", json!(0)),
            ("max_steps", json!(0)),
            ("unknown", json!(true)),
        ] {
            let mut invalid = valid.clone();
            invalid[field] = value;
            assert!(
                from_json_supported(&serde_json::to_vec(&invalid).expect("JSON"), &models).is_err(),
                "accepted invalid {field}"
            );
        }
        for (field, value) in [
            ("value_si", json!(-1)),
            ("unit", json!("cm")),
            ("dimension", json!([0, 0, 1, 0, 0, 0, 0])),
            ("surprise", json!(true)),
        ] {
            let mut invalid = valid.clone();
            invalid["parameters"]["mass"][field] = value;
            assert!(
                from_json_supported(&serde_json::to_vec(&invalid).expect("JSON"), &models).is_err()
            );
        }
        let mut missing = valid.clone();
        missing["parameters"]
            .as_object_mut()
            .expect("parameters")
            .remove("initial_velocity");
        assert!(
            from_json_supported(&serde_json::to_vec(&missing).expect("JSON"), &models).is_err()
        );
        // A pendulum parameter set cannot be reinterpreted as an oscillator.
        let mut mismatched = valid;
        mismatched["parameters"] = serde_json::to_value(pendulum.parameters()).expect("parameters");
        assert!(
            from_json_supported(&serde_json::to_vec(&mismatched).expect("JSON"), &models).is_err()
        );
    }

    #[test]
    fn independently_written_schema_one_document_loads_with_si_parameters() {
        let (model, project) = fixture();
        // Handwritten input checks the external schema rather than letting the
        // serializer and deserializer agree on the same accidental encoding.
        let bytes = br#"{
            "format": "physica",
            "schema_version": 1,
            "project_id": "external-project",
            "title": "External simulated pendulum",
            "description": "Simulated data; not a runtime checkpoint",
            "model_id": "classical.simple-pendulum",
            "model_version": 1,
            "parameters": {
                "length": {"value_si": 1.0, "dimension": [1,0,0,0,0,0,0], "unit": "m"},
                "bob_mass": {"value_si": 1.0, "dimension": [0,1,0,0,0,0,0], "unit": "kg"},
                "gravity": {"value_si": 9.80665, "dimension": [1,0,-2,0,0,0,0], "unit": "m/s\u00b2"},
                "initial_angle": {"value_si": 0.5, "dimension": [0,0,0,0,0,0,0], "unit": "rad"}
            },
            "dt_s": 0.001,
            "max_steps": 1000,
            "data_provenance": "simulated"
        }"#;
        let loaded = from_json(bytes, model.metadata()).expect("external schema one document");
        assert_eq!(loaded.project_id, "external-project");
        assert_eq!(loaded.parameters, project.parameters);
        assert_eq!(loaded.dt_s, 0.001);
        assert_eq!(loaded.max_steps, Some(1000));
        assert_eq!(loaded.data_provenance, DataProvenance::Simulated);
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let (model, project) = fixture();
        let mut encoded = encoded_value(&project);
        encoded["surprise"] = json!(true);
        assert!(
            from_json(
                &serde_json::to_vec(&encoded).expect("JSON"),
                model.metadata()
            )
            .is_err()
        );
    }

    #[test]
    fn json_records_simulated_provenance_and_explicit_si_units() {
        let (model, project) = fixture();
        let encoded: Value =
            serde_json::from_slice(&to_json(&project, model.metadata()).expect("encode"))
                .expect("JSON");
        assert_eq!(encoded["data_provenance"], "simulated");
        assert_eq!(
            encoded["parameters"]["length"],
            json!({"value_si": 1.0, "dimension": [1, 0, 0, 0, 0, 0, 0], "unit": "m"})
        );
    }

    #[test]
    fn incompatible_schema_format_and_model_are_rejected() {
        let (model, project) = fixture();
        for (field, value) in [
            ("schema_version", json!(0)),
            ("schema_version", json!(CURRENT_SCHEMA_VERSION + 1)),
            ("format", json!("other")),
            ("model_id", json!("unknown.model")),
            ("model_version", json!(2)),
        ] {
            let mut encoded = encoded_value(&project);
            encoded[field] = value;
            assert!(
                from_json(
                    &serde_json::to_vec(&encoded).expect("JSON"),
                    model.metadata()
                )
                .is_err(),
                "accepted incompatible {field}"
            );
        }
    }

    #[test]
    fn provenance_must_be_present_and_simulated() {
        let (model, mut project) = fixture();
        for provenance in ["experimental", "imported", "unknown", ""] {
            let mut encoded = encoded_value(&project);
            encoded["data_provenance"] = json!(provenance);
            assert!(
                from_json(
                    &serde_json::to_vec(&encoded).expect("JSON"),
                    model.metadata()
                )
                .is_err()
            );
        }
        let mut encoded = encoded_value(&project);
        encoded
            .as_object_mut()
            .expect("object")
            .remove("data_provenance");
        assert!(
            from_json(
                &serde_json::to_vec(&encoded).expect("JSON"),
                model.metadata()
            )
            .is_err()
        );
        for provenance in [DataProvenance::Experimental, DataProvenance::Imported] {
            project.data_provenance = provenance;
            assert!(to_json(&project, model.metadata()).is_err());
        }
    }

    #[test]
    fn incompatible_or_missing_parameter_units_are_rejected() {
        let (model, project) = fixture();
        for invalid_length in [
            json!({"value_si": 1.0, "dimension": [0, 1, 0, 0, 0, 0, 0], "unit": "m"}),
            json!({"value_si": 1.0, "dimension": [1, 0, 0, 0, 0, 0, 0], "unit": "cm"}),
            json!({"value_si": 1.0, "unit": "m"}),
            json!({"value_si": 1.0, "dimension": [1, 0, 0, 0, 0, 0, 0]}),
            json!(1.0),
        ] {
            let mut encoded = encoded_value(&project);
            encoded["parameters"]["length"] = invalid_length;
            assert!(
                from_json(
                    &serde_json::to_vec(&encoded).expect("JSON"),
                    model.metadata()
                )
                .is_err()
            );
        }

        let mut encoded = encoded_value(&project);
        encoded["parameters"]["length"]["dimension"] = json!(Dimension::TIME);
        let invalid: PhysicaProject = serde_json::from_value(encoded).expect("structural JSON");
        assert!(to_json(&invalid, model.metadata()).is_err());
    }

    #[test]
    fn missing_unknown_and_out_of_domain_parameters_are_rejected() {
        let (model, project) = fixture();
        let mut missing = encoded_value(&project);
        missing["parameters"]
            .as_object_mut()
            .expect("parameters")
            .remove("length");
        let mut unknown = encoded_value(&project);
        unknown["parameters"]["extra"] = unknown["parameters"]["length"].clone();
        let mut nonpositive = encoded_value(&project);
        nonpositive["parameters"]["length"]["value_si"] = json!(0.0);
        for invalid in [missing, unknown, nonpositive] {
            assert!(
                from_json(
                    &serde_json::to_vec(&invalid).expect("JSON"),
                    model.metadata()
                )
                .is_err()
            );
        }
    }

    #[test]
    fn nonfinite_timestep_and_zero_step_limit_are_rejected() {
        let (model, mut project) = fixture();
        for dt_s in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            project.dt_s = dt_s;
            assert!(to_json(&project, model.metadata()).is_err());
        }
        project.dt_s = 0.001;
        project.max_steps = Some(0);
        assert!(to_json(&project, model.metadata()).is_err());
    }

    #[test]
    fn size_boundary_applies_to_json_and_file_loading() {
        let directory = TestDirectory::new();
        let path = directory.path().join("boundary.physica");
        let (model, project) = fixture();
        let mut bytes = to_json(&project, model.metadata()).expect("encode");
        // Trailing JSON whitespace makes both boundary documents otherwise valid.
        bytes.resize(MAX_PROJECT_BYTES as usize, b' ');
        assert_eq!(
            from_json(&bytes, model.metadata()).expect("at limit"),
            project
        );
        let models = [model.metadata().clone()];
        assert_eq!(
            from_json_supported(&bytes, &models).expect("supported at limit"),
            project
        );
        fs::write(&path, &bytes).expect("write boundary file");
        assert_eq!(
            load(&path, model.metadata()).expect("load at limit"),
            project
        );
        assert_eq!(
            load_supported(&path, &models).expect("supported file at limit"),
            project
        );
        bytes.push(b' ');
        assert!(from_json_supported(&bytes, &models).is_err());
        assert!(
            from_json(&bytes, model.metadata())
                .expect_err("over limit")
                .to_string()
                .contains("8 MiB")
        );
        fs::write(&path, &bytes).expect("write oversized file");
        assert!(load_supported(&path, &models).is_err());
        assert!(
            load(&path, model.metadata())
                .expect_err("load over limit")
                .to_string()
                .contains("8 MiB")
        );
        // The physical file can be much larger than the bounded read.
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open file")
            .set_len(MAX_PROJECT_BYTES * 4)
            .expect("extend file");
        assert!(
            load(&path, model.metadata())
                .expect_err("large file")
                .to_string()
                .contains("8 MiB")
        );
    }

    #[test]
    fn save_overwrites_an_existing_project_twice_without_temporary_leftovers() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let (model, mut project) = fixture();
        save_atomic(&path, &project, model.metadata()).expect("initial save");
        for index in 1..=2 {
            project.title = format!("Replacement {index}");
            project.dt_s = 0.001 * f64::from(index + 1);
            save_atomic(&path, &project, model.metadata()).expect("replace existing project");
            assert_eq!(
                load(&path, model.metadata()).expect("load replacement"),
                project
            );
            directory.assert_only(&path);
        }
    }

    #[test]
    fn concurrent_saves_and_reads_observe_complete_documents() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let (model, initial) = fixture();
        let mut versions = vec![initial.clone()];
        for index in 1..=4 {
            let mut project = initial.clone();
            project.title = format!("Concurrent writer {index}");
            project.description = "simulated project data ".repeat(128 * index);
            project
                .parameters
                .set_from_metadata(model.metadata(), "length", index as f64)
                .expect("valid length");
            versions.push(project);
        }
        save_atomic(&path, &initial, model.metadata()).expect("initial save");
        let barrier = Barrier::new(versions.len());
        thread::scope(|scope| {
            let handles: Vec<_> = versions[1..]
                .iter()
                .map(|project| {
                    let path = &path;
                    let metadata = model.metadata();
                    let barrier = &barrier;
                    scope.spawn(move || -> physica_core::Result<()> {
                        barrier.wait();
                        for _ in 0..4 {
                            save_atomic(path, project, metadata)?;
                        }
                        Ok(())
                    })
                })
                .collect();
            barrier.wait();
            loop {
                let observed = load(&path, model.metadata()).expect("concurrent load");
                assert!(versions.contains(&observed), "read a mixed document");
                if handles.iter().all(|handle| handle.is_finished()) {
                    break;
                }
                thread::yield_now();
            }
            for handle in handles {
                handle
                    .join()
                    .expect("writer thread")
                    .expect("concurrent save");
            }
        });
        let final_project = load(&path, model.metadata()).expect("final document");
        assert!(versions[1..].contains(&final_project));
        directory.assert_only(&path);
    }

    #[test]
    fn preexisting_temporary_file_is_preserved_and_collision_is_retried() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let occupied = candidate_path(directory.path(), 0);
        fs::write(&occupied, b"belongs to another save").expect("foreign temporary file");
        let (model, project) = fixture();
        let bytes = to_json(&project, model.metadata()).expect("encode");
        save_bytes_with_sequence(&path, &bytes, &AtomicU64::new(0)).expect("retry collision");
        assert_eq!(
            fs::read(&occupied).expect("foreign temp remains"),
            b"belongs to another save"
        );
        assert_eq!(
            load(&path, model.metadata()).expect("saved document"),
            project
        );
        assert_eq!(
            fs::read_dir(directory.path()).expect("directory").count(),
            2
        );
    }

    #[test]
    fn public_save_preserves_legacy_temporary_file() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let legacy_temporary = directory.path().join(".project.physica.physica.tmp");
        fs::write(&legacy_temporary, b"preexisting legacy data").expect("legacy temp");
        let (model, project) = fixture();
        save_atomic(&path, &project, model.metadata()).expect("save with legacy temp");
        assert_eq!(
            fs::read(&legacy_temporary).expect("legacy temp remains"),
            b"preexisting legacy data"
        );
        assert_eq!(
            load(&path, model.metadata()).expect("saved project"),
            project
        );
        assert_eq!(
            fs::read_dir(directory.path()).expect("directory").count(),
            2
        );
    }

    #[test]
    fn destination_with_temporary_style_name_is_saved_using_a_distinct_sibling() {
        let directory = TestDirectory::new();
        let path = candidate_path(directory.path(), 0);
        let (temporary, file) =
            create_temporary_sibling(&path, &AtomicU64::new(0)).expect("create a distinct sibling");
        assert_ne!(temporary, path);
        assert!(
            !path.exists(),
            "destination must not be created before replacement"
        );
        drop(file);
        fs::remove_file(&temporary).expect("remove probe sibling");
        let (model, mut project) = fixture();
        let bytes = to_json(&project, model.metadata()).expect("encode");
        save_bytes_with_sequence(&path, &bytes, &AtomicU64::new(0))
            .expect("save temp-style destination");
        project.title = "Replacement with temp-style name".into();
        let bytes = to_json(&project, model.metadata()).expect("encode replacement");
        save_bytes_with_sequence(&path, &bytes, &AtomicU64::new(0))
            .expect("replace temp-style destination");
        assert_eq!(
            load(&path, model.metadata()).expect("saved project"),
            project
        );
        directory.assert_only(&path);
    }

    #[cfg(unix)]
    #[test]
    fn preexisting_temporary_symlink_and_its_target_are_preserved() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let target = directory.path().join("foreign-data");
        fs::write(&target, b"foreign target contents").expect("foreign target");
        let occupied = candidate_path(directory.path(), 0);
        std::os::unix::fs::symlink(&target, &occupied).expect("foreign temporary symlink");
        let (model, project) = fixture();
        let bytes = to_json(&project, model.metadata()).expect("encode");
        save_bytes_with_sequence(&path, &bytes, &AtomicU64::new(0)).expect("skip foreign symlink");
        assert_eq!(fs::read_link(&occupied).expect("symlink remains"), target);
        assert_eq!(
            fs::read(&target).expect("target remains"),
            b"foreign target contents"
        );
        assert_eq!(
            load(&path, model.metadata()).expect("saved project"),
            project
        );
        assert_eq!(
            fs::read_dir(directory.path()).expect("directory").count(),
            3
        );
    }

    #[test]
    fn exhausted_temp_collisions_preserve_every_foreign_file_and_original() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let (model, mut project) = fixture();
        let original = to_json(&project, model.metadata()).expect("encode original");
        fs::write(&path, &original).expect("original document");
        for index in 0..128 {
            fs::write(candidate_path(directory.path(), index), index.to_string())
                .expect("foreign temporary file");
        }
        project.title = "Must not replace original".into();
        let replacement = to_json(&project, model.metadata()).expect("encode replacement");
        let error = save_bytes_with_sequence(&path, &replacement, &AtomicU64::new(0))
            .expect_err("all candidate names occupied");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).expect("original remains"), original);
        for index in 0..128 {
            assert_eq!(
                fs::read(candidate_path(directory.path(), index)).expect("foreign temp remains"),
                index.to_string().as_bytes()
            );
        }
        assert_eq!(
            fs::read_dir(directory.path()).expect("directory").count(),
            129
        );
    }

    #[test]
    fn failed_rename_cleans_only_the_created_temporary_file() {
        let directory = TestDirectory::new();
        let path = directory.path().join("destination-directory");
        fs::create_dir(&path).expect("existing destination directory");
        let original = path.join("original.physica");
        fs::write(&original, b"preserve directory contents").expect("original contents");
        let occupied = candidate_path(directory.path(), 0);
        fs::write(&occupied, b"foreign temporary file").expect("foreign temp");
        let (model, project) = fixture();
        let bytes = to_json(&project, model.metadata()).expect("encode");
        assert!(save_bytes_with_sequence(&path, &bytes, &AtomicU64::new(0)).is_err());
        assert_eq!(
            fs::read(&original).expect("original remains"),
            b"preserve directory contents"
        );
        assert_eq!(
            fs::read(&occupied).expect("foreign remains"),
            b"foreign temporary file"
        );
        assert_eq!(
            fs::read_dir(directory.path()).expect("directory").count(),
            2
        );
    }

    #[test]
    fn invalid_or_oversized_save_preserves_original_bytes() {
        let directory = TestDirectory::new();
        let path = directory.path().join("project.physica");
        let (model, mut project) = fixture();
        save_atomic(&path, &project, model.metadata()).expect("initial save");
        let original = fs::read(&path).expect("original bytes");
        project.dt_s = f64::NAN;
        assert!(save_atomic(&path, &project, model.metadata()).is_err());
        assert_eq!(fs::read(&path).expect("original remains"), original);

        project.dt_s = 0.001;
        let mut metadata = model.metadata().clone();
        metadata.id = "x".repeat(MAX_PROJECT_BYTES as usize);
        project.model_id = metadata.id.clone();
        project
            .validate(&metadata)
            .expect("valid but oversized DTO");
        assert!(
            to_json(&project, &metadata)
                .expect_err("oversized encoding")
                .to_string()
                .contains("8 MiB")
        );
        assert!(save_atomic(&path, &project, &metadata).is_err());
        assert_eq!(fs::read(&path).expect("original remains"), original);
        directory.assert_only(&path);
    }

    #[test]
    fn shared_byte_saver_leaves_format_and_size_limits_to_its_caller() {
        let directory = TestDirectory::new();
        let path = directory.path().join("observations.csv");
        let bytes = vec![b'x'; MAX_PROJECT_BYTES as usize + 1];
        save_bytes_atomic(&path, &bytes).expect("non-project bytes above project limit");
        assert_eq!(fs::read(&path).expect("saved bytes"), bytes);
        save_bytes_atomic(&path, b"time_s,angle_rad\n0,0.5\n").expect("replace arbitrary bytes");
        assert_eq!(
            fs::read(&path).expect("replacement bytes"),
            b"time_s,angle_rad\n0,0.5\n"
        );
        directory.assert_only(&path);
    }

    #[test]
    fn load_errors_identify_the_requested_path() {
        let directory = TestDirectory::new();
        let path = directory.path().join("missing.physica");
        let (model, _) = fixture();
        let error = load(&path, model.metadata()).expect_err("missing file");
        assert!(error.to_string().contains(&path.display().to_string()));
    }
}
