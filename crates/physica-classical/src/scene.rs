//! Planar points/disks with springs and exact geometric constraint rows.
//!
//! Inertial +x right/+y up, positive angle CCW, SI f64. Newton/Euler:
//! m v'=F, I omega'=tau, I_disk=m r²/2, tau=cross(r,F). Springs act axially
//! with F_A=[k(l-L)+c(vB-vA).n]n; at zero-rest coincidence use c(vB-vA).
//! Positive-rest coincidence is undefined and rejected. U_s=k(l-L)²/2,
//! U_g=-m g.q. Hard rods use C=l-L, threads C=L-l>=0, hinges B-A=0,
//! disk nonpenetration C=distance-rA-rB>=0. All Jacobians obey Cdot=J*u.
//! Sources: Goldstein et al., Classical Mechanics 3rd ed., Newton-Euler and
//! constraints; Catto GDC2005 sequential impulses. This module does not step.
//! Integrator projection/late impacts have first-order and scale limitations;
//! see scene-stepping.md. Point masses have no contact surface. All data simulated.
use physica_core::*;

#[derive(Clone)]
pub struct CompiledScene2d {
    scene: Scene2d,
    masses: Vec<SceneMass2d>,
    scale_m: f64,
}
fn error(s: impl Into<String>) -> PhysicsError {
    PhysicsError::Model(format!("planar scene: {}", s.into()))
}
fn add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: [f64; 2], b: f64) -> [f64; 2] {
    [a[0] * b, a[1] * b]
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn norm(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}
fn rotate(a: [f64; 2], theta: f64) -> [f64; 2] {
    let (s, c) = theta.sin_cos();
    [c * a[0] - s * a[1], s * a[0] + c * a[1]]
}
fn finite(values: impl IntoIterator<Item = f64>) -> Result<()> {
    if values.into_iter().any(|v| !v.is_finite()) {
        Err(error("nonfinite derived physical quantity"))
    } else {
        Ok(())
    }
}
struct Anchor {
    index: Option<usize>,
    point: [f64; 2],
    offset: [f64; 2],
    velocity: [f64; 2],
}
impl CompiledScene2d {
    /// Compile bounded structural and mass data. Activation also checks initial
    /// hard-constraint residuals against explicit solver settings.
    pub fn new(mut scene: Scene2d) -> Result<Self> {
        scene.validate()?;
        if !scene
            .bodies
            .iter()
            .any(|b| b.motion == BodyMotion2d::Dynamic)
        {
            return Err(error("run needs a dynamic body"));
        }
        scene.bodies.sort_by_key(|b| b.id);
        scene.links.sort_by_key(|l| l.id);
        scene.forces.sort_by_key(|f| f.id);
        let mut masses = Vec::new();
        let mut scale_m = 1.0_f64;
        for b in &scene.bodies {
            if !(1e-6..=1e6).contains(&b.mass_kg) {
                return Err(error(format!(
                    "body {} mass outside supported 1e-6..=1e6 kg",
                    b.id.0
                )));
            }
            let inv = if b.motion == BodyMotion2d::Fixed {
                0.0
            } else {
                1.0 / b.mass_kg
            };
            let inertia = match b.kind {
                BodyKind2d::PointMass => 0.0,
                BodyKind2d::UniformDisk { radius_m } => {
                    geometry(radius_m)?;
                    scale_m = scale_m.min(radius_m);
                    if inv == 0.0 {
                        0.0
                    } else {
                        2.0 / (b.mass_kg * radius_m * radius_m)
                    }
                }
            };
            finite([inv, inertia])?;
            masses.push(SceneMass2d {
                inverse_mass_kg: inv,
                inverse_inertia_kg_m2: inertia,
            });
        }
        for link in &scene.links {
            match link.kind {
                LinkKind2d::Rod { length_m }
                | LinkKind2d::Thread {
                    maximum_length_m: length_m,
                } => {
                    geometry(length_m)?;
                    scale_m = scale_m.min(length_m);
                }
                LinkKind2d::Spring { rest_length_m, .. } if rest_length_m > 0.0 => {
                    geometry(rest_length_m)?;
                    scale_m = scale_m.min(rest_length_m);
                }
                _ => {}
            }
        }
        for link in &scene.links {
            for anchor in [&link.a, &link.b] {
                let position = match anchor {
                    Anchor2d::World { position_m } => position_m,
                    Anchor2d::Body {
                        local_position_m, ..
                    } => local_position_m,
                };
                supported_offset(*position)?;
            }
        }
        for force in &scene.forces {
            supported_offset(force.local_application_point_m)?;
        }
        let model = Self {
            scene,
            masses,
            scale_m,
        };
        let state = model.initial_state()?;
        model.check_state(&state)?;
        model.forces(0.0, &state)?;
        model.rows(&state)?;
        Ok(model)
    }
    pub fn definition(&self) -> &Scene2d {
        &self.scene
    }
    fn check_state(&self, state: &SceneState2d) -> Result<()> {
        state.validate()?;
        if state.bodies.len() != self.scene.bodies.len() {
            return Err(error("state body count changed"));
        }
        for (b, s) in self.scene.bodies.iter().zip(&state.bodies) {
            if b.id != s.id {
                return Err(error("state body IDs differ from compiled order"));
            }
            if s.position_m
                .into_iter()
                .chain(s.velocity_m_s)
                .chain([s.angular_velocity_rad_s])
                .any(|v| v.abs() > 1e6)
            {
                return Err(error(format!(
                    "body {} exceeds supported position/speed scale",
                    b.id.0
                )));
            }
            if b.motion == BodyMotion2d::Fixed
                && (s.position_m != b.position_m
                    || s.angle_rad != b.angle_rad
                    || s.velocity_m_s != [0.0, 0.0]
                    || s.angular_velocity_rad_s != 0.0)
            {
                return Err(error("fixed body state changed"));
            }
            if b.kind == BodyKind2d::PointMass
                && (s.angle_rad != 0.0 || s.angular_velocity_rad_s != 0.0)
            {
                return Err(error("point rotation is unsupported"));
            }
        }
        Ok(())
    }
    fn anchor(&self, anchor: &Anchor2d, state: &SceneState2d) -> Result<Anchor> {
        let result = match anchor {
            Anchor2d::World { position_m } => Anchor {
                index: None,
                point: *position_m,
                offset: [0.0; 2],
                velocity: [0.0; 2],
            },
            Anchor2d::Body {
                body,
                local_position_m,
            } => {
                let i = self
                    .scene
                    .bodies
                    .binary_search_by_key(body, |b| b.id)
                    .map_err(|_| error("missing compiled anchor body"))?;
                let s = &state.bodies[i];
                let r = rotate(*local_position_m, s.angle_rad);
                Anchor {
                    index: Some(i),
                    point: add(s.position_m, r),
                    offset: r,
                    velocity: add(s.velocity_m_s, mul([-r[1], r[0]], s.angular_velocity_rad_s)),
                }
            }
        };
        finite(result.point.into_iter().chain(result.velocity))?;
        supported_offset(result.point)?;
        Ok(result)
    }
    fn jacobian(&self, a: &Anchor, b: &Anchor, direction: [f64; 2]) -> Result<SceneJacobian2d> {
        let term = |anchor: &Anchor, sign: f64| {
            anchor.index.map(|body_index| SceneJacobianBody2d {
                body_index,
                linear: mul(direction, sign),
                angular_m: sign * cross(anchor.offset, direction),
            })
        };
        let x = term(a, -1.0);
        let y = term(b, 1.0);
        let j = match (x, y) {
            (Some(a), b) => SceneJacobian2d { a, b },
            (None, Some(a)) => SceneJacobian2d { a, b: None },
            _ => return Err(error("world/world constraint")),
        };
        if std::iter::once(j.a).chain(j.b).all(|t| {
            self.masses[t.body_index].inverse_mass_kg == 0.0
                && self.masses[t.body_index].inverse_inertia_kg_m2 == 0.0
        }) {
            return Err(error("hard constraint connects only fixed supports"));
        }
        Ok(j)
    }
    fn link_geometry(
        &self,
        link: &Link2d,
        state: &SceneState2d,
    ) -> Result<(Anchor, Anchor, [f64; 2], f64)> {
        let a = self.anchor(&link.a, state)?;
        let b = self.anchor(&link.b, state)?;
        let d = sub(b.point, a.point);
        let l = norm(d);
        finite([l])?;
        Ok((a, b, d, l))
    }
    /// Shared SI observations. Forces/accelerations here are continuous applied
    /// and spring contributions; contact impulses are separate step diagnostics.
    pub fn observe(&self, time_s: f64, state: &SceneState2d) -> Result<ObservationSample> {
        self.check_state(state)?;
        if !time_s.is_finite() || time_s < 0.0 {
            return Err(error("invalid observation time"));
        }
        let forces = self.forces(time_s, state)?;
        let rows = self.rows(state)?;
        let mut values = Vec::new();
        let mut emit =
            |id: String, label: String, value_si: f64, dimension: Dimension, unit: &str| {
                values.push(Observable {
                    id,
                    label,
                    value_si,
                    dimension,
                    unit: unit.into(),
                })
            };
        let (mut kinetic, mut potential, mut momentum, mut angular) = (0.0, 0.0, [0.0; 2], 0.0);
        for (i, (b, s)) in self.scene.bodies.iter().zip(&state.bodies).enumerate() {
            let moving = b.motion == BodyMotion2d::Dynamic;
            let m = b.mass_kg;
            let trans = if moving {
                0.5 * m * dot(s.velocity_m_s, s.velocity_m_s)
            } else {
                0.0
            };
            let rot = if self.masses[i].inverse_inertia_kg_m2 > 0.0 {
                0.5 * s.angular_velocity_rad_s.powi(2) / self.masses[i].inverse_inertia_kg_m2
            } else {
                0.0
            };
            let p = if moving {
                mul(s.velocity_m_s, m)
            } else {
                [0.0; 2]
            };
            kinetic += trans + rot;
            potential -= m * dot(self.scene.gravity_m_s2, s.position_m);
            momentum = add(momentum, p);
            angular += cross(s.position_m, p)
                + if self.masses[i].inverse_inertia_kg_m2 > 0.0 {
                    s.angular_velocity_rad_s / self.masses[i].inverse_inertia_kg_m2
                } else {
                    0.0
                };
            let prefix = format!("body.{}", b.id.0);
            for (suffix, label, value, dimension, unit) in [
                ("position_x", "x", s.position_m[0], Dimension::LENGTH, "m"),
                ("position_y", "y", s.position_m[1], Dimension::LENGTH, "m"),
                (
                    "velocity_x",
                    "vx",
                    s.velocity_m_s[0],
                    Dimension::velocity(),
                    "m/s",
                ),
                (
                    "velocity_y",
                    "vy",
                    s.velocity_m_s[1],
                    Dimension::velocity(),
                    "m/s",
                ),
                (
                    "angle",
                    "angle",
                    s.angle_rad,
                    Dimension::DIMENSIONLESS,
                    "rad",
                ),
                (
                    "angular_velocity",
                    "angular velocity",
                    s.angular_velocity_rad_s,
                    Dimension::inverse_time(),
                    "rad/s",
                ),
                (
                    "continuous_force_x",
                    "continuous applied Fx",
                    forces[i].force_n[0],
                    Dimension([1, 1, -2, 0, 0, 0, 0]),
                    "N",
                ),
                (
                    "continuous_force_y",
                    "continuous applied Fy",
                    forces[i].force_n[1],
                    Dimension([1, 1, -2, 0, 0, 0, 0]),
                    "N",
                ),
                (
                    "continuous_acceleration_x",
                    "continuous applied ax",
                    forces[i].force_n[0] * self.masses[i].inverse_mass_kg,
                    Dimension::acceleration(),
                    "m/s^2",
                ),
                (
                    "continuous_acceleration_y",
                    "continuous applied ay",
                    forces[i].force_n[1] * self.masses[i].inverse_mass_kg,
                    Dimension::acceleration(),
                    "m/s^2",
                ),
                (
                    "kinetic_energy",
                    "kinetic energy",
                    trans + rot,
                    Dimension::energy(),
                    "J",
                ),
                (
                    "rotational_energy",
                    "rotational energy",
                    rot,
                    Dimension::energy(),
                    "J",
                ),
                (
                    "momentum_x",
                    "px",
                    p[0],
                    Dimension([1, 1, -1, 0, 0, 0, 0]),
                    "kg*m/s",
                ),
                (
                    "momentum_y",
                    "py",
                    p[1],
                    Dimension([1, 1, -1, 0, 0, 0, 0]),
                    "kg*m/s",
                ),
            ] {
                emit(
                    format!("{prefix}.{suffix}"),
                    format!("{} {label}", b.label),
                    value,
                    dimension,
                    unit,
                );
            }
        }
        for link in &self.scene.links {
            let (_, _, _, l) = self.link_geometry(link, state)?;
            let residual = match link.kind {
                LinkKind2d::Spring {
                    rest_length_m,
                    stiffness_n_m,
                    ..
                } => {
                    potential += 0.5 * stiffness_n_m * (l - rest_length_m).powi(2);
                    l - rest_length_m
                }
                LinkKind2d::Rod { length_m } => l - length_m,
                LinkKind2d::Thread { maximum_length_m } => (l - maximum_length_m).max(0.0),
                LinkKind2d::Hinge => l,
            };
            emit(
                format!("link.{}.residual", link.id.0),
                format!("{} extension/residual", link.label),
                residual,
                Dimension::LENGTH,
                "m",
            );
        }
        let posres = rows
            .iter()
            .map(|r| match r.kind {
                SceneConstraintKind2d::Bilateral => r.gap_m.abs(),
                _ => (-r.gap_m).max(0.0),
            })
            .fold(0.0_f64, f64::max);
        let penetration = rows
            .iter()
            .filter(|r| matches!(r.kind, SceneConstraintKind2d::DiskContact { .. }))
            .map(|r| (-r.gap_m).max(0.0))
            .fold(0.0_f64, f64::max);
        for (id, value, dimension, unit) in [
            ("kinetic_energy", kinetic, Dimension::energy(), "J"),
            ("potential_energy", potential, Dimension::energy(), "J"),
            (
                "total_energy",
                kinetic + potential,
                Dimension::energy(),
                "J",
            ),
            (
                "momentum_x",
                momentum[0],
                Dimension([1, 1, -1, 0, 0, 0, 0]),
                "kg*m/s",
            ),
            (
                "momentum_y",
                momentum[1],
                Dimension([1, 1, -1, 0, 0, 0, 0]),
                "kg*m/s",
            ),
            (
                "angular_momentum",
                angular,
                Dimension([2, 1, -1, 0, 0, 0, 0]),
                "kg*m^2/s",
            ),
            (
                "maximum_constraint_residual",
                posres,
                Dimension::LENGTH,
                "m",
            ),
            ("maximum_penetration", penetration, Dimension::LENGTH, "m"),
        ] {
            emit(id.into(), id.replace('_', " "), value, dimension, unit);
        }
        if values.len() > 256 {
            return Err(error("observation schema exceeds 256 channels"));
        }
        finite(values.iter().map(|v| v.value_si))?;
        Ok(ObservationSample {
            time_s,
            values,
            provenance: DataProvenance::Simulated,
        })
    }
}
fn geometry(length: f64) -> Result<()> {
    if !(1e-6..=1e6).contains(&length) {
        Err(error("geometry outside supported 1e-6..=1e6 m"))
    } else {
        Ok(())
    }
}
fn row_speed(j: SceneJacobian2d, state: &SceneState2d) -> f64 {
    std::iter::once(j.a)
        .chain(j.b)
        .map(|t| {
            dot(t.linear, state.bodies[t.body_index].velocity_m_s)
                + t.angular_m * state.bodies[t.body_index].angular_velocity_rad_s
        })
        .sum()
}
impl SceneDynamics2d for CompiledScene2d {
    fn masses(&self) -> &[SceneMass2d] {
        &self.masses
    }
    fn initial_state(&self) -> Result<SceneState2d> {
        Ok(SceneState2d {
            bodies: self
                .scene
                .bodies
                .iter()
                .map(|b| SceneBodyState2d {
                    id: b.id,
                    position_m: b.position_m,
                    angle_rad: b.angle_rad,
                    velocity_m_s: b.velocity_m_s,
                    angular_velocity_rad_s: b.angular_velocity_rad_s,
                })
                .collect(),
        })
    }
    fn validate_activation(
        &self,
        state: &SceneState2d,
        settings: &SceneSolverSettings2d,
    ) -> Result<()> {
        settings.validate()?;
        self.check_state(state)?;
        for row in self.rows(state)? {
            let speed = row_speed(row.jacobian, state);
            finite([speed])?;
            let invalid = match row.kind {
                SceneConstraintKind2d::Bilateral => {
                    row.gap_m.abs() > settings.position_tolerance_m
                        || speed.abs() > settings.velocity_tolerance_m_s
                }
                _ => row.gap_m < -settings.position_tolerance_m,
            };
            if invalid {
                return Err(error(format!(
                    "initial constraint {:?} violates authored position/velocity tolerances",
                    row.id
                )));
            }
        }
        self.observe(0.0, state)?;
        Ok(())
    }
    fn forces(&self, time_s: f64, state: &SceneState2d) -> Result<Vec<SceneWrench2d>> {
        self.check_state(state)?;
        if !time_s.is_finite() || time_s < 0.0 {
            return Err(error("invalid force time"));
        }
        let mut out: Vec<_> = self
            .scene
            .bodies
            .iter()
            .map(|b| SceneWrench2d {
                force_n: mul(self.scene.gravity_m_s2, b.mass_kg),
                torque_n_m: 0.0,
            })
            .collect();
        for f in &self.scene.forces {
            let i = self
                .scene
                .bodies
                .binary_search_by_key(&f.target, |b| b.id)
                .map_err(|_| error("missing force target"))?;
            out[i].force_n = add(out[i].force_n, f.force_n);
            out[i].torque_n_m += cross(
                rotate(f.local_application_point_m, state.bodies[i].angle_rad),
                f.force_n,
            );
        }
        for link in &self.scene.links {
            if let LinkKind2d::Spring {
                rest_length_m,
                stiffness_n_m,
                damping_n_s_m,
            } = link.kind
            {
                let (a, b, d, l) = self.link_geometry(link, state)?;
                let v = sub(b.velocity, a.velocity);
                let force = if l == 0.0 {
                    if rest_length_m > 0.0 {
                        return Err(error(format!(
                            "spring {} has coincident positive-rest anchors",
                            link.id.0
                        )));
                    }
                    mul(v, damping_n_s_m)
                } else {
                    let n = mul(d, 1.0 / l);
                    mul(
                        n,
                        stiffness_n_m * (l - rest_length_m) + damping_n_s_m * dot(v, n),
                    )
                };
                for (anchor, sign) in [(&a, 1.0), (&b, -1.0)] {
                    if let Some(i) = anchor.index {
                        let f = mul(force, sign);
                        out[i].force_n = add(out[i].force_n, f);
                        out[i].torque_n_m += cross(anchor.offset, f);
                    }
                }
            }
        }
        finite(
            out.iter()
                .flat_map(|w| [w.force_n[0], w.force_n[1], w.torque_n_m]),
        )?;
        Ok(out)
    }
    fn rows(&self, state: &SceneState2d) -> Result<Vec<SceneConstraintRow2d>> {
        self.check_state(state)?;
        let mut rows = Vec::new();
        for link in &self.scene.links {
            if matches!(link.kind, LinkKind2d::Spring { .. }) {
                continue;
            }
            let (a, b, d, l) = self.link_geometry(link, state)?;
            let id = SceneRowId2d {
                first: link.id,
                second: None,
                axis: 0,
            };
            match link.kind {
                LinkKind2d::Hinge => {
                    for (axis, gap) in d.into_iter().enumerate() {
                        let n = if axis == 0 { [1.0, 0.0] } else { [0.0, 1.0] };
                        rows.push(SceneConstraintRow2d {
                            id: SceneRowId2d {
                                axis: axis as u8,
                                ..id
                            },
                            gap_m: gap,
                            jacobian: self.jacobian(&a, &b, n)?,
                            kind: SceneConstraintKind2d::Bilateral,
                        });
                    }
                }
                LinkKind2d::Rod { length_m }
                | LinkKind2d::Thread {
                    maximum_length_m: length_m,
                } => {
                    if l == 0.0 {
                        return Err(error(format!(
                            "distance link {} has coincident anchors",
                            link.id.0
                        )));
                    }
                    let thread = matches!(link.kind, LinkKind2d::Thread { .. });
                    let sign = if thread { -1.0 } else { 1.0 };
                    rows.push(SceneConstraintRow2d {
                        id,
                        gap_m: sign * (l - length_m),
                        jacobian: self.jacobian(&a, &b, mul(d, sign / l))?,
                        kind: if thread {
                            SceneConstraintKind2d::Thread
                        } else {
                            SceneConstraintKind2d::Bilateral
                        },
                    });
                }
                _ => {}
            }
        }
        if self.scene.contact.enabled {
            for i in 0..self.scene.bodies.len() {
                for j in i + 1..self.scene.bodies.len() {
                    let (
                        BodyKind2d::UniformDisk { radius_m: ra },
                        BodyKind2d::UniformDisk { radius_m: rb },
                    ) = (self.scene.bodies[i].kind, self.scene.bodies[j].kind)
                    else {
                        continue;
                    };
                    if self.masses[i].inverse_mass_kg == 0.0
                        && self.masses[j].inverse_mass_kg == 0.0
                    {
                        continue;
                    }
                    let d = sub(state.bodies[j].position_m, state.bodies[i].position_m);
                    let l = norm(d);
                    if l == 0.0 {
                        return Err(error("contacting disk centres coincide"));
                    }
                    let n = mul(d, 1.0 / l);
                    let a = Anchor {
                        index: Some(i),
                        point: add(state.bodies[i].position_m, mul(n, ra)),
                        offset: mul(n, ra),
                        velocity: [0.0; 2],
                    };
                    let b = Anchor {
                        index: Some(j),
                        point: sub(state.bodies[j].position_m, mul(n, rb)),
                        offset: mul(n, -rb),
                        velocity: [0.0; 2],
                    };
                    rows.push(SceneConstraintRow2d {
                        id: SceneRowId2d {
                            first: self.scene.bodies[i].id,
                            second: Some(self.scene.bodies[j].id),
                            axis: 0,
                        },
                        gap_m: l - ra - rb,
                        jacobian: self.jacobian(&a, &b, n)?,
                        kind: SceneConstraintKind2d::DiskContact {
                            tangent: self.jacobian(&a, &b, [-n[1], n[0]])?,
                            restitution: self.scene.contact.restitution,
                            friction: self.scene.contact.friction,
                        },
                    });
                }
            }
        }
        for row in &rows {
            finite([row.gap_m])?;
            if let SceneConstraintKind2d::DiskContact { tangent, .. } = row.kind {
                for t in std::iter::once(tangent.a).chain(tangent.b) {
                    finite(t.linear.into_iter().chain([t.angular_m]))?;
                }
            }
            for t in std::iter::once(row.jacobian.a).chain(row.jacobian.b) {
                finite(t.linear.into_iter().chain([t.angular_m]))?;
            }
        }
        Ok(rows)
    }
    fn validate_motion(
        &self,
        from: &SceneState2d,
        trial: &SceneState2d,
        projected: &SceneState2d,
        tol: f64,
    ) -> Result<()> {
        self.check_state(from)?;
        self.check_state(trial)?;
        self.check_state(projected)?;
        let limit = self.scale_m * 0.25;
        for ((a, b), c) in from.bodies.iter().zip(&trial.bodies).zip(&projected.bodies) {
            if norm(sub(b.position_m, a.position_m)) > limit
                || norm(sub(c.position_m, b.position_m)) > limit
                || (b.angle_rad - a.angle_rad).abs() > 0.25
                || (c.angle_rad - b.angle_rad).abs() > 0.25
            {
                return Err(error(format!(
                    "body {} step/projection exceeds motion envelope; refine timestep/substeps",
                    a.id.0
                )));
            }
        }
        for (from, trial) in [(from, trial), (trial, projected)] {
            if self.scene.contact.enabled {
                for i in 0..from.bodies.len() {
                    for j in i + 1..from.bodies.len() {
                        let (
                            BodyKind2d::UniformDisk { radius_m: ra },
                            BodyKind2d::UniformDisk { radius_m: rb },
                        ) = (self.scene.bodies[i].kind, self.scene.bodies[j].kind)
                        else {
                            continue;
                        };
                        if self.masses[i].inverse_mass_kg == 0.0
                            && self.masses[j].inverse_mass_kg == 0.0
                        {
                            continue;
                        }
                        let a = sub(from.bodies[j].position_m, from.bodies[i].position_m);
                        let b = sub(trial.bodies[j].position_m, trial.bodies[i].position_m);
                        if dot(a, b) <= 0.0 {
                            return Err(error(
                                "disk normal reversed during trial; refine substeps",
                            ));
                        }
                        if norm(a) >= ra + rb - tol
                            && norm(b) >= ra + rb - tol
                            && segment_distance(a, b) < ra + rb - tol
                        {
                            return Err(error("unresolved disk pass-through; refine substeps"));
                        }
                    }
                }
            }
            for link in &self.scene.links {
                if matches!(link.kind, LinkKind2d::Hinge) {
                    continue;
                }
                let (_, _, a, la) = self.link_geometry(link, from)?;
                let (_, _, b, lb) = self.link_geometry(link, trial)?;
                if la > 0.0 && lb > 0.0 && dot(a, b) <= 0.0 && segment_distance(a, b) <= tol {
                    return Err(error(format!(
                        "link {} direction crossed coincidence; refine substeps",
                        link.id.0
                    )));
                }
            }
        }
        Ok(())
    }
}
fn supported_offset(value: [f64; 2]) -> Result<()> {
    if value.into_iter().any(|x| !x.is_finite() || x.abs() > 1e6) {
        Err(error(
            "anchor/application position outside supported +/-1e6 m",
        ))
    } else {
        Ok(())
    }
}
fn segment_distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = sub(b, a);
    let den = dot(d, d);
    if den == 0.0 {
        norm(a)
    } else {
        norm(add(a, mul(d, (-dot(a, d) / den).clamp(0.0, 1.0))))
    }
}
