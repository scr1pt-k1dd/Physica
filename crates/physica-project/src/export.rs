//! CSV export of retained scientific observations, never display previews.
use std::path::Path;

use physica_core::{ObservationSample, ParameterSet, PhysicsError, Result, RunMetadata};

/// Long-form CSV: metadata is repeated on each row to keep units, provenance,
/// model, solver and parameters attached when rows are copied into a report.
/// Values use Rust's round-tripping decimal formatter; no locale rounding.
/// Parameters must already have been validated against their model schema by
/// the caller (the runtime does this). This generic boundary additionally checks
/// finite values and bounded, nonempty identity/unit fields before serialization.
pub fn observations_csv(
    metadata: &RunMetadata,
    parameters: &ParameterSet,
    samples: &[ObservationSample],
) -> Result<Vec<u8>> {
    if !metadata.dt_s.is_finite() || metadata.dt_s <= 0.0 || samples.is_empty() {
        return Err(PhysicsError::Model(
            "CSV export requires samples and a positive finite timestep".into(),
        ));
    }
    if metadata.model_version == 0
        || [
            &metadata.model_id,
            &metadata.solver_id,
            &metadata.solver_version,
            &metadata.build_version,
        ]
        .iter()
        .any(|field| field.trim().is_empty() || field.len() > 512)
    {
        return Err(PhysicsError::Model(
            "CSV requires bounded, nonempty model/solver/build identity".into(),
        ));
    }
    if parameters.iter().count() > 256
        || parameters.iter().any(|(id, value)| {
            id.trim().is_empty()
                || id.len() > 128
                || value.unit.trim().is_empty()
                || value.unit.len() > 128
                || !value.value_si.is_finite()
        })
    {
        return Err(PhysicsError::Model(
            "CSV parameters require finite SI values and bounded, nonempty IDs/units".into(),
        ));
    }
    let parameters = serde_json::to_string(parameters)
        .map_err(|e| PhysicsError::Model(format!("cannot encode export parameters: {e}")))?;
    metadata.solver_config.validate(
        metadata
            .solver_config
            .component_tolerances
            .as_ref()
            .map_or(0, Vec::len),
    )?;
    let solver_config = serde_json::to_string(&metadata.solver_config).map_err(|error| {
        PhysicsError::Model(format!("cannot encode solver configuration: {error}"))
    })?;
    let mut output = String::from(
        "time_s,variable_id,value_si,unit,dimension,provenance,model_id,model_version,solver_id,solver_version,dt_s,build_version,parameters_json,solver_config_json\r\n",
    );
    let mut last_time = None;
    let mut schema = std::collections::BTreeMap::new();
    for sample in samples {
        if !sample.time_s.is_finite()
            || last_time.is_some_and(|t| sample.time_s <= t)
            || sample.provenance != metadata.provenance
        {
            return Err(PhysicsError::Model(
                "CSV samples require increasing finite times and consistent provenance".into(),
            ));
        }
        last_time = Some(sample.time_s);
        let mut ids = std::collections::BTreeSet::new();
        for value in &sample.values {
            if !value.value_si.is_finite()
                || value.id.is_empty()
                || value.id.len() > 512
                || value.unit.is_empty()
                || value.unit.len() > 128
                || !ids.insert(&value.id)
            {
                return Err(PhysicsError::Model(
                    "CSV observation is non-finite, ambiguous or missing metadata".into(),
                ));
            }
            let shape = (value.dimension, value.unit.as_str());
            if schema
                .insert(value.id.as_str(), shape)
                .is_some_and(|old| old != shape)
            {
                return Err(PhysicsError::Model(
                    "CSV variable units/dimensions changed during the run".into(),
                ));
            }
            let dimension = serde_json::to_string(&value.dimension)
                .map_err(|e| PhysicsError::Model(e.to_string()))?;
            let provenance = serde_json::to_string(&sample.provenance)
                .map_err(|e| PhysicsError::Model(e.to_string()))?;
            let fields = [
                sample.time_s.to_string(),
                value.id.clone(),
                value.value_si.to_string(),
                value.unit.clone(),
                dimension,
                provenance.trim_matches('"').into(),
                metadata.model_id.clone(),
                metadata.model_version.to_string(),
                metadata.solver_id.clone(),
                metadata.solver_version.clone(),
                metadata.dt_s.to_string(),
                metadata.build_version.clone(),
                parameters.clone(),
                solver_config.clone(),
            ];
            for (index, field) in fields.iter().enumerate() {
                if index != 0 {
                    output.push(',');
                }
                output.push('"');
                output.push_str(&field.replace('"', "\"\""));
                output.push('"');
            }
            output.push_str("\r\n");
            if output.len() > 256 * 1024 * 1024 {
                return Err(PhysicsError::Model(
                    "CSV exceeds the 256 MiB export limit".into(),
                ));
            }
        }
    }
    Ok(output.into_bytes())
}

