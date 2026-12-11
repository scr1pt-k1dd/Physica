# Independent final 0.2 follow-up and 0.3 contract advice

Reviewer: `/root/science_followup`, independent of the original implementers and
integration owner. Date: 2026-12-11. Owner/path: this report only. Dependencies:
original scientific review and the current integration snapshot. Acceptance:
reconcile its two changed hashes, inspect presentation equations/data semantics,
and identify concrete scene-contract decisions. No production edits, commits,
Cargo builds or native execution were performed by this reviewer.

## 0.2 result

No unresolved scientific or architecture blocker was found in this focused
follow-up. All 18 other entries of the original 20-file science manifest still
match. The original report remains historical evidence; the manifest below
identifies the snapshot checked in this follow-up and does not retroactively
change what the previous reviewer inspected. Workspace and native acceptance
remain the integration owner's responsibility.

`Cargo.toml` differs from its reviewed hash only by the workspace version change
from 0.1.0 to 0.2.0: replacing that one value in memory reproduces the original
SHA-256 exactly. `float_roundtrip` remains enabled. This is no equation, parser
semantics or dependency change beyond that already reviewed.

The current `scientific_view.rs` was inspected in full, including the two
regression fixtures. Its current hash differs from the historical manifest;
this follow-up accepts its actual source on the following independent grounds:

- Phase x/vx and y/vy selection constructs both channel identifiers from the
  same chosen axis. Position must have length dimension and unit `m`; velocity
  must have length/time dimension and unit `m/s`. Axis labels follow the same
  boolean, so radian state or centimetre channels cannot be drawn under metre
  axes. Angle being dimensionless in SI cannot bypass the required length.
- Every channel's deque is strictly increasing in accepted simulation time.
  The two-pointer phase merge skips the smaller time until equal timestamps
  occur. Consequently a missing sample or independent bounded-deque eviction
  cannot pair different times. Exact equality is appropriate here because both
  channel timestamps originate in the same immutable observation sample; no
  floating-point time reconstruction or interpolation occurs in the UI.
- World positions require both Cartesian components at the current sample time
  and the canonical metre metadata. A missing component cannot reuse a stale
  value. The stored track time gates vectors, and each velocity/acceleration
  component separately requires the same current sample time and canonical
  dimensions. Hence current vectors cannot start at an older track endpoint.
- Drawing displacement `s*v` has length units; `s^2*a` also has length units.
  These are labelled graphical scales, not integrated positions. Both vector
  endpoints are checked finite before drawing. Trails, schematic rods and
  interaction lines use observed coordinates; they do not calculate or mutate
  physical state. Glyph radii are explicitly schematic.
- The ordinary observation plot labels its own channel unit and simulation
  seconds. An analytical overlay requires matching dimension and canonical-unit
  strings and retains its observation times. The reference is model-produced;
  the UI does not recompute its physics.
- Nonfinite values and non-simulated samples are excluded. Model/generation
  changes clear histories, and the 2000-point bounds plus preview/coalescing
  notice remain explicit. These views do not claim a complete recording or
  replace the worker's full scientific CSV.

The source tests exercise missing-time joins, incorrect unit/dimension
rejection, current-coordinate gating and generation resets. These are
implementer tests inspected as source, not independent executed verification.
This follow-up supplies independent data-flow/dimension reasoning; it does not
claim rerun analytical physics, cross-platform replay, generic conservation or
unconditional numerical accuracy.

## 0.3 reconciliation for the integration owner

Read inputs: numerics `sandbox-proposal.md`, mechanics
`scene-sandbox-proposal.md`, and numerics `crates/physica-core/src/scene.rs`
(commit 67c41af worktree). Their common authoring/runtime separation is sound.
The core source is an intentionally limited authoring contract, not a simulator:
it checks finite/domain values, scene-wide IDs, bounded counts, references,
point-anchor restrictions and fixed-body velocities. It deliberately does not
claim finite derived inertia/forces or constraint-consistent activation.

Concrete recommendations before dependent production work:

1. Approve the existing core point/disk contract as the initial structural
   baseline, with 16 bodies, 16 links, 32 applied forces and 128-byte labels.
   State explicitly whether rectangles and free applied torque are deferred or
   added now; the mechanics proposal includes both but this source has neither.
   An offset force is not a free couple: it changes net force as well as torque.
   A pair of equal/opposite authored forces can represent a pure couple, but
   that representation and its force-count budget must be deliberate.
2. Keep the 16-link limit if the proposed 14 body channels + one residual per
   link + eight global channels is adopted: 14*16+16+8=248 fits the existing
   256-observable cap, whereas the mechanics 32-link proposal gives 264.
   Compile the exact schema before activation; diagnostic contact pairs and
   per-constraint Jacobian rows must not silently consume unbudgeted channels.
   If a hinge publishes two component residuals, budget both or explicitly
   publish a dimensioned norm as its single recorded residual.
3. Decide one stepping design. The numerics proposal retains equations and
   geometry in classical and bounded numerical updates in integrators, which
   depends only on core. The Rapier proposal instead embeds external numerical
   stepping in classical. That cannot silently become an implementation of the
   current numerical-ownership rule. Under the existing architecture, prefer
   the small core scene-dynamics capability plus dedicated integrator; choosing
   Rapier requires an explicit integration-owner architecture decision and a
   bounded API/physics spike before acceptance. In either case keep contacts
   and hard constraints separate from smooth ODE solver eligibility.
4. Use a schema-3 tagged authoring payload AND tagged run settings. A Scene2d
   payload must not contain an operative RK4 setting. Reject mismatched tags;
   legacy versions migrate to Model/Ode with their original parameter units,
   timestep and solver settings. DTO validation must attach explicit dimensions
   and canonical units even though in-memory core fields use SI suffixes.
