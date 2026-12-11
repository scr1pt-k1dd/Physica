//! Long-form simulated scene observations with authored SI definition and actual
//! dedicated solver settings attached; no ODE solver metadata is fabricated.
use crate::{DocumentRunSettings, PhysicaDocument, ProjectContent, SceneRunSettings};
use physica_core::{DataProvenance, Dimension, ObservationSample, PhysicsError, Result, Scene2d};
pub fn scene_observations_csv(
    scene: &Scene2d,
    settings: &SceneRunSettings,
    dt_s: f64,
    build_version: &str,
    samples: &[ObservationSample],
) -> Result<Vec<u8>> {
    let document = PhysicaDocument {
        format: "physica".into(),
        schema_version: 3,
        project_id: "scene-export".into(),
        title: "Simulated scene recording".into(),
        description: String::new(),
        content: ProjectContent::Scene2d(scene.clone()),
        run_settings: DocumentRunSettings::Scene2d(settings.clone()),
        dt_s,
        max_steps: None,
        data_provenance: DataProvenance::Simulated,
    };
    let authored = String::from_utf8(crate::document_to_json(&document, &[])?)
        .map_err(|e| PhysicsError::Model(e.to_string()))?;
    if samples.is_empty() || build_version.is_empty() || build_version.len() > 128 {
        return Err(PhysicsError::Model(
            "scene CSV needs samples and bounded build identity".into(),
        ));
    }
    let mut output = String::from(
        "time_s,variable_id,value_si,unit,dimension,provenance,solver_id,solver_version,dt_s,build_version,authoring_document_json\r\n",
    );
    let mut last = None;
    let mut schema = None;
    for sample in samples {
        if !sample.time_s.is_finite()
            || last.is_some_and(|t| sample.time_s <= t)
            || sample.provenance != DataProvenance::Simulated
            || sample.values.is_empty()
            || sample.values.len() > 256
        {
            return Err(PhysicsError::Model(
                "scene CSV needs finite increasing simulated samples".into(),
            ));
        }
        last = Some(sample.time_s);
        let shape: Vec<_> = sample
            .values
            .iter()
            .map(|v| (v.id.clone(), v.dimension, v.unit.clone()))
            .collect();
        let unique: std::collections::BTreeSet<_> = sample.values.iter().map(|v| &v.id).collect();
        if unique.len() != shape.len() || schema.as_ref().is_some_and(|s| *s != shape) {
            return Err(PhysicsError::Model(
                "scene CSV observation schema changed or duplicated".into(),
            ));
        }
        schema = Some(shape);
        for v in &sample.values {
            if !v.value_si.is_finite()
                || v.id.is_empty()
                || v.id.len() > 512
                || v.unit.is_empty()
                || v.unit.len() > 128
                || scene_channel_metadata(scene, &v.id) != Some((v.dimension, v.unit.as_str()))
            {
                return Err(PhysicsError::Model(
                    "scene CSV nonfinite or unlabelled value".into(),
                ));
            }
            let dimension = serde_json::to_string(&v.dimension)
                .map_err(|e| PhysicsError::Model(e.to_string()))?;
            let fields = [
                sample.time_s.to_string(),
                v.id.clone(),
                v.value_si.to_string(),
                v.unit.clone(),
                dimension,
                "simulated".into(),
                settings.solver_id.clone(),
                settings.solver_version.to_string(),
                dt_s.to_string(),
                build_version.into(),
                authored.clone(),
            ];
            for (i, s) in fields.iter().enumerate() {
                if i > 0 {
                    output.push(',');
                }
                output.push('"');
                output.push_str(&s.replace('"', "\"\""));
                output.push('"');
            }
            output.push_str("\r\n");
            if output.len() > 256 * 1024 * 1024 {
                return Err(PhysicsError::Model("scene CSV exceeds 256 MiB".into()));
            }
        }
    }
    Ok(output.into_bytes())
}
pub fn save_scene_observations_csv(
    path: &std::path::Path,
    scene: &Scene2d,
    settings: &SceneRunSettings,
    dt_s: f64,
    build_version: &str,
    samples: &[ObservationSample],
) -> Result<()> {
    crate::save_bytes_atomic(
        path,
        &scene_observations_csv(scene, settings, dt_s, build_version, samples)?,
    )
}

