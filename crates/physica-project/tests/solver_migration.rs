use physica_classical::PendulumModel;
use physica_core::{DataProvenance, OdeModel, SolverConfig, SolverMethod};
use physica_project::{CURRENT_SCHEMA_VERSION, PhysicaProject, from_json, to_json};

fn project() -> (PendulumModel, PhysicaProject) {
    let model = PendulumModel::new(Default::default()).expect("model");
    let project = PhysicaProject {
        format: "physica".into(),
        schema_version: CURRENT_SCHEMA_VERSION,
        project_id: "solver-migration".into(),
        title: "Simulated migration".into(),
        description: String::new(),
        model_id: model.metadata().id.clone(),
        model_version: 1,
        parameters: model.parameters().clone(),
        solver: SolverConfig::default(),
        dt_s: 0.01,
        max_steps: Some(100),
        data_provenance: DataProvenance::Simulated,
    };
    (model, project)
}

#[test]
fn old_schema_migrates_to_explicit_rk4_and_new_schema_retains_tolerances() {
    let (model, mut project) = project();
    let mut old = serde_json::to_value(&project).expect("JSON");
    old["schema_version"] = serde_json::json!(1);
    old.as_object_mut().expect("object").remove("solver");
    let migrated =
        from_json(&serde_json::to_vec(&old).expect("bytes"), model.metadata()).expect("migration");
    assert_eq!(migrated.schema_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(migrated.solver, SolverConfig::default());
    project.solver = SolverConfig {
        method: SolverMethod::AdaptiveRk45,
        relative_tolerance: 0.7,
        absolute_tolerance: 1e-15,
        component_tolerances: Some(vec![1e-15, 1e-12]),
    };
    let bytes = to_json(&project, model.metadata()).expect("save");
    assert_eq!(from_json(&bytes, model.metadata()).expect("load"), project);
}

#[test]
fn duplicate_fields_and_invalid_solver_shapes_are_rejected() {
    let (model, project) = project();
    let encoded =
        String::from_utf8(to_json(&project, model.metadata()).expect("save")).expect("UTF8");
    let duplicate = encoded.replacen("\"dt_s\":", "\"dt_s\": 0.2, \"dt_s\":", 1);
    assert!(from_json(duplicate.as_bytes(), model.metadata()).is_err());
    for case in [0, 1, 2, 3] {
        let mut value = serde_json::to_value(&project).expect("JSON");
        match case {
            0 => {
                value.as_object_mut().expect("object").remove("solver");
            }
            1 => value["solver"]["relative_tolerance"] = serde_json::json!(0),
            2 => value["solver"]["component_tolerances"] = serde_json::json!([1e-5]),
            _ => value["schema_version"] = serde_json::json!(1),
        }
        assert!(
            from_json(
                &serde_json::to_vec(&value).expect("bytes"),
                model.metadata()
            )
            .is_err()
        );
    }
}
