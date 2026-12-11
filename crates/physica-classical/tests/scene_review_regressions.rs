//! Independent reviewer regressions: physical formulas were derived separately
//! from production helpers. All fixtures describe simulated authored scenes.
use physica_classical::CompiledScene2d;
use physica_core::*;

fn disk(id: u64, position_m: [f64; 2], motion: BodyMotion2d) -> Body2d {
    Body2d {
        id: EntityId(id),
        label: format!("simulated disk {id}"),
        kind: BodyKind2d::UniformDisk { radius_m: 1.0 },
        motion,
        mass_kg: 2.0,
        position_m,
        velocity_m_s: [0.0; 2],
        angle_rad: 0.0,
        angular_velocity_rad_s: 0.0,
    }
}

#[test]
fn projection_sweep_cannot_tunnel_between_separated_disk_endpoints() {
    // Radius sum=2. Both endpoints have distance sqrt(0.1²+1.999²)>2,
    // but their joining segment reaches 1.999<2. The 0.2 m correction is
    // below the separate 0.25 m envelope, so only a swept guard catches it.
    let model = CompiledScene2d::new(Scene2d {
        bodies: vec![
            disk(1, [-0.1, 1.999], BodyMotion2d::Dynamic),
            disk(2, [0.0, 0.0], BodyMotion2d::Fixed),
        ],
        gravity_m_s2: [0.0; 2],
        ..Default::default()
    })
    .expect("simulated fixture");
    let original = model.initial_state().expect("initial state");
    let mut projected = original.clone();
    projected.bodies[0].position_m = [0.1, 1.999];
    let error = model
        .validate_motion(&original, &original, &projected, 1e-6)
        .expect_err("projection path penetrates the fixed disk");
    assert!(error.to_string().contains("pass-through"));
    assert_eq!(original.bodies[0].position_m, [-0.1, 1.999]);

    // A nearby correction whose entire segment stays outside radius sum
    // remains valid; the regression does not ban all separated corrections.
    let mut safe_from = original;
    safe_from.bodies[0].position_m = [-0.1, 2.01];
    let mut safe_end = safe_from.clone();
    safe_end.bodies[0].position_m = [0.1, 2.01];
    model
        .validate_motion(&safe_from, &safe_from, &safe_end, 1e-6)
        .expect("separated correction remains supported");
}

#[test]
fn finite_but_unsupported_anchor_cannot_hide_nonfinite_velocity_residual() {
    // A former finite-only anchor check allowed angular J terms ~1e308.
    // With omega=1.3 each J*omega overflows, and +inf-inf becomes NaN.
    // NaN.abs()>tolerance is false. Reject unsupported offsets before rows.
    let mut a = disk(1, [0.0; 2], BodyMotion2d::Dynamic);
    let mut b = disk(2, [0.0; 2], BodyMotion2d::Dynamic);
    a.angular_velocity_rad_s = 1.3;
    b.angular_velocity_rad_s = 1.3;
    let ulp = f64::from_bits(1e308_f64.to_bits() + 1) - 1e308;
    let scene = Scene2d {
        bodies: vec![a, b],
        links: vec![Link2d {
            id: EntityId(3),
            label: "unsupported simulated rod".into(),
            a: Anchor2d::Body {
                body: EntityId(1),
                local_position_m: [1e308, 1e308],
            },
            b: Anchor2d::Body {
                body: EntityId(2),
                local_position_m: [1e308 + ulp, 1e308 - ulp],
            },
            kind: LinkKind2d::Rod { length_m: 1.0 },
        }],
        gravity_m_s2: [0.0; 2],
        contact: ContactSettings2d {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    scene.validate().expect("structurally finite draft");
    let error = CompiledScene2d::new(scene)
        .err()
        .expect("unsupported anchor");
    assert!(error.to_string().contains("anchor/application position"));
}

#[test]
fn disk_tangent_row_includes_both_surface_spins_with_correct_sign() {
    let mut a = disk(1, [0.0, 0.0], BodyMotion2d::Dynamic);
    let mut b = disk(2, [2.0, 0.0], BodyMotion2d::Dynamic);
    a.velocity_m_s = [0.0, 2.0];
    b.velocity_m_s = [0.0, 5.0];
    a.angular_velocity_rad_s = 0.4;
    b.angular_velocity_rad_s = 0.7;
    let model = CompiledScene2d::new(Scene2d {
        bodies: vec![a, b],
        gravity_m_s2: [0.0; 2],
        ..Default::default()
    })
    .expect("simulated contact");
    let state = model.initial_state().expect("state");
    let rows = model.rows(&state).expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].gap_m, 0.0);
    let SceneConstraintKind2d::DiskContact { tangent, .. } = rows[0].kind else {
        panic!("expected contact row");
    };
    let bterm = tangent.b.expect("second contact endpoint");
    assert_eq!(tangent.a.linear, [0.0, -1.0]);
    assert_eq!(bterm.linear, [0.0, 1.0]);
    assert_eq!(tangent.a.angular_m, -1.0);
    assert_eq!(bterm.angular_m, -1.0);
    // B-left surface vy=5-0.7; A-right surface vy=2+0.4.
    // Relative tangent speed=(5-0.7)-(2+0.4)=1.9 m/s.
    let tangent_speed = tangent.a.linear[1] * state.bodies[0].velocity_m_s[1]
        + tangent.a.angular_m * state.bodies[0].angular_velocity_rad_s
        + bterm.linear[1] * state.bodies[1].velocity_m_s[1]
        + bterm.angular_m * state.bodies[1].angular_velocity_rad_s;
    assert!((tangent_speed - 1.9).abs() < 1e-15);
}
