use physica_classical::PendulumModel;
use physica_core::{
    Anchor2d, AppliedForce2d, DataProvenance, EntityId, Link2d, LinkKind2d, OdeModel, Scene2d,
    SolverConfig,
};
use physica_project::{
    CURRENT_DOCUMENT_SCHEMA_VERSION, CURRENT_SCHEMA_VERSION, DocumentRunSettings, PhysicaDocument,
    PhysicaProject, ProjectContent, SceneRunSettings, document_from_json, document_to_json,
    from_json, load_document, save_document_atomic, to_json,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

fn scene_document() -> PhysicaDocument {
    let mut scene = Scene2d::demo();
    for (id, kind) in [
        (4, LinkKind2d::Rod { length_m: 1.0 }),
        (
            5,
            LinkKind2d::Thread {
                maximum_length_m: 1.4,
            },
        ),
        (6, LinkKind2d::Hinge),
    ] {
        scene.links.push(Link2d {
            id: EntityId(id),
            label: format!("Link {id}"),
            a: Anchor2d::World {
                position_m: [1.0, 2.0],
            },
            b: Anchor2d::Body {
                body: EntityId(2),
                local_position_m: [0.1, -0.1],
            },
            kind,
        });
    }
    scene.bodies[1].angle_rad = 0.3;
    scene.bodies[1].angular_velocity_rad_s = -0.4;
    scene.forces.push(AppliedForce2d {
        id: EntityId(7),
        label: "Force".into(),
        target: EntityId(2),
        local_application_point_m: [0.1, 0.2],
        force_n: [-1.2, 3.4],
    });
    PhysicaDocument {
        format: "physica".into(),
        schema_version: CURRENT_DOCUMENT_SCHEMA_VERSION,
        project_id: "scene-doc-test".into(),
        title: "Simulated authored scene".into(),
        description: "All link kinds; structural draft, not an active constraint solution".into(),
        content: ProjectContent::Scene2d(scene),
        run_settings: DocumentRunSettings::Scene2d(SceneRunSettings::default()),
        dt_s: 0.01,
        max_steps: Some(100),
        data_provenance: DataProvenance::Simulated,
    }
}
fn experiment() -> (PendulumModel, PhysicaProject) {
    let model = PendulumModel::new(Default::default()).expect("model");
    let project = PhysicaProject {
        format: "physica".into(),
        schema_version: CURRENT_SCHEMA_VERSION,
        project_id: "legacy".into(),
        title: "Simulated experiment".into(),
        description: "migration".into(),
        model_id: model.metadata().id.clone(),
        model_version: model.metadata().version,
        parameters: model.parameters().clone(),
        solver: SolverConfig {
            relative_tolerance: 0.7,
            absolute_tolerance: 1e-15,
            component_tolerances: Some(vec![1e-15, 2e-15]),
            ..Default::default()
        },
        dt_s: 0.003,
        max_steps: None,
        data_provenance: DataProvenance::Simulated,
    };
    (model, project)
}
fn value() -> Value {
    serde_json::from_slice(&document_to_json(&scene_document(), &[]).expect("encode"))
        .expect("JSON")
}
fn rejects(value: &Value) {
    assert!(
        document_from_json(&serde_json::to_vec(value).expect("bytes"), &[]).is_err(),
        "accepted malformed document: {value}"
    );
}
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "physica-scene-doc-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).expect("temp dir");
        Self(p)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_authored_entity_roundtrips_with_explicit_si_metadata() {
    let document = scene_document();
    let bytes = document_to_json(&document, &[]).expect("encode");
    assert_eq!(document_from_json(&bytes, &[]).expect("decode"), document);
    let v: Value = serde_json::from_slice(&bytes).expect("JSON");
    let s = &v["content"]["scene"];
    assert_eq!(s["bodies"][0]["mass"]["unit"], "kg");
    assert_eq!(
        s["bodies"][1]["kind"]["radius"]["dimension"],
        json!([1, 0, 0, 0, 0, 0, 0])
    );
    assert_eq!(s["bodies"][1]["angular_velocity"]["unit"], "rad/s");
    assert_eq!(
        s["forces"][0]["force"]["dimension"],
        json!([1, 1, -2, 0, 0, 0, 0])
    );
    assert_eq!(s["links"][0]["kind"]["damping"]["unit"], "N*s/m");
    assert_eq!(s["contact"]["restitution"]["unit"], "1");
    assert_eq!(
        v["run_settings"]["settings"]["position_tolerance"]["unit"],
        "m"
    );
    assert!(
        from_json(
            &bytes,
            PendulumModel::new(Default::default())
                .expect("model")
                .metadata()
        )
        .unwrap_err()
        .to_string()
        .contains("generic document APIs")
    );
}
#[test]
fn legacy_experiment_migration_preserves_authored_values_and_wrappers() {
    let (model, project) = experiment();
    let models = [model.metadata().clone()];
    let bytes = to_json(&project, model.metadata()).expect("legacy encode");
    let migrated = document_from_json(&bytes, &models).expect("schema2");
    assert_eq!(
        migrated.clone().into_experiment().expect("experiment"),
        project
    );
    let encoded = document_to_json(&migrated, &models).expect("schema3");
    assert_eq!(
        from_json(&encoded, model.metadata()).expect("legacy wrapper loads schema3 experiment"),
        project
    );
    assert_eq!(
        document_from_json(&encoded, &models).expect("schema3"),
        migrated
    );
    let mut v: Value = serde_json::from_slice(&bytes).expect("JSON");
    v["schema_version"] = json!(1);
    v.as_object_mut().expect("object").remove("solver");
    let old = document_from_json(&serde_json::to_vec(&v).expect("bytes"), &models)
        .expect("schema1")
        .into_experiment()
        .expect("experiment");
    let mut expected = project;
    expected.solver = SolverConfig::default();
    assert_eq!(old, expected);
    assert!(document_from_json(&encoded, &[]).is_err());
    assert!(
        document_from_json(
            &encoded,
            &[model.metadata().clone(), model.metadata().clone()]
        )
        .is_err()
    );
}
#[test]
fn malformed_dimensions_units_domains_references_and_tags_reject() {
    for pointer in [
        "/content/scene/gravity",
        "/content/scene/bodies/0/mass",
        "/content/scene/bodies/0/position",
        "/content/scene/bodies/0/velocity",
        "/content/scene/bodies/0/angle",
        "/content/scene/bodies/1/kind/radius",
        "/content/scene/bodies/1/angular_velocity",
        "/content/scene/links/0/kind/stiffness",
        "/content/scene/links/0/kind/damping",
        "/content/scene/links/1/kind/length",
        "/content/scene/links/2/kind/maximum_length",
        "/content/scene/links/1/a/position",
        "/content/scene/forces/0/force",
        "/content/scene/forces/0/local_application_point",
        "/content/scene/contact/friction",
        "/run_settings/settings/position_tolerance",
        "/run_settings/settings/velocity_tolerance",
        "/run_settings/settings/restitution_cutoff",
    ] {
        let mut v = value();
        v.pointer_mut(pointer).expect("quantity")["unit"] = json!("cm");
        rejects(&v);
        let mut v = value();
        v.pointer_mut(pointer).expect("quantity")["dimension"] = json!([9, 9, 9, 9, 9, 9, 9]);
        rejects(&v);
    }
    for (pointer, replacement) in [
        ("/schema_version", json!(4)),
        ("/content/kind", json!("unknown")),
        ("/run_settings/kind", json!("ode")),
        ("/content/scene/bodies/0/id", json!(0)),
        ("/content/scene/bodies/1/id", json!(1)),
        ("/content/scene/forces/0/target", json!(99)),
        ("/content/scene/bodies/1/mass/value_si", json!(0)),
        ("/content/scene/contact/restitution/value_si", json!(1.1)),
        ("/content/scene/contact/friction/value_si", json!(-0.1)),
        ("/run_settings/settings/substeps", json!(0)),
        ("/run_settings/settings/substeps", json!(1025)),
        ("/run_settings/settings/velocity_iterations", json!(257)),
        ("/run_settings/settings/position_iterations", json!(0)),
        ("/run_settings/settings/solver_version", json!(2)),
        (
            "/run_settings/settings/restitution_cutoff/value_si",
            json!(-1),
        ),
        ("/dt_s", json!(0)),
        ("/max_steps", json!(0)),
        ("/data_provenance", json!("experimental")),
    ] {
        let mut v = value();
        *v.pointer_mut(pointer).expect("field") = replacement;
        rejects(&v);
    }
    let mut v = value();
    v["content"]["scene"]["bodies"][0]["unexpected"] = json!(1);
    rejects(&v);
    let mut v = value();
    v["content"]["extra"] = json!(1);
    rejects(&v);
    let mut v = value();
    v["run_settings"]["settings"]["position_tolerance"]["extra"] = json!(1);
    rejects(&v);
    let mut v = value();
    v["unexpected"] = json!(1);
    rejects(&v);
    let mut v = value();
    v["content"]["scene"]["bodies"][0]["kind"]["extra"] = json!(1);
    rejects(&v);
    let mut v = value();
    v["content"]["scene"]["links"][3]["kind"]["extra"] = json!(1);
    rejects(&v);
    let mut v = value();
    let bodies = v["content"]["scene"]["bodies"]
        .as_array_mut()
        .expect("bodies");
    let body = bodies[0].clone();
    while bodies.len() <= Scene2d::MAX_BODIES {
        bodies.push(body.clone());
    }
    rejects(&v);
}
#[test]
fn duplicate_fields_reject_before_tag_or_map_buffering() {
    let text =
        String::from_utf8(document_to_json(&scene_document(), &[]).expect("encode")).expect("UTF8");
    for (needle, replacement) in [
        (
            "\"kind\": \"scene2d\"",
            "\"kind\": \"scene2d\", \"kind\": \"scene2d\"",
        ),
        ("\"mass\":", "\"mass\": {}, \"mass\":"),
        ("\"id\": 1", "\"id\": 1, \"id\": 1"),
        ("\"value_si\": 1.0", "\"value_si\": 1.0, \"value_si\": 1.0"),
        (
            "\"schema_version\": 3",
            "\"schema_version\": 3, \"schema_version\": 3",
        ),
    ] {
        assert!(text.contains(needle), "missing fixture {needle}");
        let duplicate = text.replacen(needle, replacement, 1);
        assert!(
            document_from_json(duplicate.as_bytes(), &[])
                .unwrap_err()
                .to_string()
                .contains("duplicate field")
        );
    }
    let (model, project) = experiment();
    let text =
        String::from_utf8(to_json(&project, model.metadata()).expect("encode")).expect("UTF8");
    let key = model.metadata().parameters[0].id.clone();
    let needle = format!("\"{key}\":");
    let duplicate = text.replacen(&needle, &format!("\"{key}\": {{}}, \"{key}\":"), 1);
    assert!(
        document_from_json(duplicate.as_bytes(), &[model.metadata().clone()])
            .unwrap_err()
            .to_string()
            .contains("duplicate field")
    );
    assert!(from_json(duplicate.as_bytes(), model.metadata()).is_err());
}
#[test]
fn size_and_nonfinite_boundary_rejection_preserves_destination() {
    let directory = Directory::new();
    let path = directory.0.join("scene.physica");
    let valid = scene_document();
    save_document_atomic(&path, &valid, &[]).expect("save");
    let original = fs::read(&path).expect("bytes");
    assert_eq!(load_document(&path, &[]).expect("load"), valid);
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut d = valid.clone();
        if let ProjectContent::Scene2d(scene) = &mut d.content {
            scene.bodies[1].mass_kg = number;
        }
        assert!(save_document_atomic(&path, &d, &[]).is_err());
        assert_eq!(fs::read(&path).expect("bytes"), original);
    }
    let mut d = valid.clone();
    d.run_settings = DocumentRunSettings::Ode(SolverConfig::default());
    assert!(save_document_atomic(&path, &d, &[]).is_err());
    assert_eq!(fs::read(&path).expect("bytes"), original);
    assert!(
        document_from_json(
            &vec![b' '; physica_project::MAX_PROJECT_BYTES as usize + 1],
            &[]
        )
        .is_err()
    );
    let oversized = directory.0.join("oversized.physica");
    fs::write(
        &oversized,
        vec![b' '; physica_project::MAX_PROJECT_BYTES as usize + 1],
    )
    .expect("oversize");
    assert!(load_document(&oversized, &[]).is_err());
    assert!(document_from_json(b"{\"schema_version\":3,\"dt_s\":1e999}", &[]).is_err());
}
