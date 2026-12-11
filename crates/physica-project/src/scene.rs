//! Private schema-3 SI DTOs. Domain values stay in core; no physics is evaluated.
use physica_core::{
    Anchor2d, AppliedForce2d, Body2d, BodyKind2d, BodyMotion2d, ContactSettings2d, Dimension,
    EntityId, Link2d, LinkKind2d, ParameterValue, PhysicsError, Result, Scene2d,
};
use serde::{Deserialize, Serialize};

pub(crate) fn invalid(reason: impl Into<String>) -> PhysicsError {
    PhysicsError::Model(format!("scene document: {}", reason.into()))
}

pub(crate) fn scalar(value_si: f64, dimension: Dimension, unit: &str) -> ParameterValue {
    ParameterValue {
        value_si,
        dimension,
        unit: unit.into(),
    }
}

pub(crate) fn read_scalar(
    value: ParameterValue,
    dimension: Dimension,
    unit: &str,
    field: &str,
) -> Result<f64> {
    if !value.value_si.is_finite() || value.dimension != dimension || value.unit != unit {
        return Err(invalid(format!(
            "{field} requires finite canonical {unit} with dimension {:?}",
            dimension.0
        )));
    }
    Ok(value.value_si)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VectorQuantity {
    value_si: [f64; 2],
    dimension: Dimension,
    unit: String,
}
impl VectorQuantity {
    fn new(value_si: [f64; 2], dimension: Dimension, unit: &str) -> Self {
        Self {
            value_si,
            dimension,
            unit: unit.into(),
        }
    }
    fn read(self, dimension: Dimension, unit: &str, field: &str) -> Result<[f64; 2]> {
        if self.value_si.iter().any(|x| !x.is_finite())
            || self.dimension != dimension
            || self.unit != unit
        {
            return Err(invalid(format!(
                "{field} requires finite canonical {unit} with dimension {:?}",
                dimension.0
            )));
        }
        Ok(self.value_si)
    }
}
const FORCE: Dimension = Dimension([1, 1, -2, 0, 0, 0, 0]);
const STIFFNESS: Dimension = Dimension([0, 1, -2, 0, 0, 0, 0]);
const DAMPING: Dimension = Dimension([0, 1, -1, 0, 0, 0, 0]);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SceneDto {
    bodies: Vec<BodyDto>,
    links: Vec<LinkDto>,
    forces: Vec<ForceDto>,
    gravity: VectorQuantity,
    contact: ContactDto,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyDto {
    id: u64,
    label: String,
    kind: ShapeDto,
    motion: MotionDto,
    mass: ParameterValue,
    position: VectorQuantity,
    velocity: VectorQuantity,
    angle: ParameterValue,
    angular_velocity: ParameterValue,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ShapeDto {
    PointMass {},
    UniformDisk { radius: ParameterValue },
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MotionDto {
    Dynamic,
    Fixed,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum AnchorDto {
    World {
        position: VectorQuantity,
    },
    Body {
        body: u64,
        local_position: VectorQuantity,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum LinkKindDto {
    Spring {
        rest_length: ParameterValue,
        stiffness: ParameterValue,
        damping: ParameterValue,
    },
    Rod {
        length: ParameterValue,
    },
    Thread {
        maximum_length: ParameterValue,
    },
    Hinge {},
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkDto {
    id: u64,
    label: String,
    a: AnchorDto,
    b: AnchorDto,
    kind: LinkKindDto,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ForceDto {
    id: u64,
    label: String,
    target: u64,
    local_application_point: VectorQuantity,
    force: VectorQuantity,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactDto {
    enabled: bool,
    restitution: ParameterValue,
    friction: ParameterValue,
}

impl From<&Anchor2d> for AnchorDto {
    fn from(value: &Anchor2d) -> Self {
        match value {
            Anchor2d::World { position_m } => Self::World {
                position: VectorQuantity::new(*position_m, Dimension::LENGTH, "m"),
            },
            Anchor2d::Body {
                body,
                local_position_m,
            } => Self::Body {
                body: body.0,
                local_position: VectorQuantity::new(*local_position_m, Dimension::LENGTH, "m"),
            },
        }
    }
}
impl AnchorDto {
    fn domain(self) -> Result<Anchor2d> {
        Ok(match self {
            Self::World { position } => Anchor2d::World {
                position_m: position.read(Dimension::LENGTH, "m", "world anchor")?,
            },
            Self::Body {
                body,
                local_position,
            } => Anchor2d::Body {
                body: EntityId(body),
                local_position_m: local_position.read(Dimension::LENGTH, "m", "local anchor")?,
            },
        })
    }
}
impl From<&Scene2d> for SceneDto {
    fn from(scene: &Scene2d) -> Self {
        Self {
            gravity: VectorQuantity::new(scene.gravity_m_s2, Dimension::acceleration(), "m/s^2"),
            contact: ContactDto {
                enabled: scene.contact.enabled,
                restitution: scalar(scene.contact.restitution, Dimension::DIMENSIONLESS, "1"),
                friction: scalar(scene.contact.friction, Dimension::DIMENSIONLESS, "1"),
            },
            bodies: scene
                .bodies
                .iter()
                .map(|b| BodyDto {
                    id: b.id.0,
                    label: b.label.clone(),
                    kind: match b.kind {
                        BodyKind2d::PointMass => ShapeDto::PointMass {},
                        BodyKind2d::UniformDisk { radius_m } => ShapeDto::UniformDisk {
                            radius: scalar(radius_m, Dimension::LENGTH, "m"),
                        },
                    },
                    motion: match b.motion {
                        BodyMotion2d::Dynamic => MotionDto::Dynamic,
                        BodyMotion2d::Fixed => MotionDto::Fixed,
                    },
                    mass: scalar(b.mass_kg, Dimension::MASS, "kg"),
                    position: VectorQuantity::new(b.position_m, Dimension::LENGTH, "m"),
                    velocity: VectorQuantity::new(b.velocity_m_s, Dimension::velocity(), "m/s"),
                    angle: scalar(b.angle_rad, Dimension::DIMENSIONLESS, "rad"),
                    angular_velocity: scalar(
                        b.angular_velocity_rad_s,
                        Dimension::inverse_time(),
                        "rad/s",
                    ),
                })
                .collect(),
            links: scene
                .links
                .iter()
                .map(|l| LinkDto {
                    id: l.id.0,
                    label: l.label.clone(),
                    a: (&l.a).into(),
                    b: (&l.b).into(),
                    kind: match l.kind {
                        LinkKind2d::Spring {
                            rest_length_m,
                            stiffness_n_m,
                            damping_n_s_m,
                        } => LinkKindDto::Spring {
                            rest_length: scalar(rest_length_m, Dimension::LENGTH, "m"),
                            stiffness: scalar(stiffness_n_m, STIFFNESS, "N/m"),
                            damping: scalar(damping_n_s_m, DAMPING, "N*s/m"),
                        },
                        LinkKind2d::Rod { length_m } => LinkKindDto::Rod {
                            length: scalar(length_m, Dimension::LENGTH, "m"),
                        },
                        LinkKind2d::Thread { maximum_length_m } => LinkKindDto::Thread {
                            maximum_length: scalar(maximum_length_m, Dimension::LENGTH, "m"),
                        },
                        LinkKind2d::Hinge => LinkKindDto::Hinge {},
                    },
                })
                .collect(),
            forces: scene
                .forces
                .iter()
                .map(|f| ForceDto {
                    id: f.id.0,
                    label: f.label.clone(),
                    target: f.target.0,
                    local_application_point: VectorQuantity::new(
                        f.local_application_point_m,
                        Dimension::LENGTH,
                        "m",
                    ),
                    force: VectorQuantity::new(f.force_n, FORCE, "N"),
                })
                .collect(),
        }
    }
}
impl SceneDto {
    pub(crate) fn domain(self) -> Result<Scene2d> {
        if self.bodies.len() > Scene2d::MAX_BODIES
            || self.links.len() > Scene2d::MAX_LINKS
            || self.forces.len() > Scene2d::MAX_FORCES
        {
            return Err(invalid("entity counts exceed scene bounds"));
        }
        let scene = Scene2d {
            gravity_m_s2: self
                .gravity
                .read(Dimension::acceleration(), "m/s^2", "gravity")?,
            contact: ContactSettings2d {
                enabled: self.contact.enabled,
                restitution: read_scalar(
                    self.contact.restitution,
                    Dimension::DIMENSIONLESS,
                    "1",
                    "restitution",
                )?,
                friction: read_scalar(
                    self.contact.friction,
                    Dimension::DIMENSIONLESS,
                    "1",
                    "friction",
                )?,
            },
            bodies: self
                .bodies
                .into_iter()
                .map(|b| {
                    Ok(Body2d {
                        id: EntityId(b.id),
                        label: b.label,
                        kind: match b.kind {
                            ShapeDto::PointMass {} => BodyKind2d::PointMass,
                            ShapeDto::UniformDisk { radius } => BodyKind2d::UniformDisk {
                                radius_m: read_scalar(
                                    radius,
                                    Dimension::LENGTH,
                                    "m",
                                    "disk radius",
                                )?,
                            },
                        },
                        motion: match b.motion {
                            MotionDto::Dynamic => BodyMotion2d::Dynamic,
                            MotionDto::Fixed => BodyMotion2d::Fixed,
                        },
                        mass_kg: read_scalar(b.mass, Dimension::MASS, "kg", "body mass")?,
                        position_m: b.position.read(Dimension::LENGTH, "m", "body position")?,
                        velocity_m_s: b.velocity.read(
                            Dimension::velocity(),
                            "m/s",
                            "body velocity",
                        )?,
                        angle_rad: read_scalar(
                            b.angle,
                            Dimension::DIMENSIONLESS,
                            "rad",
                            "body angle",
                        )?,
                        angular_velocity_rad_s: read_scalar(
                            b.angular_velocity,
                            Dimension::inverse_time(),
                            "rad/s",
                            "angular velocity",
                        )?,
                    })
                })
                .collect::<Result<_>>()?,
            links: self
                .links
                .into_iter()
                .map(|l| {
                    Ok(Link2d {
                        id: EntityId(l.id),
                        label: l.label,
                        a: l.a.domain()?,
                        b: l.b.domain()?,
                        kind: match l.kind {
                            LinkKindDto::Spring {
                                rest_length,
                                stiffness,
                                damping,
                            } => LinkKind2d::Spring {
                                rest_length_m: read_scalar(
                                    rest_length,
                                    Dimension::LENGTH,
                                    "m",
                                    "spring rest length",
                                )?,
                                stiffness_n_m: read_scalar(
                                    stiffness,
                                    STIFFNESS,
                                    "N/m",
                                    "spring stiffness",
                                )?,
                                damping_n_s_m: read_scalar(
                                    damping,
                                    DAMPING,
                                    "N*s/m",
                                    "spring damping",
                                )?,
                            },
                            LinkKindDto::Rod { length } => LinkKind2d::Rod {
                                length_m: read_scalar(
                                    length,
                                    Dimension::LENGTH,
                                    "m",
                                    "rod length",
                                )?,
                            },
                            LinkKindDto::Thread { maximum_length } => LinkKind2d::Thread {
                                maximum_length_m: read_scalar(
                                    maximum_length,
                                    Dimension::LENGTH,
                                    "m",
                                    "thread length",
                                )?,
                            },
                            LinkKindDto::Hinge {} => LinkKind2d::Hinge,
                        },
                    })
                })
                .collect::<Result<_>>()?,
            forces: self
                .forces
                .into_iter()
                .map(|f| {
                    Ok(AppliedForce2d {
                        id: EntityId(f.id),
                        label: f.label,
                        target: EntityId(f.target),
                        local_application_point_m: f.local_application_point.read(
                            Dimension::LENGTH,
                            "m",
                            "force application point",
                        )?,
                        force_n: f.force.read(FORCE, "N", "applied force")?,
                    })
                })
                .collect::<Result<_>>()?,
        };
        scene.validate()?;
        Ok(scene)
    }
}