// Version-1 scene observation schema: domain IDs and canonical SI metadata only.
// This validates representation; physical values are supplied by the runtime.
fn scene_channel_metadata(scene: &Scene2d, id: &str) -> Option<(Dimension, &'static str)> {
    let quantity = if let Some(tail) = id.strip_prefix("body.") {
        let (id, quantity) = tail.split_once('.')?;
        let identity = id.parse::<u64>().ok()?;
        if id != identity.to_string() || !scene.bodies.iter().any(|body| body.id.0 == identity) {
            return None;
        }
        quantity
    } else if let Some(tail) = id.strip_prefix("link.") {
        let (id, quantity) = tail.split_once('.')?;
        let identity = id.parse::<u64>().ok()?;
        return (id == identity.to_string()
            && quantity == "residual"
            && scene.links.iter().any(|link| link.id.0 == identity))
        .then_some((Dimension::LENGTH, "m"));
    } else {
        match id {
            "kinetic_energy" | "potential_energy" | "total_energy" => {
                return Some((Dimension::energy(), "J"));
            }
            "momentum_x" | "momentum_y" => {
                return Some((Dimension([1, 1, -1, 0, 0, 0, 0]), "kg*m/s"));
            }
            "angular_momentum" => return Some((Dimension([2, 1, -1, 0, 0, 0, 0]), "kg*m^2/s")),
            "maximum_constraint_residual" | "maximum_penetration" => {
                return Some((Dimension::LENGTH, "m"));
            }
            _ => return None,
        }
    };
    match quantity {
        "position_x" | "position_y" => Some((Dimension::LENGTH, "m")),
        "velocity_x" | "velocity_y" => Some((Dimension::velocity(), "m/s")),
        "angle" => Some((Dimension::DIMENSIONLESS, "rad")),
        "angular_velocity" => Some((Dimension::inverse_time(), "rad/s")),
        "continuous_force_x" | "continuous_force_y" => {
            Some((Dimension([1, 1, -2, 0, 0, 0, 0]), "N"))
        }
        "continuous_acceleration_x" | "continuous_acceleration_y" => {
            Some((Dimension::acceleration(), "m/s^2"))
        }
        "kinetic_energy" | "rotational_energy" => Some((Dimension::energy(), "J")),
        "momentum_x" | "momentum_y" => Some((Dimension([1, 1, -1, 0, 0, 0, 0]), "kg*m/s")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_core::Observable;

    #[test]
    fn csv_rejects_incompatible_scene_metadata_and_preserves_destination() {
        let scene = Scene2d::demo();
        let mut samples = vec![ObservationSample {
            time_s: 0.0,
            provenance: DataProvenance::Simulated,
            values: vec![Observable {
                id: "body.2.velocity_x".into(),
                label: "vx".into(),
                value_si: 1.0,
                dimension: Dimension::velocity(),
                unit: "m/s".into(),
            }],
        }];
        let settings = SceneRunSettings::default();
        assert!(scene_observations_csv(&scene, &settings, 0.01, "test", &samples).is_ok());
        let path = std::env::temp_dir().join(format!(
            "physica-scene-csv-boundary-{}.csv",
            std::process::id()
        ));
        std::fs::write(&path, b"accepted recording").expect("fixture");
        for (id, dimension, unit) in [
            ("body.2.velocity_x", Dimension::LENGTH, "m/s"),
            ("body.2.velocity_x", Dimension::velocity(), "cm/s"),
            ("body.999.velocity_x", Dimension::velocity(), "m/s"),
            ("body.2.angle", Dimension::inverse_time(), "rad"),
        ] {
            let v = &mut samples[0].values[0];
            v.id = id.into();
            v.dimension = dimension;
            v.unit = unit.into();
            assert!(
                save_scene_observations_csv(&path, &scene, &settings, 0.01, "test", &samples)
                    .is_err()
            );
            assert_eq!(
                std::fs::read(&path).expect("preserved"),
                b"accepted recording"
            );
        }
        std::fs::remove_file(path).expect("cleanup");
    }
}
