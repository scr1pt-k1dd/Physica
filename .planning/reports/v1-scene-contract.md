# V1-SCENE-03 authored domain handoff

Owner: Agent02 (`numerics`) under explicit Agent00 delegation. Worktree:
`Physica-numerics`, branch `task/v1-integrators`. Approved production paths:
`crates/physica-core/src/scene.rs`, scene exports in core `src/lib.rs`, and this
report. Project schema, physical compilation, runtime, stepping, renderer and
dependency changes are outside this delegation.

## Delivered domain behavior

- Plain cloneable domain types implement the approved `Scene2d`, stable
  `EntityId`, points/disks, fixed/dynamic bodies, world/body-local anchors,
  spring/rod/thread/hinge links, constant world forces and contact material
  fields. Values are canonical SI `f64`; field names/documentation state units.
- Validation bounds drafts to 16 bodies, 16 links, 32 forces and 128 UTF-8 bytes
  per entity label. IDs are nonzero and unique across all entity kinds; dangling
  references, self links and world/world links fail with operation/entity context.
- Every physical scalar/vector component must be finite. Positive/nonnegative
  parameter domains and `[0,1]` restitution are enforced. Points cannot rotate
  or have off-centre attachments; fixed bodies cannot have initial velocity.
- An empty default is a valid authored draft. `Scene2d::demo()` supplies simulated
  initial conditions for a uniform disk suspended by a spring from a fixed point.
  A valid domain draft does not imply a valid/runnable physical compilation.
- Core does not calculate force laws, inertia, rigid transforms, contact
  geometry or initial hard-constraint satisfaction. Those remain explicit
  physics/runtime activation responsibilities. Persistence must add unit and
  dimension metadata; no project schema or serialization dependency was added.

## Verification

Seven unit tests cover malformed IDs/references, all authored link kinds,
point/fixed restrictions, NaN and both infinities in physical fields, scalar
domain boundaries, exact entity count limits and UTF-8 byte limits. A draft
with inconsistent initial hard constraints deliberately remains domain-valid,
so later compilation cannot mistake this structural check for physics approval.

Executed after Agent00 granted the exclusive Cargo slot, with the shared target
directory and `-j 2`:

- `cargo test --locked -j 2 -p physica-core`: **PASS**, ten core unit tests,
  including all seven new scene-domain tests; doctests also pass.
- `cargo clippy --locked -j 2 -p physica-core --all-targets -- -D warnings`:
  **PASS**.
- Direct `rustfmt --edition 2024` on delegated Rust files and `git diff --check`:
  **PASS**.

The Cargo slot is released. Source has not been copied into the integration
checkout and will not be copied before its 0.2 tag. These implementation-authored
checks do not substitute for the independent architecture review or integration
gates that Agent00 will arrange.

This implements the authored-domain portion of V1-SCENE-03 only. It does not
complete the scene persistence task, sandbox milestone or any release gate.
