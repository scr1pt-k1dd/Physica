//! Bounded planar scene authoring contracts, independent of runtime state.
//!
//! Coordinates use an inertial Cartesian frame, with positive angles measured
//! counterclockwise. All physical values are canonical SI `f64` values; field
//! suffixes state their units. Persistence must also attach explicit dimension
//! and unit metadata. These types do not calculate forces, inertia, contacts or
//! evolved positions, and a valid draft is not necessarily an activatable run.

use std::collections::{BTreeMap, BTreeSet};

use crate::{PhysicsError, Result};

/// Stable scene-wide identity. Zero is invalid; IDs are not vector indices.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EntityId(pub u64);

/// Authored initial conditions and interactions for a bounded planar scene.
///
/// Entity IDs share one namespace across bodies, links and applied forces.
/// Empty scenes are valid drafts. Runtime compilation must separately validate
/// initial constraint consistency, geometry and numerical suitability.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene2d {
    pub bodies: Vec<Body2d>,
    pub links: Vec<Link2d>,
    pub forces: Vec<AppliedForce2d>,
    /// Constant gravitational acceleration in the inertial world frame, m/s².
    pub gravity_m_s2: [f64; 2],
    pub contact: ContactSettings2d,
}

impl Default for Scene2d {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            links: Vec::new(),
            forces: Vec::new(),
            gravity_m_s2: [0.0, -9.81],
            contact: ContactSettings2d::default(),
        }
    }
}

/// Initial body properties, distinct from any evolved body state.
#[derive(Clone, Debug, PartialEq)]
pub struct Body2d {
    pub id: EntityId,
    pub label: String,
    pub kind: BodyKind2d,
    pub motion: BodyMotion2d,
    /// Positive inertial mass in kilograms, also retained for fixed bodies.
    pub mass_kg: f64,
    pub position_m: [f64; 2],
    pub velocity_m_s: [f64; 2],
    /// Counterclockwise angle in radians; zero for a point mass.
    pub angle_rad: f64,
    /// Angular velocity in radians/second; zero for a point or fixed body.
    pub angular_velocity_rad_s: f64,
}

/// Supported authored geometries. Point masses have no contact surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyKind2d {
    PointMass,
    /// Uniform planar rigid disk; its physical mass properties belong to models.
    UniformDisk {
        radius_m: f64,
    },
}

/// Fixed bodies retain their authored pose and must have zero initial velocity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyMotion2d {
    Dynamic,
    Fixed,
}

/// A world-fixed position or an attachment in a body's local Cartesian frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Anchor2d {
    World {
        position_m: [f64; 2],
    },
    Body {
        body: EntityId,
        /// Metres relative to the body's centre; zero for a point mass.
        local_position_m: [f64; 2],
    },
}

/// Mechanical meaning of a link; actual equations are owned by physical models.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinkKind2d {
    Spring {
        rest_length_m: f64,
        stiffness_n_m: f64,
        damping_n_s_m: f64,
    },
    /// Bilateral fixed anchor separation.
    Rod { length_m: f64 },
    /// Unilateral maximum anchor separation; carries tension, not compression.
    Thread { maximum_length_m: f64 },
    /// Coincident world anchor positions with free relative rotation.
    Hinge,
}

/// A link between two distinct bodies, or between a body and the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Link2d {
    pub id: EntityId,
    pub label: String,
    pub a: Anchor2d,
    pub b: Anchor2d,
    pub kind: LinkKind2d,
}

/// Constant force in the inertial world frame, applied at a body-local point.
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedForce2d {
    pub id: EntityId,
    pub label: String,
    pub target: EntityId,
    /// Metres relative to the body's centre; zero for a point mass.
    pub local_application_point_m: [f64; 2],
    pub force_n: [f64; 2],
}

/// Dimensionless scene-wide contact coefficients; no contact algorithm implied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactSettings2d {
    pub enabled: bool,
    /// Normal restitution coefficient in [0, 1].
    pub restitution: f64,
    /// Nonnegative Coulomb friction coefficient.
    pub friction: f64,
}

