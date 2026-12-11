//! Simulated reference fixtures for the dedicated constrained solver.
//! These implementer tests do not replace the independent science review.
use physica_core::*;
use physica_integrators::step_scene;

#[derive(Clone)]
enum Rows {
    None,
    PinX,
    Thread(f64),
    Contact { restitution: f64, friction: f64 },
    CoupledPins,
    BadIndex,
    TooMany,
    Nonfinite,
}
struct Fixture {
    initial: SceneState2d,
    masses: Vec<SceneMass2d>,
    forces: Vec<SceneWrench2d>,
    rows: Rows,
    fail_time: Option<f64>,
}
fn body(id: u64, x: f64, vx: f64) -> SceneBodyState2d {
    SceneBodyState2d {
        id: EntityId(id),
        position_m: [x, 0.0],
        angle_rad: 0.0,
        velocity_m_s: [vx, 0.0],
        angular_velocity_rad_s: 0.0,
    }
}
fn term(index: usize, x: f64, y: f64, angular: f64) -> SceneJacobianBody2d {
    SceneJacobianBody2d {
        body_index: index,
        linear: [x, y],
        angular_m: angular,
    }
}
fn jac(a: SceneJacobianBody2d, b: Option<SceneJacobianBody2d>) -> SceneJacobian2d {
    SceneJacobian2d { a, b }
}
fn row(
    id: u64,
    gap: f64,
    jacobian: SceneJacobian2d,
    kind: SceneConstraintKind2d,
) -> SceneConstraintRow2d {
    SceneConstraintRow2d {
        id: SceneRowId2d {
            first: EntityId(id),
            second: None,
            axis: 0,
        },
        gap_m: gap,
        jacobian,
        kind,
    }
}
impl Fixture {
    fn point(force: f64) -> Self {
        Self {
            initial: SceneState2d {
                bodies: vec![body(1, 0.0, 0.0)],
            },
            masses: vec![SceneMass2d {
                inverse_mass_kg: 0.5,
                inverse_inertia_kg_m2: 0.0,
            }],
            forces: vec![SceneWrench2d {
                force_n: [force, 0.0],
                torque_n_m: 0.0,
            }],
            rows: Rows::None,
            fail_time: None,
        }
    }
    fn pair(restitution: f64, friction: f64) -> Self {
        Self {
            initial: SceneState2d {
                bodies: vec![body(1, -0.5, 1.0), body(2, 0.5, -1.0)],
            },
            masses: vec![
                SceneMass2d {
                    inverse_mass_kg: 0.5,
                    inverse_inertia_kg_m2: 4.0,
                },
                SceneMass2d {
                    inverse_mass_kg: 1.0 / 3.0,
                    inverse_inertia_kg_m2: 8.0 / 3.0,
                },
            ],
            forces: vec![SceneWrench2d::default(); 2],
            rows: Rows::Contact {
                restitution,
                friction,
            },
            fail_time: None,
        }
    }
}
impl SceneDynamics2d for Fixture {
    fn masses(&self) -> &[SceneMass2d] {
        &self.masses
    }
    fn initial_state(&self) -> Result<SceneState2d> {
        Ok(self.initial.clone())
    }
    fn validate_activation(
        &self,
        _state: &SceneState2d,
        _settings: &SceneSolverSettings2d,
    ) -> Result<()> {
        Ok(())
    }
    fn forces(&self, time: f64, _state: &SceneState2d) -> Result<Vec<SceneWrench2d>> {
        if self.fail_time.is_some_and(|t| time >= t) {
            return Err(PhysicsError::Model(
                "simulated later-substep failure".into(),
            ));
        }
        Ok(self.forces.clone())
    }
    fn rows(&self, state: &SceneState2d) -> Result<Vec<SceneConstraintRow2d>> {
        Ok(match self.rows {
            Rows::None => vec![],
            Rows::PinX => vec![row(
                3,
                state.bodies[0].position_m[0],
                jac(term(0, 1.0, 0.0, 0.0), None),
                SceneConstraintKind2d::Bilateral,
            )],
            Rows::Thread(length) => vec![row(
                3,
                length - state.bodies[0].position_m[0],
                jac(term(0, -1.0, 0.0, 0.0), None),
                SceneConstraintKind2d::Thread,
            )],
            Rows::Contact {
                restitution,
                friction,
            } => vec![SceneConstraintRow2d {
                id: SceneRowId2d {
                    first: EntityId(1),
                    second: Some(EntityId(2)),
                    axis: 0,
                },
                gap_m: state.bodies[1].position_m[0] - state.bodies[0].position_m[0] - 1.0,
                jacobian: jac(term(0, -1.0, 0.0, 0.0), Some(term(1, 1.0, 0.0, 0.0))),
                kind: SceneConstraintKind2d::DiskContact {
                    tangent: jac(term(0, 0.0, -1.0, -0.5), Some(term(1, 0.0, 1.0, -0.5))),
                    restitution,
                    friction,
                },
            }],
            // x0=0 and x1-x0=0 are coupled; one sweep is insufficient after a force on x1.
            Rows::CoupledPins => vec![
                row(
                    3,
                    state.bodies[0].position_m[0],
                    jac(term(0, 1.0, 0.0, 0.0), None),
                    SceneConstraintKind2d::Bilateral,
                ),
                row(
                    4,
                    state.bodies[1].position_m[0] - state.bodies[0].position_m[0],
                    jac(term(0, -1.0, 0.0, 0.0), Some(term(1, 1.0, 0.0, 0.0))),
                    SceneConstraintKind2d::Bilateral,
                ),
            ],
            Rows::BadIndex => vec![row(
                3,
                0.0,
                jac(term(99, 1.0, 0.0, 0.0), None),
                SceneConstraintKind2d::Bilateral,
            )],
            Rows::TooMany => (1..=153)
                .map(|i| {
                    row(
                        i,
                        0.0,
                        jac(term(0, 1.0, 0.0, 0.0), None),
                        SceneConstraintKind2d::Bilateral,
                    )
                })
                .collect(),
            Rows::Nonfinite => vec![row(
                3,
                f64::NAN,
                jac(term(0, 1.0, 0.0, 0.0), None),
                SceneConstraintKind2d::Bilateral,
            )],
        })
    }
    fn validate_motion(
        &self,
        _from: &SceneState2d,
        _trial: &SceneState2d,
        _projected: &SceneState2d,
        _tol: f64,
    ) -> Result<()> {
        Ok(())
    }
}
fn settings(substeps: u32) -> SceneSolverSettings2d {
    SceneSolverSettings2d {
        substeps,
        position_tolerance_m: 1e-10,
        velocity_tolerance_m_s: 1e-10,
        ..Default::default()
    }
}
fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "actual {actual}, expected {expected}"
    );
}

