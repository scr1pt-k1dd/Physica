use physica_core::*;
use physica_runtime::*;
fn body(id: u64, x: f64) -> Body2d {
    Body2d {
        id: EntityId(id),
        label: format!("mass {id}"),
        kind: BodyKind2d::PointMass,
        motion: BodyMotion2d::Dynamic,
        mass_kg: 1.0,
        position_m: [x, 0.0],
        velocity_m_s: [0.0; 2],
        angle_rad: 0.0,
        angular_velocity_rad_s: 0.0,
    }
}
fn value(s: &ObservationSample, id: &str) -> f64 {
    s.values.iter().find(|v| v.id == id).unwrap().value_si
}
#[test]
fn actual_adapter_spring_refines_to_analytic_harmonic_motion() {
    let scene = Scene2d {
        bodies: vec![body(1, 1.0)],
        gravity_m_s2: [0.0; 2],
        links: vec![Link2d {
            id: EntityId(2),
            label: "spring".into(),
            a: Anchor2d::World {
                position_m: [0.0; 2],
            },
            b: Anchor2d::Body {
                body: EntityId(1),
                local_position_m: [0.0; 2],
            },
            kind: LinkKind2d::Spring {
                rest_length_m: 0.0,
                stiffness_n_m: 4.0,
                damping_n_s_m: 0.0,
            },
        }],
        ..Default::default()
    };
    let run = |dt: f64, n: u64| {
        let mut s = SceneSession::new(
            scene.clone(),
            SceneSolverSettings2d {
                substeps: 1,
                ..Default::default()
            },
            dt,
            Some(n),
        )
        .unwrap();
        for _ in 0..n {
            s.step_once().unwrap();
        }
        s.snapshot()
    };
    let coarse = run(0.01, 50);
    let fine = run(0.005, 100);
    let exact = 1.0_f64.cos();
    let a = (coarse.state.bodies[0].position_m[0] - exact).abs();
    let b = (fine.state.bodies[0].position_m[0] - exact).abs();
    assert!(a / b > 1.8 && a / b < 2.2, "{a} {b}");
    assert_eq!(fine.time_s, 0.5);
}
#[test]
fn actual_adapter_pendulum_has_bounded_constraint_and_finite_time_refinement() {
    let theta = 0.3_f64;
    let mut b = body(1, theta.sin());
    b.position_m[1] = -theta.cos();
    let scene = Scene2d {
        bodies: vec![b],
        links: vec![Link2d {
            id: EntityId(2),
            label: "rod".into(),
            a: Anchor2d::World {
                position_m: [0.0; 2],
            },
            b: Anchor2d::Body {
                body: EntityId(1),
                local_position_m: [0.0; 2],
            },
            kind: LinkKind2d::Rod { length_m: 1.0 },
        }],
        ..Default::default()
    };
    let run = |dt: f64, n: u64| {
        let mut s = SceneSession::new(
            scene.clone(),
            SceneSolverSettings2d {
                substeps: 1,
                position_tolerance_m: 1e-10,
                velocity_tolerance_m_s: 1e-10,
                ..Default::default()
            },
            dt,
            Some(n),
        )
        .unwrap();
        for _ in 0..n {
            s.step_once().unwrap();
        }
        let p = s.snapshot().state.bodies[0].position_m;
        assert!((p[0].hypot(p[1]) - 1.0).abs() < 1e-10);
        p[0].atan2(-p[1])
    };
    let a = run(0.01, 50);
    let b = run(0.005, 100);
    let c = run(0.0025, 200);
    assert!((a - b).abs() / (b - c).abs() > 1.7);
    // Independent smooth pendulum RK4 reference, finite horizon only.
    let mut q = theta;
    let mut w = 0.0;
    let h = 0.0001;
    for _ in 0..5000 {
        let k1q = w;
        let k1w = -9.81 * q.sin();
        let k2q = w + h * k1w / 2.0;
        let k2w = -9.81 * (q + h * k1q / 2.0).sin();
        let k3q = w + h * k2w / 2.0;
        let k3w = -9.81 * (q + h * k2q / 2.0).sin();
        let k4q = w + h * k3w;
        let k4w = -9.81 * (q + h * k3q).sin();
        q += h * (k1q + 2.0 * k2q + 2.0 * k3q + k4q) / 6.0;
        w += h * (k1w + 2.0 * k2w + 2.0 * k3w + k4w) / 6.0;
    }
    assert!((c - q).abs() < 0.002);
}
#[test]
fn actual_unequal_disk_contact_and_failed_activation_preserve_recording() {
    let mut a = body(1, -0.5);
    let mut b = body(2, 0.5);
    a.kind = BodyKind2d::UniformDisk { radius_m: 0.5 };
    b.kind = a.kind;
    a.mass_kg = 2.0;
    b.mass_kg = 3.0;
    a.velocity_m_s = [1.0, 0.0];
    b.velocity_m_s = [-1.0, 0.0];
    let scene = Scene2d {
        bodies: vec![a, b],
        gravity_m_s2: [0.0; 2],
        ..Default::default()
    };
    let mut s = SceneSession::new(scene.clone(), Default::default(), 0.001, Some(10)).unwrap();
    s.step_once().unwrap();
    let snap = s.snapshot();
    assert!((snap.state.bodies[0].velocity_m_s[0] + 1.4).abs() < 1e-10);
    assert!((snap.state.bodies[1].velocity_m_s[0] - 0.6).abs() < 1e-10);
    assert!((value(&snap.sample, "momentum_x") + 1.0).abs() < 1e-10);
    let before = s.recorded_run();
    let mut bad = scene;
    bad.bodies[0].mass_kg = f64::NAN;
    assert!(s.activate(bad, Default::default(), 0.001, None).is_err());
    assert_eq!(s.snapshot().state, snap.state);
    assert_eq!(s.recorded_run().samples, before.samples);
}
#[test]
fn failure_keeps_last_state_time_and_samples_and_worker_uses_commands() {
    let mut b = body(1, 0.0);
    b.velocity_m_s = [100.0, 0.0];
    let scene = Scene2d {
        bodies: vec![b],
        gravity_m_s2: [0.0; 2],
        ..Default::default()
    };
    let mut s = SceneSession::new(
        scene,
        SceneSolverSettings2d {
            substeps: 1,
            ..Default::default()
        },
        1.0,
        None,
    )
    .unwrap();
    let before = s.snapshot();
    assert!(s.step_once().is_err());
    assert_eq!(s.snapshot().state, before.state);
    assert_eq!(s.snapshot().time_s, 0.0);
    assert_eq!(s.recorded_run().samples.len(), 1);
    let handle = spawn_scene_runtime(Scene2d::demo(), Default::default(), 0.001, Some(2)).unwrap();
    let initial = handle
        .snapshots()
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap();
    assert_eq!(initial.run_state, RunState::Paused);
    let id = handle.try_command(SceneCommand::StepOnce).unwrap();
    let SceneEvent::CommandFinished { request_id, result } = handle
        .events()
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap()
    else {
        panic!("completion")
    };
    assert_eq!(id, request_id);
    result.unwrap();
    let (tx, rx) = crossbeam_channel::bounded(1);
    handle
        .try_command(SceneCommand::ReadObservations(tx))
        .unwrap();
    assert_eq!(
        rx.recv_timeout(std::time::Duration::from_secs(2))
            .unwrap()
            .samples
            .len(),
        2
    );
}
