//! Bounded kick/drift, split position projection and sequential impulses.
//!
//! The method follows the approved scene stepping contract. For unilateral rows
//! C>=0, J*u=Cdot and lambda>=0; u+=M^-1 J^T lambda. Bilateral multipliers may
//! have either sign. Normal/tangent multipliers are N s, positional multipliers
//! kg m. Friction includes angular Jacobian terms. Restitution targets are frozen
//! once, from the kicked velocity at the final projected geometry.
//!
//! This first-order split method does not locate impacts in time and projection
//! changes configuration without a physical impulse. It is not CCD, symplectic or
//! an energy-conservation scheme. Model safety guards and timestep/residual
//! refinement are necessary, especially for stiff springs and curved constraints.
//! References: Catto, *Iterative Dynamics with Temporal Coherence* (GDC 2005);
//! Baraff, *Fast Contact Force Computation for Nonpenetrating Rigid Bodies*
//! (SIGGRAPH 1994); Hairer/Lubich/Wanner, *Geometric Numerical Integration* (2006).

use std::collections::{BTreeMap, BTreeSet};

use physica_core::{
    PhysicsError, Result, SceneConstraintKind2d, SceneConstraintRow2d, SceneDynamics2d,
    SceneJacobian2d, SceneMass2d, SceneRowId2d, SceneRowImpulse2d, SceneSolverSettings2d,
    SceneState2d, SceneStepDiagnostics2d, SceneStepResult2d,
};

/// The dedicated solver identity; scene contacts are never passed to ODE methods.
pub const SCENE_SOLVER_ID: &str = "scene-sequential-impulse";
pub const SCENE_SOLVER_VERSION: &str = "1";
const MAX_ROWS: usize = 152;

/// Return a fully accepted macro candidate, leaving the supplied state unchanged
/// on every failure. The caller owns initial physical activation; this function
/// validates generic data and every callback result. Substep evaluation times are
/// derived from the supplied macro time and integer substep index, not accumulated.
pub fn step_scene(
    model: &dyn SceneDynamics2d,
    state: &SceneState2d,
    time_s: f64,
    dt_s: f64,
    settings: &SceneSolverSettings2d,
) -> Result<SceneStepResult2d> {
    settings.validate()?;
    state.validate()?;
    let end = finite(time_s + dt_s, "macro end time")?;
    if time_s < 0.0 || !time_s.is_finite() || !dt_s.is_finite() || dt_s <= 0.0 || end <= time_s {
        return Err(PhysicsError::InvalidTime(
            "scene step requires nonnegative finite time and a representable positive step".into(),
        ));
    }
    let masses = model.masses();
    validate_masses(state, masses)?;
    let h = dt_s / f64::from(settings.substeps);
    if h <= 0.0 || !h.is_finite() {
        return Err(PhysicsError::InvalidTime(
            "scene substep is not positive and finite".into(),
        ));
    }
    let mut candidate = state.clone();
    let count = state.bodies.len();
    let mut diagnostics = SceneStepDiagnostics2d {
        body_impulses_n_s: vec![[0.0; 2]; count],
        body_angular_impulses_n_m_s: vec![0.0; count],
        ..Default::default()
    };
    let mut summed_impulses = BTreeMap::<SceneRowId2d, (f64, f64)>::new();
    let mut row_ids = None;
    for index in 0..settings.substeps {
        let fraction = f64::from(index) / f64::from(settings.substeps);
        let next_fraction = f64::from(index + 1) / f64::from(settings.substeps);
        let time = finite(time_s + dt_s * fraction, "substep time")?;
        let next_time = finite(time_s + dt_s * next_fraction, "substep end time")?;
        if next_time <= time {
            return Err(PhysicsError::InvalidTime(format!(
                "scene substep {index} does not advance representable time"
            )));
        }
        let previous = candidate.clone();
        let forces = model.forces(time, &candidate)?;
        if forces.len() != count {
            return Err(failure("force count does not match ID-ordered bodies"));
        }
        for ((body, mass), force) in candidate.bodies.iter_mut().zip(masses).zip(forces) {
            for value in force.force_n.into_iter().chain([force.torque_n_m]) {
                finite(value, "force/wrench")?;
            }
            if mass.inverse_mass_kg > 0.0 {
                for axis in 0..2 {
                    body.velocity_m_s[axis] = finite(
                        body.velocity_m_s[axis] + h * mass.inverse_mass_kg * force.force_n[axis],
                        "force kick",
                    )?;
                    body.position_m[axis] = finite(
                        body.position_m[axis] + h * body.velocity_m_s[axis],
                        "position drift",
                    )?;
                }
                if mass.inverse_inertia_kg_m2 > 0.0 {
                    body.angular_velocity_rad_s = finite(
                        body.angular_velocity_rad_s
                            + h * mass.inverse_inertia_kg_m2 * force.torque_n_m,
                        "torque kick",
                    )?;
                    body.angle_rad = finite(
                        body.angle_rad + h * body.angular_velocity_rad_s,
                        "angle drift",
                    )?;
                }
            }
        }
        candidate.validate()?;
        let trial = candidate.clone();
        project_positions(
            model,
            &mut candidate,
            masses,
            &mut row_ids,
            settings,
            &mut diagnostics,
        )?;
        for (before, after) in trial.bodies.iter().zip(&candidate.bodies) {
            let correction = finite(
                (after.position_m[0] - before.position_m[0])
                    .hypot(after.position_m[1] - before.position_m[1]),
                "net position correction",
            )?;
            diagnostics.maximum_position_correction_m =
                diagnostics.maximum_position_correction_m.max(correction);
            let angular = finite(
                (after.angle_rad - before.angle_rad).abs(),
                "net angular correction",
            )?;
            diagnostics.maximum_angular_correction_rad =
                diagnostics.maximum_angular_correction_rad.max(angular);
        }
        model.validate_motion(&previous, &trial, &candidate, settings.position_tolerance_m)?;
        solve_velocities(
            model,
            &mut candidate,
            masses,
            &mut row_ids,
            settings,
            &mut diagnostics,
            &mut summed_impulses,
        )?;
        candidate.validate()?;
        validate_masses(&candidate, masses)?;
        diagnostics.substeps += 1;
    }
    diagnostics.impulses = summed_impulses
        .into_iter()
        .map(|(id, (normal_n_s, tangent_n_s))| SceneRowImpulse2d {
            id,
            normal_n_s,
            tangent_n_s,
        })
        .collect();
    Ok(SceneStepResult2d {
        state: candidate,
        diagnostics,
    })
}