impl Default for ContactSettings2d {
    fn default() -> Self {
        Self {
            enabled: true,
            restitution: 1.0,
            friction: 0.0,
        }
    }
}

impl Scene2d {
    pub const MAX_BODIES: usize = 16;
    pub const MAX_LINKS: usize = 16;
    pub const MAX_FORCES: usize = 32;
    /// UTF-8 bytes per authored entity label, not character count.
    pub const MAX_LABEL_BYTES: usize = 128;

    /// A simulated authoring example: a disk suspended from a fixed point by a
    /// spring. These are initial conditions, not a saved simulation checkpoint.
    pub fn demo() -> Self {
        Self {
            bodies: vec![
                Body2d {
                    id: EntityId(1),
                    label: "Fixed point".into(),
                    kind: BodyKind2d::PointMass,
                    motion: BodyMotion2d::Fixed,
                    mass_kg: 1.0,
                    position_m: [0.0, 1.0],
                    velocity_m_s: [0.0, 0.0],
                    angle_rad: 0.0,
                    angular_velocity_rad_s: 0.0,
                },
                Body2d {
                    id: EntityId(2),
                    label: "Suspended disk".into(),
                    kind: BodyKind2d::UniformDisk { radius_m: 0.2 },
                    motion: BodyMotion2d::Dynamic,
                    mass_kg: 1.0,
                    position_m: [0.0, 0.0],
                    velocity_m_s: [0.0, 0.0],
                    angle_rad: 0.0,
                    angular_velocity_rad_s: 0.0,
                },
            ],
            links: vec![Link2d {
                id: EntityId(3),
                label: "Suspension spring".into(),
                a: Anchor2d::Body {
                    body: EntityId(1),
                    local_position_m: [0.0, 0.0],
                },
                b: Anchor2d::Body {
                    body: EntityId(2),
                    local_position_m: [0.0, 0.0],
                },
                kind: LinkKind2d::Spring {
                    rest_length_m: 1.0,
                    stiffness_n_m: 20.0,
                    damping_n_s_m: 0.0,
                },
            }],
            ..Self::default()
        }
    }

