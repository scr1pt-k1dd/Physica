# V1-SCENE-03 schema-3 document implementation

Owner: `/root/documents`, isolated worktree `Physica-documents`, branch
`task/v03-documents`. Contract: `.planning/contracts/scene-authoring.md`, approved
by Agent00. Dependencies: root's copied core Scene2d source/exports. Those core
changes and the approved contract are unowned dependencies, not part of this
implementation's commit. Root remains integration owner.

## Implemented behavior

Public `PhysicaDocument`, `ProjectContent`, `DocumentRunSettings` and
`SceneRunSettings` retain native core authored scene values. New generic
`document_from_json`, `document_to_json`, `load_document` and
`save_document_atomic` use schema 3. The private wire DTOs tag content and run
settings independently, reject disagreement and persist each scene scalar/vector
with canonical value, seven-base SI dimension and exact canonical unit.
Time interval retains the established explicit `dt_s` convention. Entity IDs,
solver versions and iteration counts are dimensionless integers.

All points/disks, fixed/dynamic bodies, world/body-local anchors, spring/rod/
thread/hinge links, applied forces, gravity and contact coefficients round-trip.
Angular values distinguish rad and rad/s despite SI dimensionless angles.
Stiffness uses N/m and [0,1,-2,0,0,0,0]; damping N*s/m and [0,1,-1,0,0,0,0];
force N and [1,1,-2,0,0,0,0]. No physical state, inertia, force or trajectory is
computed by persistence. A structurally valid inconsistent-constraint draft
may be saved; runtime activation must separately check physical consistency.

Scene solver settings preserve ID `scene-sequential-impulse`, version 1,
substeps 1..=1024, velocity/position iterations 1..=256, positive finite position
and velocity residual budgets and nonnegative finite restitution cutoff.
Their SI tolerances also carry explicit metadata. These controls declare no
achieved accuracy or implemented solver capability.

Legacy PhysicaProject fields/constants/serialization remain schema 2. Generic
loading migrates schema 1 through the existing RK4-default schema 2 migration,
then wraps an experiment as schema 3 without changing initial parameter or
solver values. Generic schema-3 experiment content can unwrap to the original
wrapper; the old from_json/load APIs accept it and validate model metadata as
before. Valid schema-3 scene content returns an actionable generic-document-API
error through the experiment-only reader. Future versions are rejected.

A strict JSON visitor rejects duplicate keys recursively before Value or
internally tagged enum buffering can discard them, including duplicate tags,
quantity fields, IDs and ParameterSet keys. Existing JSON recursion protection
and 8 MiB bounded file reads remain. DTOs deny unknown fields/tags. Tests exposed
that serde unit enum variants still ignore extra fields with deny_unknown_fields;
point_mass/hinge DTO variants now use empty structs to retain strict rejection
without changing their wire representation. Validation/encoding occurs before
existing sibling-temp replacement; failures preserve original destination bytes.

## Executed verification

Root granted the exclusive Cargo slot; one build at a time, shared target cache,
`-j 2`. Final commands:

- `cargo test -p physica-project --locked -j 2`: PASS, 32 tests (25 existing unit,
  5 new scene/migration/boundary workflows, 2 existing solver migrations).
- `cargo clippy -p physica-project --all-targets --locked -j 2 -- -D warnings`:
  PASS.
- Direct rustfmt for owned Rust source/tests and `git diff --check`: PASS.

Tests cover every authored kind/quantity, legacy migration/solver retention,
model availability/ambiguity, metadata corruption, domain/reference failures,
unknown fields including unit-like variants, count/version/settings bounds,
duplicate fields/tags/maps, oversized memory/file input, nonfinite values and
atomic destination preservation. These are implementer checks; independent
review and root integration/workspace gates remain pending. The Cargo slot is
released. No commit, dependency change, runtime/editor or numerical stepping
implementation was made by this task.

## Implementation identity

```text
96179003420800535384576f54e485b0afd36029be06fa94773e186e5f68e25c  crates/physica-project/src/document.rs
39e2ecefe0abb6ad9fb4165b540315703ca6294c1baaf846c2d4e95cf561d70e  crates/physica-project/src/scene.rs
8113943be712313d3484ff00b2fe474c5ea43eb1d5981ad6e8c8f9d5c345073f  crates/physica-project/src/lib.rs
e798fa9d492ee030e9dc7e8d9a16f00e5156685593fc89dd22801bf6c3036d75  crates/physica-project/tests/scene_document.rs
```