fn failure(context: impl Into<String>) -> PhysicsError {
    PhysicsError::Model(format!("scene sequential impulse: {}", context.into()))
}
fn finite(value: f64, context: &str) -> Result<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(failure(format!("nonfinite {context}")))
    }
}
fn validate_masses(state: &SceneState2d, masses: &[SceneMass2d]) -> Result<()> {
    if state.bodies.len() != masses.len() {
        return Err(failure("mass count does not match state"));
    }
    for (body, mass) in state.bodies.iter().zip(masses) {
        if !mass.inverse_mass_kg.is_finite()
            || mass.inverse_mass_kg < 0.0
            || !mass.inverse_inertia_kg_m2.is_finite()
            || mass.inverse_inertia_kg_m2 < 0.0
        {
            return Err(failure(format!(
                "invalid inverse mass/inertia for body {}",
                body.id.0
            )));
        }
        if mass.inverse_mass_kg == 0.0 {
            if mass.inverse_inertia_kg_m2 != 0.0
                || body.velocity_m_s != [0.0; 2]
                || body.angular_velocity_rad_s != 0.0
            {
                return Err(failure(format!(
                    "fixed body {} has dynamic inertia/velocity",
                    body.id.0
                )));
            }
        } else if mass.inverse_inertia_kg_m2 == 0.0
            && (body.angle_rad != 0.0 || body.angular_velocity_rad_s != 0.0)
        {
            return Err(failure(format!(
                "point body {} has rotational state",
                body.id.0
            )));
        }
    }
    Ok(())
}
fn terms(jacobian: &SceneJacobian2d) -> impl Iterator<Item = &physica_core::SceneJacobianBody2d> {
    std::iter::once(&jacobian.a).chain(jacobian.b.iter())
}
fn effective_mass(jacobian: &SceneJacobian2d, masses: &[SceneMass2d]) -> Result<f64> {
    if jacobian
        .b
        .as_ref()
        .is_some_and(|b| b.body_index == jacobian.a.body_index)
    {
        return Err(failure("Jacobian repeats the same body"));
    }
    let mut k = 0.0;
    for term in terms(jacobian) {
        let mass = masses
            .get(term.body_index)
            .ok_or_else(|| failure("Jacobian body index out of range"))?;
        for coefficient in term.linear.into_iter().chain([term.angular_m]) {
            finite(coefficient, "Jacobian coefficient")?;
        }
        k = finite(
            k + mass.inverse_mass_kg
                * (term.linear[0] * term.linear[0] + term.linear[1] * term.linear[1])
                + mass.inverse_inertia_kg_m2 * term.angular_m * term.angular_m,
            "effective inverse mass",
        )?;
    }
    if k <= 0.0 {
        Err(failure(
            "row effective inverse mass is not strictly positive",
        ))
    } else {
        Ok(k)
    }
}
fn row_velocity(jacobian: &SceneJacobian2d, state: &SceneState2d) -> Result<f64> {
    let mut velocity = 0.0;
    for term in terms(jacobian) {
        let body = state
            .bodies
            .get(term.body_index)
            .ok_or_else(|| failure("Jacobian body index out of range"))?;
        velocity = finite(
            velocity
                + term.linear[0] * body.velocity_m_s[0]
                + term.linear[1] * body.velocity_m_s[1]
                + term.angular_m * body.angular_velocity_rad_s,
            "row velocity",
        )?;
    }
    Ok(velocity)
}
fn checked_rows(
    model: &dyn SceneDynamics2d,
    state: &SceneState2d,
    masses: &[SceneMass2d],
    expected: &mut Option<Vec<SceneRowId2d>>,
) -> Result<Vec<SceneConstraintRow2d>> {
    let rows = model.rows(state)?;
    if rows.len() > MAX_ROWS {
        return Err(failure("more than 152 constraint rows"));
    }
    let mut seen = BTreeSet::new();
    for row in &rows {
        if row.id.first.0 == 0
            || row.id.axis > 1
            || row
                .id
                .second
                .is_some_and(|id| id.0 == 0 || id <= row.id.first)
            || !seen.insert(row.id)
        {
            return Err(failure("invalid or duplicate stable constraint row ID"));
        }
        finite(row.gap_m, "constraint gap")?;
        effective_mass(&row.jacobian, masses)?;
        if let SceneConstraintKind2d::DiskContact {
            tangent,
            restitution,
            friction,
        } = row.kind
        {
            if row.id.second.is_none()
                || row.id.axis != 0
                || !restitution.is_finite()
                || !(0.0..=1.0).contains(&restitution)
                || !friction.is_finite()
                || friction < 0.0
            {
                return Err(failure("invalid contact identity or material coefficients"));
            }
            let normal_b = row
                .jacobian
                .b
                .ok_or_else(|| failure("disk contact needs two body terms"))?;
            if state.bodies[row.jacobian.a.body_index].id != row.id.first
                || Some(state.bodies[normal_b.body_index].id) != row.id.second
            {
                return Err(failure("contact stable IDs disagree with body endpoints"));
            }
            if tangent.a.body_index != row.jacobian.a.body_index
                || tangent.b.map(|b| b.body_index) != row.jacobian.b.map(|b| b.body_index)
            {
                return Err(failure("contact tangent endpoints differ from normal"));
            }
            effective_mass(&tangent, masses)?;
        } else if row.id.second.is_some() {
            return Err(failure("link row has a contact-pair identity"));
        }
    }
    let ids: Vec<_> = rows.iter().map(|row| row.id).collect();
    if let Some(expected) = expected {
        if *expected != ids {
            return Err(failure("constraint row identity/order changed"));
        }
    } else {
        *expected = Some(ids);
    }
    Ok(rows)
}
fn position_residual(rows: &[SceneConstraintRow2d]) -> f64 {
    rows.iter()
        .map(|row| {
            if matches!(row.kind, SceneConstraintKind2d::Bilateral) {
                row.gap_m.abs()
            } else {
                (-row.gap_m).max(0.0)
            }
        })
        .fold(0.0, f64::max)
}
fn apply_position(
    state: &mut SceneState2d,
    jacobian: &SceneJacobian2d,
    masses: &[SceneMass2d],
    alpha: f64,
    diagnostics: &mut SceneStepDiagnostics2d,
) -> Result<()> {
    finite(alpha, "position multiplier")?;
    for term in terms(jacobian) {
        let body = &mut state.bodies[term.body_index];
        let mass = masses[term.body_index];
        let dx = finite(
            mass.inverse_mass_kg * term.linear[0] * alpha,
            "position correction",
        )?;
        let dy = finite(
            mass.inverse_mass_kg * term.linear[1] * alpha,
            "position correction",
        )?;
        body.position_m[0] = finite(body.position_m[0] + dx, "corrected position")?;
        body.position_m[1] = finite(body.position_m[1] + dy, "corrected position")?;
        body.angle_rad = finite(
            body.angle_rad + mass.inverse_inertia_kg_m2 * term.angular_m * alpha,
            "corrected angle",
        )?;
        diagnostics.cumulative_position_correction_m = finite(
            diagnostics.cumulative_position_correction_m + dx.hypot(dy),
            "cumulative position correction",
        )?;
    }
    Ok(())
}
fn project_positions(
    model: &dyn SceneDynamics2d,
    state: &mut SceneState2d,
    masses: &[SceneMass2d],
    ids: &mut Option<Vec<SceneRowId2d>>,
    settings: &SceneSolverSettings2d,
    diagnostics: &mut SceneStepDiagnostics2d,
) -> Result<()> {
    let mut rows = checked_rows(model, state, masses, ids)?;
    diagnostics.maximum_rows = diagnostics.maximum_rows.max(rows.len());
    for _ in 0..settings.position_iterations {
        if position_residual(&rows) <= settings.position_tolerance_m {
            break;
        }
        for index in 0..rows.len() {
            // A preceding row changed geometry, so evaluate this row again.
            rows = checked_rows(model, state, masses, ids)?;
            let row = &rows[index];
            let bilateral = matches!(row.kind, SceneConstraintKind2d::Bilateral);
            if (bilateral && row.gap_m.abs() > settings.position_tolerance_m)
                || (!bilateral && row.gap_m < -settings.position_tolerance_m)
            {
                let alpha = finite(
                    -row.gap_m / effective_mass(&row.jacobian, masses)?,
                    "position multiplier",
                )?;
                apply_position(state, &row.jacobian, masses, alpha, diagnostics)?;
            }
        }
        diagnostics.position_sweeps += 1;
        state.validate()?;
        rows = checked_rows(model, state, masses, ids)?;
    }
    let residual = position_residual(&rows);
    if residual > settings.position_tolerance_m {
        return Err(failure(format!(
            "position iteration budget exhausted; residual {residual} m"
        )));
    }
    diagnostics.maximum_position_residual_m = diagnostics.maximum_position_residual_m.max(residual);
    Ok(())
}
#[derive(Clone)]
struct ActiveRow {
    row: SceneConstraintRow2d,
    target: f64,
    normal: f64,
    tangent: f64,
    k_normal: f64,
    k_tangent: Option<f64>,
}
fn apply_impulse(
    state: &mut SceneState2d,
    jacobian: &SceneJacobian2d,
    masses: &[SceneMass2d],
    impulse: f64,
    diagnostics: &mut SceneStepDiagnostics2d,
) -> Result<()> {
    finite(impulse, "velocity impulse")?;
    for term in terms(jacobian) {
        let index = term.body_index;
        let body = &mut state.bodies[index];
        let mass = masses[index];
        for axis in 0..2 {
            let linear = finite(term.linear[axis] * impulse, "body linear impulse")?;
            body.velocity_m_s[axis] = finite(
                body.velocity_m_s[axis] + mass.inverse_mass_kg * linear,
                "impulse velocity",
            )?;
            diagnostics.body_impulses_n_s[index][axis] = finite(
                diagnostics.body_impulses_n_s[index][axis] + linear,
                "accumulated body impulse",
            )?;
        }
        let angular = finite(term.angular_m * impulse, "body angular impulse")?;
        body.angular_velocity_rad_s = finite(
            body.angular_velocity_rad_s + mass.inverse_inertia_kg_m2 * angular,
            "impulse angular velocity",
        )?;
        diagnostics.body_angular_impulses_n_m_s[index] = finite(
            diagnostics.body_angular_impulses_n_m_s[index] + angular,
            "accumulated angular impulse",
        )?;
    }
    Ok(())
}
fn velocity_residual(rows: &[ActiveRow], state: &SceneState2d) -> Result<(f64, f64)> {
    let mut normal: f64 = 0.0;
    let mut friction: f64 = 0.0;
    for row in rows {
        let w = finite(
            row_velocity(&row.row.jacobian, state)? - row.target,
            "normal residual",
        )?;
        normal = normal.max(
            if matches!(row.row.kind, SceneConstraintKind2d::Bilateral) || row.normal > 0.0 {
                w.abs()
            } else {
                (-w).max(0.0)
            },
        );
        if let SceneConstraintKind2d::DiskContact {
            tangent,
            friction: coefficient,
            ..
        } = row.row.kind
        {
            let bound = finite(coefficient * row.normal, "friction bound")?;
            if bound > 0.0 {
                let vt = row_velocity(&tangent, state)?;
                let residual = if row.tangent <= -bound {
                    (-vt).max(0.0)
                } else if row.tangent >= bound {
                    vt.max(0.0)
                } else {
                    vt.abs()
                };
                friction = friction.max(residual);
            }
        }
    }
    Ok((normal, friction))
}
#[allow(clippy::too_many_arguments)]
fn solve_velocities(
    model: &dyn SceneDynamics2d,
    state: &mut SceneState2d,
    masses: &[SceneMass2d],
    ids: &mut Option<Vec<SceneRowId2d>>,
    settings: &SceneSolverSettings2d,
    diagnostics: &mut SceneStepDiagnostics2d,
    impulses: &mut BTreeMap<SceneRowId2d, (f64, f64)>,
) -> Result<()> {
    let rows = checked_rows(model, state, masses, ids)?;
    let mut active = Vec::new();
    for row in rows {
        if !matches!(row.kind, SceneConstraintKind2d::Bilateral)
            && row.gap_m > settings.position_tolerance_m
        {
            continue;
        }
        let (target, k_tangent) = if let SceneConstraintKind2d::DiskContact {
            tangent,
            restitution,
            ..
        } = row.kind
        {
            diagnostics.contacts += 1;
            let pre = row_velocity(&row.jacobian, state)?;
            (
                if pre < -settings.restitution_cutoff_m_s {
                    finite(-restitution * pre, "frozen restitution target")?
                } else {
                    0.0
                },
                Some(effective_mass(&tangent, masses)?),
            )
        } else {
            (0.0, None)
        };
        active.push(ActiveRow {
            row,
            target,
            normal: 0.0,
            tangent: 0.0,
            k_normal: effective_mass(&row.jacobian, masses)?,
            k_tangent,
        });
    }
    let mut residual = velocity_residual(&active, state)?;
    for _ in 0..settings.velocity_iterations {
        if residual.0 <= settings.velocity_tolerance_m_s
            && residual.1 <= settings.velocity_tolerance_m_s
        {
            break;
        }
        for row in &mut active {
            let delta = finite(
                (row.target - row_velocity(&row.row.jacobian, state)?) / row.k_normal,
                "normal impulse increment",
            )?;
            let mut new_normal = finite(row.normal + delta, "accumulated normal impulse")?;
            if !matches!(row.row.kind, SceneConstraintKind2d::Bilateral) {
                new_normal = new_normal.max(0.0);
            }
            apply_impulse(
                state,
                &row.row.jacobian,
                masses,
                finite(new_normal - row.normal, "applied normal impulse")?,
                diagnostics,
            )?;
            row.normal = new_normal;
            if let SceneConstraintKind2d::DiskContact {
                tangent, friction, ..
            } = row.row.kind
            {
                let k = row
                    .k_tangent
                    .ok_or_else(|| failure("missing tangent inverse mass"))?;
                let bound = finite(friction * row.normal, "friction bound")?;
                let next = finite(
                    row.tangent - row_velocity(&tangent, state)? / k,
                    "tangent impulse",
                )?
                .clamp(-bound, bound);
                apply_impulse(
                    state,
                    &tangent,
                    masses,
                    finite(next - row.tangent, "applied tangent impulse")?,
                    diagnostics,
                )?;
                row.tangent = next;
            }
        }
        diagnostics.velocity_sweeps += 1;
        residual = velocity_residual(&active, state)?;
    }
    if residual.0 > settings.velocity_tolerance_m_s || residual.1 > settings.velocity_tolerance_m_s
    {
        return Err(failure(format!(
            "velocity iteration budget exhausted; normal residual {} m/s, friction residual {} m/s",
            residual.0, residual.1
        )));
    }
    diagnostics.maximum_velocity_residual_m_s =
        diagnostics.maximum_velocity_residual_m_s.max(residual.0);
    diagnostics.maximum_friction_residual_m_s =
        diagnostics.maximum_friction_residual_m_s.max(residual.1);
    for row in active {
        let accumulated = impulses.entry(row.row.id).or_default();
        accumulated.0 = finite(accumulated.0 + row.normal, "macro normal impulse")?;
        accumulated.1 = finite(accumulated.1 + row.tangent, "macro tangent impulse")?;
    }
    // A physical callback cannot silently change its gap schema after the solve.
    let rows = checked_rows(model, state, masses, ids)?;
    if position_residual(&rows) > settings.position_tolerance_m {
        return Err(failure("final geometry changed during the velocity solve"));
    }
    Ok(())
}
