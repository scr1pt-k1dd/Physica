# Approved planar scene authoring and document contract

Integration owner: Agent00. Approved 2026-12-11 following independent
`v02-review-followup.md`. This reconciles the retained numerics and mechanics
proposals. Approval is a technical integration decision under the user's
autonomous-development authorization, not a user approval request.

## Domain baseline

Approve `67c41af` authored types in core: Scene2d, EntityId, points/uniform disks,
fixed/dynamic motion, world/body-local anchors, spring/rod/thread/hinge links,
constant world force at a local point and scene-wide restitution/friction.
Bounds: 16 bodies, 16 links, 32 forces, 128 UTF-8 label bytes. IDs are nonzero
and globally unique. Canonical SI f64 fields with unit suffixes remain domain
values; serialized values MUST carry dimension/unit metadata. Points have no
contact radius/rotation and allow only centre anchors. Empty drafts are valid.
Rectangles, free torque and per-body material overrides are outside this initial
contract; disk rotation/off-centre forces are real mechanical requirements.
No geometry/forces/engine code belongs in core authoring validation.

Core is structurally validated only. Runtime activation additionally checks
finite derived inertia/forces/transforms, initial position/velocity constraints,
contact geometry and actual observation budget before any replacement. Taut
thread impact is a legitimate unilateral initial condition and must not be
rejected using a bilateral zero-relative-velocity rule.

## Versioned documents

Keep existing PhysicaProject schema-2 experiment APIs stable. Add a generic
`PhysicaDocument` with schema 3, format/project_id/title/description/provenance,
explicit tagged `content` (experiment or scene2d), explicit tagged `run_settings`
(ode or scene2d), dt_s and max_steps. Tags must match; unknown versions/tags,
fields, duplicate fields, incompatible dimensions, noncanonical units and
nonfinite/domain-invalid quantities reject. Schema 1 -> existing schema 2 RK4
migration -> schema 3 experiment wrapping preserves every authored value.
Old experiment-only APIs must return an actionable unsupported-scene error for
schema 3 scenes; do not silently open a different model or reinterpret units.
Schema 3 experiment documents can unwrap to the existing experiment wrapper.

Public generic from/to/load/save document APIs take supported model metadata
for experiment validation; scene validation is headless structural validation.
Use the existing 8 MiB reader and atomic sibling replacement, preserving the
original file on all validation/encoding errors. Never serialize runtime
velocities/positions as authored values except explicitly edited initial state;
engine caches/contacts/checkpoints never enter a document. No archive/database.

Scene settings for authoring persistence: fixed-step solver ID
`scene-sequential-impulse`, version `1`; positive bounded integer substeps,
velocity_iterations and position_iterations; finite positive position_tolerance_m
and velocity_tolerance_m_s; nonnegative restitution_cutoff_m_s. These are declared
solver controls, not a proof of accepted physical accuracy. Runtime/solver may
reject unsupported budgets/scales before activation. The precise stepping
capability and tested residual acceptance are a separate pending contract;
do not infer permission to implement an unreviewed solver from these DTO fields.

## Numerical ownership decision

Use a dedicated fixed-step scene solver in integrators (depends only on core)
and force/geometry evaluation in classical. No Rapier dependency or architecture
exception approved. General contacts/rods/threads/hinges are not an OdeModel and
never offered existing RK methods. Root will approve the small shared stepping
contract before dependent production code. Failed candidate ticks are
transactional; diagnostics distinguish instantaneous forces and impulses.

## Task ownership and acceptance

Agent00 owns core integration, project generic API integration, runtime and app
entry points. Delegated document implementer owns new project document/scene
modules, targeted tests and migration report; no shared manifest changes.
Independent reviewer checks domain/document boundaries and numerical contracts.
Acceptance for V1-SCENE-03: every entity round-trip; legacy values retained;
malformed/duplicate/unknown/unit/version/size inputs reject; atomic failure
preserves original bytes; targeted and workspace checks pass. Domain/persistence
alone do not close the editor/contact/milestone acceptance gates.
