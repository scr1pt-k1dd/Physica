# V1-CONTACT-03 dedicated numerical stepping handoff

Owner: `/root/stepper`, isolated `Physica-stepper` worktree,
`task/v03-stepper`, 2026-12-11. Parent integration owner: Agent00.
Owned paths: integrator `src/scene.rs`, its public module exports,
`tests/scene_stepper.rs` and this report. Core contract, physical callbacks,
runtime, project/UI and manifests are parent-owned and unchanged by this task.
Dependency: approved `.planning/contracts/scene-stepping.md` and exact
`scene_dynamics.rs` records supplied by the integration owner.

## Implemented behavior

`step_scene` is a pure macro candidate operation: immutable caller state and
model, finite positive representable macro/substep times, bounded fixed
substeps and iteration budgets. It performs force kick and trial drift,
nonlinear mass-weighted position projection with callbacks rebuilt per row,
model motion-safety acceptance, frozen final-geometry restitution targets,
projected sequential normal/tangent velocity impulses and complementarity
residual checks. No accepted input is modified on any error, including a later
internal substep failure. Physical activation remains caller-owned.

Unilateral gaps satisfy C>=0 and lambda>=0; rod/hinge bilateral impulses have
either sign. Tangent impulses include rotational terms and stay in the declared
Coulomb interval. Restitution is applied once from the pre-impulse kicked
velocity, with explicit persisted cutoff semantics. A separating unilateral
row need not have zero outgoing speed; a zero friction bound imposes no
unphysical zero-tangent-speed condition. There is no warm start/cache.

The numerical boundary checks ID-ordered finite state, mass shape/nonnegative
finite inverse mass/inertia, point/fixed restrictions, at most 152 rows,
unique stable row identities with unchanged callback order, valid indices,
finite Jacobians/gaps/material values and strictly positive finite effective
inverse masses. Contact normal/tangent endpoints must agree with each other
and the stable body-pair identity. Nonfinite intermediates, singular rows,
shape/order changes, callback failures and exhausted residual budgets return
contextual errors rather than partial results.

Diagnostics retain accepted substeps and sweeps, maximum accepted residuals,
active contact solves, net/cumulative projection corrections and macro impulse
sums by stable row. Per-body linear/angular impulse totals accumulate the
actual Jacobian contributions at each internal solve rather than applying the
last geometry retrospectively. These are impulses (N s and N m s), not
instantaneous forces. Position corrections are separate numerical stabilization.

## Verification

Executed with parent's exclusive Cargo slot, shared retained target cache and
`-j 2`; slot released before parent compilation:

- `cargo test -p physica-integrators --locked -j 2`: PASS, 25 tests (2 original
  unit, 13 ODE-method integration, 10 dedicated scene reference fixtures).
- `cargo clippy -p physica-integrators --all-targets --locked -j 2 -- -D warnings`:
  PASS.
- Direct rustfmt for owned Rust sources and `git diff --check`: PASS.

New simulated fixtures independently assert constant-force exact velocity and
first-order position error/refinement, inverse-inertia torque and fixed support,
signed bilateral compression/tension impulses, slack/taut/impact/releasing
threads, unequal-mass Newton restitution for e=0/0.4/1 with scoped momentum,
zero/nonzero cutoff low-speed behavior, separating contact, Coulomb-bound
friction with disk spin, coupled constraint iteration exhaustion/convergence,
malformed index/row limit/NaN/overflow and later-substep transactionality.
Assertions were not relaxed to obtain passing checks.

## Acceptance limits

This is the numerical portion of the scene dynamics task, not a completed
sandbox milestone. The physical compiler still owns correct force/constraint
Jacobian equations, observation metadata, motion/scale guards and swept
pass-through rejection. Real rod/hinge/pendulum/spring/contact reference and
convergence workflows with that compiler are integration gates. Independent
scientific review of this source is still required; implementation-authored
fixtures are not independent verification. Runtime failure/recording semantics,
editor/native journeys and full workspace checks remain parent gates.

The method is first-order, with delayed impacts and split projection; it
provides no generic exact energy preservation, symplecticity, arbitrary-step
accuracy, CCD or cross-platform bitwise claim. Scientific references and signs,
units and assumptions are in source module documentation and the approved
contract. No external numerical/engine dependency was added. Source remains
uncommitted for parent integration as requested.