pub fn save_observations_csv(
    path: &Path,
    metadata: &RunMetadata,
    parameters: &ParameterSet,
    samples: &[ObservationSample],
) -> Result<()> {
    let bytes = observations_csv(metadata, parameters, samples)?;
    crate::save_bytes_atomic(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_classical::PendulumModel;
    use physica_core::{DataProvenance, OdeModel};

    #[test]
    fn csv_preserves_precise_values_units_and_reproducibility_metadata() {
        let model = PendulumModel::new(Default::default()).expect("model");
        let metadata = RunMetadata {
            model_id: model.metadata().id.clone(),
            model_version: 1,
            solver_id: "rk4-fixed".into(),
            solver_config: Default::default(),
            solver_version: "1".into(),
            dt_s: 0.01,
            build_version: "test".into(),
            provenance: DataProvenance::Simulated,
        };
        let samples = vec![ObservationSample {
            time_s: 0.0,
            values: model.observe(0.0, &[0.5, 0.0]).expect("observables"),
            provenance: DataProvenance::Simulated,
        }];
        let bytes = observations_csv(&metadata, model.parameters(), &samples).expect("csv");
        let text = String::from_utf8(bytes).expect("utf8");
        assert_eq!(text.lines().count(), 7);
        assert!(text.contains("\"0\",\"angle\",\"0.5\",\"rad\""));
        assert!(text.contains("\"simulated\",\"classical.simple-pendulum\",\"1\",\"rk4-fixed\""));
        assert!(text.contains("\"\"value_si\"\""));
        let mut invalid = samples.clone();
        invalid[0].values[0].value_si = f64::NAN;
        assert!(observations_csv(&metadata, model.parameters(), &invalid).is_err());
        assert!(
            observations_csv(
                &metadata,
                model.parameters(),
                &[samples[0].clone(), samples[0].clone()]
            )
            .is_err()
        );
    }

    #[test]
    fn csv_rejects_nonfinite_parameters_and_missing_run_identity() {
        let model = PendulumModel::new(Default::default()).expect("model");
        let mut metadata = RunMetadata {
            model_id: model.metadata().id.clone(),
            model_version: 1,
            solver_id: "rk4-fixed".into(),
            solver_config: Default::default(),
            solver_version: "1".into(),
            dt_s: 0.01,
            build_version: "test".into(),
            provenance: DataProvenance::Simulated,
        };
        let samples = vec![ObservationSample {
            time_s: 0.0,
            values: model.observe(0.0, &[0.5, 0.0]).expect("values"),
            provenance: DataProvenance::Simulated,
        }];
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut schema = model.metadata().clone();
            schema.parameters[0].default_si = invalid;
            assert!(observations_csv(&metadata, &schema.default_parameters(), &samples).is_err());
        }
        for field in ["model", "solver", "solver_version", "build"] {
            let mut invalid = metadata.clone();
            match field {
                "model" => invalid.model_id.clear(),
                "solver" => invalid.solver_id.clear(),
                "solver_version" => invalid.solver_version.clear(),
                _ => invalid.build_version.clear(),
            }
            assert!(observations_csv(&invalid, model.parameters(), &samples).is_err());
        }
        metadata.model_id = "x".repeat(513);
        assert!(observations_csv(&metadata, model.parameters(), &samples).is_err());
    }
}