5. Specify gravity/force/torque conventions and activation domains. Transform
   local anchors with the body's current rotation; positive world torque is
   rx*Fy-ry*Fx. Uniform disk inertia is m*r^2/2. Before solver entry require
   representable finite mass properties, reciprocal masses/inertias, transformed
   anchors, forces and initial observations; finite raw inputs alone do not
   prevent intermediate overflow or singular denominators. Establish supported
   position, radius, mass, speed, stiffness and timestep ranges from references.
6. Define the hard-constraint policy before enabling runs. Rods need both
   position and radial velocity consistency; hinges need coincident anchors and
   compatible anchor velocities; slack threads carry no compression. A thread
   at its maximum length with outward velocity may be a legitimate impact,
   provided the documented impact policy resolves it. Do not reject every such
   state as a smooth bilateral velocity error. Reject gross overlap and
   contradictory/infeasible bilateral systems with entity-specific diagnostics.
   Zero-rest-length coincident springs need a specified finite damping rule;
   positive-rest-length coincidence needs rejection or a documented regularized
   physical law because its direction is undefined.
7. Specify bounded substeps/iterations, activation and residual budgets,
   stabilization policy, friction/restitution combination and restitution speed
   cutoff. Core currently has scene-wide coefficients, not per-body materials:
   preserve that simple policy or explicitly extend the approved contract.
   Impulses have units N*s; impulse/dt is interval-average force, not an
   instantaneous force sample. At t0 those interval values must be absent or
   explicitly unavailable, never a fabricated acceleration zero/NaN.
8. Root must approve a transactional candidate-world strategy: failed geometry,
   exhausted residual budgets or a nonfinite tick retain accepted state,
   recording and snapshot. Stable IDs, fixed-index time and generation/reset
   semantics must survive dispatch. Numerical/contact diagnostics do not enter
   saved authoring state as runtime checkpoints.

Suggested spike gates: unequal-mass elastic and inelastic disk impact, oblique
contact/friction sign, free force/torque motion, a bilateral rod under compression
and extension, slack-to-taut thread, hinge anchor velocity, spring normal-mode
refinement and failed-step preservation. Separately test iteration convergence
and timestep refinement; an engine's determinism feature is not cross-platform
bitwise proof. Only approve production settings after independently assessed
residual/error budgets. These are recommendations to Agent00, not approval
requests to the user. This report does not approve a shared API itself.

## Current 0.2 source identity

```text
9c6abb246ac6196190f493794bcd243b9ace79dfb96b0a0b50c5f16b97cf4068  Cargo.toml
3676775da590d65af4b17c76e53c165e892e88c7738d13f02d3a1633399e15f1  crates/physica-core/src/model.rs
457944f1e48da584715c3fecd5d6dcffcbb9defc90e79dcfe0578d7d51743955  crates/physica-core/src/solver.rs
be793d95b2c049370714b5a3ce19eacc5c0cb40ccb8fc5f3c79b8bc874718e85  crates/physica-core/src/observation.rs
b2846b27226a232801d5f8f48b5309b3de8e25d0691ffc760fe99f90fa378e0b  crates/physica-integrators/src/lib.rs
e150afe3dd6cdf569539e9b8f6328e741172e193a5a44fde1cf402a361b38af3  crates/physica-integrators/src/mechanical.rs
ff4b1949e210954b4af8d6f3a1f329c850292583e297e47aa9c0b4a159da32d3  crates/physica-integrators/src/adaptive.rs
0c7a865ed7db7966736d66ae9e6fee012b8b65524b0fd0894882de60fa7b928a  crates/physica-classical/src/mechanics.rs
477fa768b256a874f3a5557ea6574a839b81a83153089da4c9a21c84a6aeba02  crates/physica-classical/src/pendulum.rs
0ee5dd22f0a7c54bf455a00f6d62ea7f974d0e40a1050c9a37149c9540f8e978  crates/physica-classical/src/oscillator.rs
fda4fc7399c79108f04fe790b212a299db2d055c226f6015be993824b29484b9  crates/physica-runtime/src/session.rs
2c9c3b9c37326431a83ee63b5daea0ea826650c82cff5f4e4a12c564bcc48019  crates/physica-runtime/src/worker.rs
a5be2387d8bc67526a3f4614ae70f90b0be173008f265ec0785e6a7a095a4f04  crates/physica-project/src/lib.rs
3dbdc91996ed4edce5c04dcce28d81239a04aa71a1e6846a298e4da4d274f6a4  crates/physica-project/src/export.rs
f75b21bf8306cd0f2d0d2375495666c55e5cc9f3f2d54d14fc7a14569efe54fa  crates/physica-ui/src/scientific_view.rs
0dbbb0996f282946e00c90dabf7b49684c4feb4fa130b5c917e506b791840f7f  crates/physica-runtime/tests/solver_workflow.rs
7ecad30b1d94ca1c1d30ca70179983d16a5560cec2bbab8cf6d4095beb9e9d78  crates/physica-ui/tests/mechanics_workflow.rs
2dcfc34a40ed2d42ef4ad3c5f0d27c34b5c3bf14ed87c699d2aaea473b0e571e  docs/NUMERICAL_METHODS.md
32bde0e1d6db0b70f0eb07e502f62489a89321aa710df6b109f98c3f07118341  docs/experiments/mechanics.md
7778a2d333fb1d5499d71c774597ab35599522690bd0bafbf907976c1848d9b5  .planning/reports/v1-science-reference.py
```

Inspected proposed authoring source, outside integration:

```text
2a7ff49f5bc0da97b3e1bd007a014df3a68e2d5d894985195fe6b179e8aeae73  Physica-numerics/crates/physica-core/src/scene.rs
```