#[test]
fn constant_force_has_exact_velocity_and_first_order_position_refinement() {
    // m=2kg, F=6N => a=3m/s²; over 1s exact x=1.5m, v=3m/s.
    let model = Fixture::point(6.0);
    let coarse =
        step_scene(&model, &model.initial, 0.0, 1.0, &settings(10)).expect("simulated coarse run");
    let fine =
        step_scene(&model, &model.initial, 0.0, 1.0, &settings(20)).expect("simulated fine run");
    near(coarse.state.bodies[0].velocity_m_s[0], 3.0, 2e-14);
    near(fine.state.bodies[0].velocity_m_s[0], 3.0, 2e-14);
    near(coarse.state.bodies[0].position_m[0], 1.65, 2e-14);
    near(fine.state.bodies[0].position_m[0], 1.575, 2e-14);
    near(
        (coarse.state.bodies[0].position_m[0] - 1.5) / (fine.state.bodies[0].position_m[0] - 1.5),
        2.0,
        2e-13,
    );
    assert_eq!(coarse.diagnostics.substeps, 10);
    assert_eq!(coarse.diagnostics.maximum_rows, 0);
    assert_eq!(model.initial.bodies[0].position_m, [0.0, 0.0]);
}
#[test]
fn angular_kick_uses_inverse_inertia_and_fixed_support_does_not_move() {
    let mut model = Fixture::point(0.0);
    model.masses[0].inverse_inertia_kg_m2 = 2.0;
    model.forces[0].torque_n_m = 3.0;
    model.initial.bodies.push(body(2, 2.0, 0.0));
    model.masses.push(SceneMass2d {
        inverse_mass_kg: 0.0,
        inverse_inertia_kg_m2: 0.0,
    });
    model.forces.push(SceneWrench2d {
        force_n: [100.0, 100.0],
        torque_n_m: 100.0,
    });
    let answer =
        step_scene(&model, &model.initial, 0.0, 0.1, &settings(1)).expect("torque reference");
    near(answer.state.bodies[0].angular_velocity_rad_s, 0.6, 1e-15);
    near(answer.state.bodies[0].angle_rad, 0.06, 1e-15);
    assert_eq!(answer.state.bodies[1], model.initial.bodies[1]);
}
#[test]
fn bilateral_impulses_allow_both_compression_and_tension() {
    for force in [-3.0, 3.0] {
        let mut model = Fixture::point(force);
        model.rows = Rows::PinX;
        let answer =
            step_scene(&model, &model.initial, 0.0, 0.1, &settings(1)).expect("bilateral pin");
        near(answer.state.bodies[0].position_m[0], 0.0, 1e-15);
        near(answer.state.bodies[0].velocity_m_s[0], 0.0, 1e-15);
        near(
            answer.diagnostics.impulses[0].normal_n_s,
            -0.1 * force,
            1e-15,
        );
        near(
            answer.diagnostics.body_impulses_n_s[0][0],
            -0.1 * force,
            1e-15,
        );
        assert!(answer.diagnostics.maximum_position_correction_m > 0.0);
    }
}
#[test]
fn thread_slack_taut_impact_and_release_never_compress() {
    let mut model = Fixture::point(0.0);
    model.rows = Rows::Thread(1.0);
    model.initial.bodies[0].position_m[0] = 0.5;
    model.initial.bodies[0].velocity_m_s[0] = 1.0;
    let slack = step_scene(&model, &model.initial, 0.0, 0.1, &settings(1)).expect("slack thread");
    near(slack.state.bodies[0].velocity_m_s[0], 1.0, 0.0);
    assert!(slack.diagnostics.impulses.is_empty());
    model.initial.bodies[0].position_m[0] = 0.9;
    let impact =
        step_scene(&model, &model.initial, 0.0, 0.2, &settings(1)).expect("slack-to-taut impact");
    near(impact.state.bodies[0].position_m[0], 1.0, 1e-15);
    near(impact.state.bodies[0].velocity_m_s[0], 0.0, 1e-15);
    near(impact.diagnostics.impulses[0].normal_n_s, 2.0, 1e-15);
    model.initial.bodies[0].position_m[0] = 1.0;
    let taut = step_scene(&model, &model.initial, 0.0, 0.1, &settings(1))
        .expect("initial taut outward impact");
    near(taut.state.bodies[0].velocity_m_s[0], 0.0, 1e-15);
    model.initial.bodies[0].velocity_m_s[0] = -1.0;
    let release =
        step_scene(&model, &model.initial, 0.0, 0.1, &settings(1)).expect("taut inward release");
    near(release.state.bodies[0].velocity_m_s[0], -1.0, 0.0);
    assert!(release.diagnostics.impulses.is_empty());
}
#[test]
fn unequal_mass_impact_matches_newton_restitution_and_scoped_momentum() {
    for e in [0.0, 0.4, 1.0] {
        let model = Fixture::pair(e, 0.0);
        let answer = step_scene(&model, &model.initial, 0.0, 0.01, &settings(1))
            .expect("unequal simulated impact");
        let a = answer.state.bodies[0].velocity_m_s[0];
        let b = answer.state.bodies[1].velocity_m_s[0];
        // Initial mA=2, mB=3, uA=1, uB=-1; P=-1kg m/s.
        near(a, (-1.0 - 6.0 * e) / 5.0, 2e-15);
        near(b, (-1.0 + 4.0 * e) / 5.0, 2e-15);
        near(2.0 * a + 3.0 * b, -1.0, 2e-15);
        near(b - a, 2.0 * e, 2e-15);
        assert!(answer.diagnostics.impulses[0].normal_n_s >= 0.0);
    }
}
#[test]
fn restitution_cutoff_and_separating_contact_are_explicit() {
    let mut model = Fixture::pair(1.0, 0.0);
    model.initial.bodies[0].velocity_m_s[0] = 0.001;
    model.initial.bodies[1].velocity_m_s[0] = -0.001;
    let bounce =
        step_scene(&model, &model.initial, 0.0, 0.01, &settings(1)).expect("zero-cutoff low speed");
    near(
        bounce.state.bodies[1].velocity_m_s[0] - bounce.state.bodies[0].velocity_m_s[0],
        0.002,
        2e-18,
    );
    let mut cutoff = settings(1);
    cutoff.restitution_cutoff_m_s = 0.003;
    let stick =
        step_scene(&model, &model.initial, 0.0, 0.01, &cutoff).expect("below-cutoff impact");
    near(
        stick.state.bodies[1].velocity_m_s[0] - stick.state.bodies[0].velocity_m_s[0],
        0.0,
        2e-18,
    );
    model.initial.bodies[0].velocity_m_s[0] = -1.0;
    model.initial.bodies[1].velocity_m_s[0] = 1.0;
    let separate =
        step_scene(&model, &model.initial, 0.0, 0.01, &settings(1)).expect("separating pair");
    assert!(separate.diagnostics.impulses.is_empty());
    near(separate.state.bodies[0].velocity_m_s[0], -1.0, 0.0);
}
#[test]
fn friction_opposes_sliding_obeys_coulomb_bound_and_includes_disk_spin() {
    let mut model = Fixture::pair(0.0, 0.2);
    model.initial.bodies[0].velocity_m_s[1] = 2.0;
    model.initial.bodies[1].velocity_m_s[1] = -2.0;
    let answer =
        step_scene(&model, &model.initial, 0.0, 0.01, &settings(1)).expect("oblique friction");
    let impulse = &answer.diagnostics.impulses[0];
    assert!(impulse.tangent_n_s > 0.0);
    assert!(impulse.tangent_n_s <= 0.2 * impulse.normal_n_s);
    let a = &answer.state.bodies[0];
    let b = &answer.state.bodies[1];
    let slip = b.velocity_m_s[1]
        - a.velocity_m_s[1]
        - 0.5 * (a.angular_velocity_rad_s + b.angular_velocity_rad_s);
    assert!(slip > -4.0 && slip <= 0.0);
    near(
        a.angular_velocity_rad_s,
        -0.5 * 4.0 * impulse.tangent_n_s,
        1e-15,
    );
    near(
        b.angular_velocity_rad_s,
        -0.5 * (8.0 / 3.0) * impulse.tangent_n_s,
        1e-15,
    );
    near(
        2.0 * a.velocity_m_s[1] + 3.0 * b.velocity_m_s[1],
        -2.0,
        2e-15,
    );
    assert!(answer.diagnostics.maximum_friction_residual_m_s <= 1e-10);
}
#[test]
fn coupled_constraints_exhaust_small_budgets_then_converge_without_relaxing_tolerance() {
    let mut model = Fixture::point(0.0);
    model.initial.bodies.push(body(2, 0.0, 0.0));
    model.masses.push(model.masses[0]);
    model.forces.push(SceneWrench2d {
        force_n: [6.0, 0.0],
        torque_n_m: 0.0,
    });
    model.rows = Rows::CoupledPins;
    let original = model.initial.clone();
    let mut low = settings(1);
    low.position_iterations = 1;
    assert!(step_scene(&model, &model.initial, 0.0, 0.1, &low).is_err());
    low.position_iterations = 128;
    low.velocity_iterations = 1;
    assert!(step_scene(&model, &model.initial, 0.0, 0.1, &low).is_err());
    low.velocity_iterations = 128;
    let answer =
        step_scene(&model, &model.initial, 0.0, 0.1, &low).expect("converged coupled constraints");
    assert!(answer.diagnostics.maximum_position_residual_m <= low.position_tolerance_m);
    assert!(answer.diagnostics.maximum_velocity_residual_m_s <= low.velocity_tolerance_m_s);
    assert_eq!(model.initial, original);
}
#[test]
fn malformed_callbacks_and_nonfinite_arithmetic_fail_transactionally() {
    for kind in [Rows::BadIndex, Rows::TooMany, Rows::Nonfinite] {
        let mut model = Fixture::point(0.0);
        model.rows = kind;
        let original = model.initial.clone();
        assert!(step_scene(&model, &original, 0.0, 0.1, &settings(1)).is_err());
        assert_eq!(model.initial, original);
    }
    let mut model = Fixture::point(f64::MAX);
    model.initial.bodies[0].velocity_m_s[0] = f64::MAX;
    let original = model.initial.clone();
    assert!(step_scene(&model, &original, 0.0, 10.0, &settings(1)).is_err());
    assert_eq!(model.initial, original);
    model.masses[0].inverse_mass_kg = f64::INFINITY;
    assert!(step_scene(&model, &original, 0.0, 0.1, &settings(1)).is_err());
}
#[test]
fn later_substep_failure_preserves_original_and_invalid_time_does_not_advance() {
    let mut model = Fixture::point(6.0);
    model.fail_time = Some(0.05);
    let original = model.initial.clone();
    assert!(step_scene(&model, &original, 0.0, 0.1, &settings(2)).is_err());
    assert_eq!(model.initial, original);
    for (time, dt) in [(0.0, 0.0), (-1.0, 0.1), (1e100, 0.1), (f64::MAX, f64::MAX)] {
        assert!(step_scene(&model, &original, time, dt, &settings(1)).is_err());
    }
}