    /// Check bounded structure, IDs/references, finite values and SI domains.
    ///
    /// This does not evaluate initial contact/constraint geometry, inertia,
    /// force laws or solver compatibility. A physics compiler must perform
    /// those checks transactionally before activating an authored draft.
    pub fn validate(&self) -> Result<()> {
        for (count, maximum, kind) in [
            (self.bodies.len(), Self::MAX_BODIES, "bodies"),
            (self.links.len(), Self::MAX_LINKS, "links"),
            (self.forces.len(), Self::MAX_FORCES, "applied forces"),
        ] {
            if count > maximum {
                return Err(invalid(format!(
                    "{kind} count {count} exceeds maximum {maximum}"
                )));
            }
        }
        finite_vector("gravity_m_s2", self.gravity_m_s2)?;
        if !self.contact.restitution.is_finite() || !(0.0..=1.0).contains(&self.contact.restitution)
        {
            return Err(invalid("contact restitution must be finite and in [0, 1]"));
        }
        nonnegative("contact friction", self.contact.friction)?;

        let mut ids = BTreeSet::new();
        let mut bodies = BTreeMap::new();
        for body in &self.bodies {
            let context = format!("body {}", body.id.0);
            entity(&mut ids, body.id, &body.label, &context)?;
            positive(&format!("{context} mass_kg"), body.mass_kg)?;
            finite_vector(&format!("{context} position_m"), body.position_m)?;
            finite_vector(&format!("{context} velocity_m_s"), body.velocity_m_s)?;
            finite(&format!("{context} angle_rad"), body.angle_rad)?;
            finite(
                &format!("{context} angular_velocity_rad_s"),
                body.angular_velocity_rad_s,
            )?;
            match body.kind {
                BodyKind2d::PointMass => {
                    if body.angle_rad != 0.0 || body.angular_velocity_rad_s != 0.0 {
                        return Err(invalid(format!(
                            "{context} is a point mass and must have zero angle/angular velocity"
                        )));
                    }
                }
                BodyKind2d::UniformDisk { radius_m } => {
                    positive(&format!("{context} radius_m"), radius_m)?;
                }
            }
            if body.motion == BodyMotion2d::Fixed
                && (body.velocity_m_s != [0.0, 0.0] || body.angular_velocity_rad_s != 0.0)
            {
                return Err(invalid(format!(
                    "{context} is fixed and must have zero linear/angular velocity"
                )));
            }
            bodies.insert(body.id, body);
        }

        for link in &self.links {
            let context = format!("link {}", link.id.0);
            entity(&mut ids, link.id, &link.label, &context)?;
            let a = validate_anchor(&link.a, &bodies, &format!("{context} anchor a"))?;
            let b = validate_anchor(&link.b, &bodies, &format!("{context} anchor b"))?;
            match (a, b) {
                (None, None) => {
                    return Err(invalid(format!("{context} cannot connect world to world")));
                }
                (Some(a), Some(b)) if a == b => {
                    return Err(invalid(format!(
                        "{context} cannot connect body {} to itself",
                        a.0
                    )));
                }
                _ => {}
            }
            match link.kind {
                LinkKind2d::Spring {
                    rest_length_m,
                    stiffness_n_m,
                    damping_n_s_m,
                } => {
                    nonnegative(&format!("{context} rest_length_m"), rest_length_m)?;
                    positive(&format!("{context} stiffness_n_m"), stiffness_n_m)?;
                    nonnegative(&format!("{context} damping_n_s_m"), damping_n_s_m)?;
                }
                LinkKind2d::Rod { length_m } => {
                    positive(&format!("{context} length_m"), length_m)?;
                }
                LinkKind2d::Thread { maximum_length_m } => {
                    positive(&format!("{context} maximum_length_m"), maximum_length_m)?;
                }
                LinkKind2d::Hinge => {}
            }
        }

        for force in &self.forces {
            let context = format!("applied force {}", force.id.0);
            entity(&mut ids, force.id, &force.label, &context)?;
            finite_vector(&format!("{context} force_n"), force.force_n)?;
            finite_vector(
                &format!("{context} local_application_point_m"),
                force.local_application_point_m,
            )?;
            let target = bodies.get(&force.target).ok_or_else(|| {
                invalid(format!(
                    "{context} references missing body {}",
                    force.target.0
                ))
            })?;
            if target.kind == BodyKind2d::PointMass && force.local_application_point_m != [0.0, 0.0]
            {
                return Err(invalid(format!(
                    "{context} targets point mass {} and must act at its centre",
                    force.target.0
                )));
            }
        }
        Ok(())
    }
}

fn invalid(reason: impl Into<String>) -> PhysicsError {
    PhysicsError::Model(format!("scene validation: {}", reason.into()))
}

fn entity(ids: &mut BTreeSet<EntityId>, id: EntityId, label: &str, context: &str) -> Result<()> {
    if id.0 == 0 {
        return Err(invalid(format!("{context} ID must be nonzero")));
    }
    if !ids.insert(id) {
        return Err(invalid(format!("{context} duplicates scene ID {}", id.0)));
    }
    if label.len() > Scene2d::MAX_LABEL_BYTES {
        return Err(invalid(format!(
            "{context} label exceeds {} UTF-8 bytes",
            Scene2d::MAX_LABEL_BYTES
        )));
    }
    Ok(())
}

fn finite(context: &str, value: f64) -> Result<()> {
    if !value.is_finite() {
        return Err(invalid(format!("{context} must be finite")));
    }
    Ok(())
}

fn finite_vector(context: &str, values: [f64; 2]) -> Result<()> {
    for (index, value) in values.into_iter().enumerate() {
        finite(&format!("{context}[{index}]"), value)?;
    }
    Ok(())
}

