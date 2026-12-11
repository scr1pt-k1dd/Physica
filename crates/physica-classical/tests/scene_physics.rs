use physica_classical::CompiledScene2d;
use physica_core::*;
fn point(id: u64, x: f64) -> Body2d {
    Body2d {
        id: EntityId(id),
        label: format!("body {id}"),
        kind: BodyKind2d::PointMass,
        motion: BodyMotion2d::Dynamic,
        mass_kg: 2.0,
        position_m: [x, 0.0],
        velocity_m_s: [0.0; 2],
        angle_rad: 0.0,
        angular_velocity_rad_s: 0.0,
    }
}
#[test]
fn force_torque_mass_and_si_observations_follow_newton_euler() {
    let mut b = point(1, 0.0);
    b.kind = BodyKind2d::UniformDisk { radius_m: 0.5 };
    let scene = Scene2d {
        bodies: vec![b],
        gravity_m_s2: [0.0, -3.0],
        forces: vec![AppliedForce2d {
            id: EntityId(2),
            label: "offset load".into(),
            target: EntityId(1),
            local_application_point_m: [0.5, 0.0],
            force_n: [0.0, 4.0],
        }],
        ..Default::default()
    };
    let m = CompiledScene2d::new(scene).unwrap();
    let s = m.initial_state().unwrap();
    let f = m.forces(0.0, &s).unwrap();
    assert_eq!(f[0].force_n, [0.0, -2.0]);
    assert_eq!(f[0].torque_n_m, 2.0);
    assert_eq!(m.masses()[0].inverse_inertia_kg_m2, 4.0);
    let o = m.observe(0.0, &s).unwrap();
    assert_eq!(o.provenance, DataProvenance::Simulated);
    assert_eq!(o.values.len(), 22);
    assert_eq!(
        o.values
            .iter()
            .find(|v| v.id == "body.1.continuous_acceleration_y")
            .unwrap()
            .value_si,
        -1.0
    );
}
#[test]
fn spring_action_reaction_energy_and_damping_sign() {
    let mut scene = Scene2d {
        bodies: vec![point(1, 0.0), point(2, 2.0)],
        gravity_m_s2: [0.0; 2],
        ..Default::default()
    };
    scene.bodies[1].velocity_m_s = [1.0, 0.0];
    scene.links.push(Link2d {
        id: EntityId(3),
        label: "spring".into(),
        a: Anchor2d::Body {
            body: EntityId(1),
            local_position_m: [0.0; 2],
        },
        b: Anchor2d::Body {
            body: EntityId(2),
            local_position_m: [0.0; 2],
        },
        kind: LinkKind2d::Spring {
            rest_length_m: 1.0,
            stiffness_n_m: 10.0,
            damping_n_s_m: 2.0,
        },
    });
    let m = CompiledScene2d::new(scene).unwrap();
    let s = m.initial_state().unwrap();
    let f = m.forces(0.0, &s).unwrap();
    assert_eq!(f[0].force_n, [12.0, 0.0]);
    assert_eq!(f[1].force_n, [-12.0, 0.0]);
    let o = m.observe(0.0, &s).unwrap();
    assert_eq!(
        o.values
            .iter()
            .find(|v| v.id == "potential_energy")
            .unwrap()
            .value_si,
        5.0
    );
}
#[test]
fn gap_jacobians_match_finite_difference_and_thread_tension_sign() {
    for kind in [
        LinkKind2d::Rod { length_m: 2.0 },
        LinkKind2d::Thread {
            maximum_length_m: 2.0,
        },
        LinkKind2d::Hinge,
    ] {
        let mut b = point(1, 2.0);
        b.kind = BodyKind2d::UniformDisk { radius_m: 0.2 };
        b.angle_rad = 0.3;
        let scene = Scene2d {
            bodies: vec![b],
            gravity_m_s2: [0.0; 2],
            links: vec![Link2d {
                id: EntityId(2),
                label: "test link".into(),
                a: Anchor2d::World {
                    position_m: [0.0; 2],
                },
                b: Anchor2d::Body {
                    body: EntityId(1),
                    local_position_m: [0.1, 0.2],
                },
                kind,
            }],
            ..Default::default()
        };
        let m = CompiledScene2d::new(scene).unwrap();
        let s = m.initial_state().unwrap();
        let rows = m.rows(&s).unwrap();
        for axis in 0..3 {
            let mut candidate = s.clone();
            let h = 1e-6;
            if axis < 2 {
                candidate.bodies[0].position_m[axis] += h;
            } else {
                candidate.bodies[0].angle_rad += h;
            }
            let plus = m.rows(&candidate).unwrap();
            candidate = s.clone();
            if axis < 2 {
                candidate.bodies[0].position_m[axis] -= h;
            } else {
                candidate.bodies[0].angle_rad -= h;
            }
            let minus = m.rows(&candidate).unwrap();
            for (i, row) in rows.iter().enumerate() {
                let expected = if axis < 2 {
                    row.jacobian.a.linear[axis]
                } else {
                    row.jacobian.a.angular_m
                };
                let numerical = (plus[i].gap_m - minus[i].gap_m) / (2.0 * h);
                assert!(
                    (expected - numerical).abs() < 3e-9,
                    "{expected} {numerical}"
                );
            }
        }
        if matches!(kind, LinkKind2d::Thread { .. }) {
            assert!(rows[0].jacobian.a.linear[0] < 0.0);
        }
    }
}
#[test]
fn initial_taut_thread_impact_allowed_but_bilateral_velocity_rejected() {
    let mut b = point(1, 1.0);
    b.velocity_m_s = [1.0, 0.0];
    let mut scene = Scene2d {
        bodies: vec![b],
        gravity_m_s2: [0.0; 2],
        links: vec![Link2d {
            id: EntityId(2),
            label: "thread".into(),
            a: Anchor2d::World {
                position_m: [0.0; 2],
            },
            b: Anchor2d::Body {
                body: EntityId(1),
                local_position_m: [0.0; 2],
            },
            kind: LinkKind2d::Thread {
                maximum_length_m: 1.0,
            },
        }],
        ..Default::default()
    };
    let m = CompiledScene2d::new(scene.clone()).unwrap();
    m.validate_activation(&m.initial_state().unwrap(), &Default::default())
        .unwrap();
    scene.links[0].kind = LinkKind2d::Rod { length_m: 1.0 };
    let m = CompiledScene2d::new(scene).unwrap();
    assert!(
        m.validate_activation(&m.initial_state().unwrap(), &Default::default())
            .is_err()
    );
}
#[test]
fn finite_overflow_and_unsupported_motion_fail_before_publication() {
    let m = CompiledScene2d::new(Scene2d {
        bodies: vec![point(1, 0.0)],
        gravity_m_s2: [0.0; 2],
        ..Default::default()
    })
    .unwrap();
    let s = m.initial_state().unwrap();
    let mut trial = s.clone();
    trial.bodies[0].position_m[0] = 0.3;
    assert!(m.validate_motion(&s, &trial, &trial, 1e-6).is_err());
    assert_eq!(s.bodies[0].position_m, [0.0; 2]);
    let mut scene = m.definition().clone();
    scene.forces = vec![
        AppliedForce2d {
            id: EntityId(2),
            label: "overflow".into(),
            target: EntityId(1),
            local_application_point_m: [0.0; 2],
            force_n: [f64::MAX, 0.0],
        },
        AppliedForce2d {
            id: EntityId(3),
            label: "overflow".into(),
            target: EntityId(1),
            local_application_point_m: [0.0; 2],
            force_n: [f64::MAX, 0.0],
        },
    ];
    assert!(CompiledScene2d::new(scene).is_err());
}
