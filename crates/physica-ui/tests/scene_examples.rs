use physica_core::*;
use physica_project::*;
use physica_runtime::*;

fn channel(sample: &ObservationSample, id: &str) -> f64 {
    sample
        .values
        .iter()
        .find(|v| v.id == id)
        .expect("channel")
        .value_si
}

#[test]
fn shipped_scene_documents_run_and_export_with_their_reference_solutions() {
    for (name, bytes) in [
        (
            "spring",
            include_bytes!("../../../examples/scenes/spring.physica").as_slice(),
        ),
        (
            "impact",
            include_bytes!("../../../examples/scenes/impact.physica").as_slice(),
        ),
    ] {
        let doc = document_from_json(bytes, &[]).expect("valid shipped document");
        assert_eq!(
            document_from_json(&document_to_json(&doc, &[]).expect("encode"), &[]).expect("reopen"),
            doc
        );
        let (ProjectContent::Scene2d(scene), DocumentRunSettings::Scene2d(settings)) =
            (doc.content, doc.run_settings)
        else {
            panic!("scene document")
        };
        let solver = SceneSolverSettings2d {
            substeps: settings.substeps,
            velocity_iterations: settings.velocity_iterations,
            position_iterations: settings.position_iterations,
            position_tolerance_m: settings.position_tolerance_m,
            velocity_tolerance_m_s: settings.velocity_tolerance_m_s,
            restitution_cutoff_m_s: settings.restitution_cutoff_m_s,
        };
        let mut run =
            SceneSession::new(scene.clone(), solver, doc.dt_s, doc.max_steps).expect("activate");
        for _ in 0..doc.max_steps.expect("finite horizon") {
            run.step_once().expect("step");
        }
        let snapshot = run.snapshot();
        if name == "impact" {
            assert!((channel(&snapshot.sample, "body.1.velocity_x") + 0.68).abs() < 1e-12);
            assert!((channel(&snapshot.sample, "body.2.velocity_x") - 0.12).abs() < 1e-12);
        } else {
            // m=2 kg, k=20 N/m, y_eq=-mg/k; release from y=vy=0.
            let omega = 10.0_f64.sqrt();
            let exact = -0.981 * (1.0 - (omega * snapshot.time_s).cos());
            assert!((channel(&snapshot.sample, "body.2.position_y") - exact).abs() < 0.006);
        }
        let recording = run.recorded_run();
        assert_eq!(
            recording.samples.len(),
            doc.max_steps.expect("limit") as usize + 1
        );
        let csv = scene_observations_csv(
            &scene,
            &settings,
            doc.dt_s,
            &recording.build_version,
            &recording.samples,
        )
        .expect("export");
        assert!(csv.starts_with(b"time_s,variable_id"));
    }
}