fn positive(context: &str, value: f64) -> Result<()> {
    if !value.is_finite() || value <= 0.0 {
        return Err(invalid(format!("{context} must be finite and positive")));
    }
    Ok(())
}

fn nonnegative(context: &str, value: f64) -> Result<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(invalid(format!("{context} must be finite and nonnegative")));
    }
    Ok(())
}

fn validate_anchor(
    anchor: &Anchor2d,
    bodies: &BTreeMap<EntityId, &Body2d>,
    context: &str,
) -> Result<Option<EntityId>> {
    match anchor {
        Anchor2d::World { position_m } => {
            finite_vector(&format!("{context} position_m"), *position_m)?;
            Ok(None)
        }
        Anchor2d::Body {
            body,
            local_position_m,
        } => {
            finite_vector(&format!("{context} local_position_m"), *local_position_m)?;
            let target = bodies
                .get(body)
                .ok_or_else(|| invalid(format!("{context} references missing body {}", body.0)))?;
            if target.kind == BodyKind2d::PointMass && *local_position_m != [0.0, 0.0] {
                return Err(invalid(format!(
                    "{context} on point mass {} must be at its centre",
                    body.0
                )));
            }
            Ok(Some(*body))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene_with_force() -> Scene2d {
        let mut scene = Scene2d::demo();
        scene.forces.push(AppliedForce2d {
            id: EntityId(4),
            label: "Applied force".into(),
            target: EntityId(2),
            local_application_point_m: [0.1, 0.0],
            force_n: [1.0, 0.0],
        });
        scene
    }

    fn rejected(scene: &Scene2d, context: &str) {
        let error = scene.validate().expect_err(context).to_string();
        assert!(error.contains("scene validation"), "{context}: {error}");
    }

    #[test]
    fn default_demo_and_all_link_kinds_are_valid_authored_drafts() {
        let empty = Scene2d::default();
        assert!(empty.bodies.is_empty());
        empty.validate().expect("empty draft");
        let mut scene = scene_with_force();
        scene.validate().expect("simulated demo");
        for kind in [
            LinkKind2d::Spring {
                rest_length_m: 0.0,
                stiffness_n_m: 1.0,
                damping_n_s_m: 0.0,
            },
            LinkKind2d::Rod { length_m: 2.0 },
            LinkKind2d::Thread {
                maximum_length_m: 0.5,
            },
            LinkKind2d::Hinge,
        ] {
            scene.links[0].kind = kind;
            // These initial hard constraints are intentionally inconsistent.
            // Their geometric satisfaction belongs to physical compilation.
            scene.validate().expect("authored kind/domain");
        }
        scene.links[0].a = Anchor2d::World {
            position_m: [1.0, 2.0],
        };
        scene.validate().expect("world-to-body link");
    }

    #[test]
    fn zero_and_duplicate_ids_are_rejected_across_all_entity_kinds() {
        let valid = scene_with_force();
        for change in [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (1, 1),
            (2, 1),
            (3, 1),
            (3, 3),
        ] {
            let mut scene = valid.clone();
            match change.0 {
                0 => scene.bodies[0].id = EntityId(change.1),
                1 => scene.bodies[1].id = EntityId(change.1),
                2 => scene.links[0].id = EntityId(change.1),
                _ => scene.forces[0].id = EntityId(change.1),
            }
            rejected(&scene, "zero/duplicate ID");
        }
    }

    #[test]
    fn dangling_self_and_world_only_links_are_rejected() {
        let valid = scene_with_force();
        let mut scene = valid.clone();
        scene.links[0].b = Anchor2d::Body {
            body: EntityId(99),
            local_position_m: [0.0, 0.0],
        };
        let error = scene.validate().expect_err("dangling anchor").to_string();
        assert!(error.contains("link 3 anchor b"));
        assert!(error.contains("missing body 99"));
        scene = valid.clone();
        scene.forces[0].target = EntityId(99);
        rejected(&scene, "dangling force");
        scene = valid.clone();
        scene.links[0].b = scene.links[0].a.clone();
        rejected(&scene, "self link");
        scene.links[0].a = Anchor2d::World {
            position_m: [0.0, 0.0],
        };
        scene.links[0].b = Anchor2d::World {
            position_m: [1.0, 0.0],
        };
        rejected(&scene, "world-only link");
    }

    #[test]
    fn points_cannot_rotate_or_have_offcentre_attachments_and_fixed_bodies_cannot_move() {
        let valid = scene_with_force();
        let mut scene = valid.clone();
        scene.bodies[0].angle_rad = 0.1;
        rejected(&scene, "point angle");
        scene = valid.clone();
        scene.bodies[0].angular_velocity_rad_s = 0.1;
        rejected(&scene, "point angular velocity");
        scene = valid.clone();
        scene.links[0].a = Anchor2d::Body {
            body: EntityId(1),
            local_position_m: [0.1, 0.0],
        };
        rejected(&scene, "point off-centre anchor");
        scene = valid.clone();
        scene.forces[0].target = EntityId(1);
        rejected(&scene, "point off-centre force");
        scene.forces[0].local_application_point_m = [0.0, -0.0];
        scene.validate().expect("point-centred force");
        for (velocity, angular_velocity) in [([1.0, 0.0], 0.0), ([0.0, 0.0], 0.1)] {
            scene = valid.clone();
            scene.bodies[1].motion = BodyMotion2d::Fixed;
            scene.bodies[1].velocity_m_s = velocity;
            scene.bodies[1].angular_velocity_rad_s = angular_velocity;
            rejected(&scene, "moving fixed disk");
        }
    }

    #[test]
    fn nonfinite_authored_scalars_and_vectors_are_rejected() {
        let changes: &[fn(&mut Scene2d, f64)] = &[
            |s, x| s.gravity_m_s2[0] = x,
            |s, x| s.gravity_m_s2[1] = x,
            |s, x| s.contact.restitution = x,
            |s, x| s.contact.friction = x,
            |s, x| s.bodies[1].mass_kg = x,
            |s, x| s.bodies[1].position_m[0] = x,
            |s, x| s.bodies[1].position_m[1] = x,
            |s, x| s.bodies[1].velocity_m_s[0] = x,
            |s, x| s.bodies[1].velocity_m_s[1] = x,
            |s, x| s.bodies[1].angle_rad = x,
            |s, x| s.bodies[1].angular_velocity_rad_s = x,
            |s, x| s.bodies[1].kind = BodyKind2d::UniformDisk { radius_m: x },
            |s, x| {
                s.links[0].a = Anchor2d::World {
                    position_m: [0.0, x],
                }
            },
            |s, x| {
                s.links[0].b = Anchor2d::Body {
                    body: EntityId(2),
                    local_position_m: [x, 0.0],
                }
            },
            |s, x| {
                s.links[0].kind = LinkKind2d::Spring {
                    rest_length_m: x,
                    stiffness_n_m: 1.0,
                    damping_n_s_m: 0.0,
                }
            },
            |s, x| {
                s.links[0].kind = LinkKind2d::Spring {
                    rest_length_m: 1.0,
                    stiffness_n_m: x,
                    damping_n_s_m: 0.0,
                }
            },
            |s, x| {
                s.links[0].kind = LinkKind2d::Spring {
                    rest_length_m: 1.0,
                    stiffness_n_m: 1.0,
                    damping_n_s_m: x,
                }
            },
            |s, x| s.links[0].kind = LinkKind2d::Rod { length_m: x },
            |s, x| {
                s.links[0].kind = LinkKind2d::Thread {
                    maximum_length_m: x,
                }
            },
            |s, x| s.forces[0].local_application_point_m[0] = x,
            |s, x| s.forces[0].local_application_point_m[1] = x,
            |s, x| s.forces[0].force_n[0] = x,
            |s, x| s.forces[0].force_n[1] = x,
        ];
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for (index, change) in changes.iter().enumerate() {
                let mut scene = scene_with_force();
                change(&mut scene, invalid);
                rejected(&scene, &format!("nonfinite field {index}"));
            }
        }
    }

    #[test]
    fn positive_nonnegative_and_contact_coefficient_domains_are_enforced() {
        for invalid in [0.0, -1.0] {
            let mut scene = scene_with_force();
            scene.bodies[1].mass_kg = invalid;
            rejected(&scene, "nonpositive mass");
            scene = scene_with_force();
            scene.bodies[1].kind = BodyKind2d::UniformDisk { radius_m: invalid };
            rejected(&scene, "nonpositive disk radius");
            for kind in [
                LinkKind2d::Spring {
                    rest_length_m: 1.0,
                    stiffness_n_m: invalid,
                    damping_n_s_m: 0.0,
                },
                LinkKind2d::Rod { length_m: invalid },
                LinkKind2d::Thread {
                    maximum_length_m: invalid,
                },
            ] {
                scene = scene_with_force();
                scene.links[0].kind = kind;
                rejected(&scene, "nonpositive link parameter");
            }
        }
        for kind in [
            LinkKind2d::Spring {
                rest_length_m: -1.0,
                stiffness_n_m: 1.0,
                damping_n_s_m: 0.0,
            },
            LinkKind2d::Spring {
                rest_length_m: 1.0,
                stiffness_n_m: 1.0,
                damping_n_s_m: -1.0,
            },
        ] {
            let mut scene = scene_with_force();
            scene.links[0].kind = kind;
            rejected(&scene, "negative spring parameter");
        }
        for restitution in [-0.1, 1.1] {
            let mut scene = scene_with_force();
            scene.contact.restitution = restitution;
            rejected(&scene, "restitution outside [0,1]");
        }
        let mut scene = scene_with_force();
        scene.contact.friction = -0.1;
        rejected(&scene, "negative friction");
        for restitution in [0.0, 1.0] {
            scene.contact = ContactSettings2d {
                enabled: false,
                restitution,
                friction: 0.0,
            };
            scene.validate().expect("material boundary");
        }
    }

    #[test]
    fn counts_and_utf8_byte_labels_accept_boundaries_and_reject_overflow() {
        let mut scene = scene_with_force();
        while scene.bodies.len() < Scene2d::MAX_BODIES {
            let mut body = scene.bodies[1].clone();
            body.id = EntityId(100 + scene.bodies.len() as u64);
            scene.bodies.push(body);
        }
        while scene.links.len() < Scene2d::MAX_LINKS {
            let mut link = scene.links[0].clone();
            link.id = EntityId(200 + scene.links.len() as u64);
            scene.links.push(link);
        }
        while scene.forces.len() < Scene2d::MAX_FORCES {
            let mut force = scene.forces[0].clone();
            force.id = EntityId(300 + scene.forces.len() as u64);
            scene.forces.push(force);
        }
        let label = "я".repeat(64);
        assert_eq!(label.len(), Scene2d::MAX_LABEL_BYTES);
        scene.bodies[0].label = label.clone();
        scene.links[0].label = label.clone();
        scene.forces[0].label = label;
        scene.validate().expect("exact size/count limits");
        for group in 0..3 {
            let mut oversized = scene.clone();
            match group {
                0 => oversized.bodies.push(scene.bodies[0].clone()),
                1 => oversized.links.push(scene.links[0].clone()),
                _ => oversized.forces.push(scene.forces[0].clone()),
            }
            let error = oversized
                .validate()
                .expect_err("count overflow")
                .to_string();
            assert!(error.contains("exceeds maximum"), "{error}");
            let mut long_label = scene.clone();
            match group {
                0 => long_label.bodies[0].label.push('я'),
                1 => long_label.links[0].label.push('я'),
                _ => long_label.forces[0].label.push('я'),
            }
            rejected(&long_label, "UTF-8 byte length");
        }
    }
}
