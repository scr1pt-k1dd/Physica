# Milestone 0.3 planar sandbox integration

Owner: Agent00, `Physica-release` / `integrate/v1-road`, 2026-12-11. Dependencies:
approved scene-authoring/scene-stepping contracts; isolated document, editor and
stepper deliveries; retained independent physics/documents reviews. Root owns
core API reconciliation, classical compiler, runtime, UI wiring, export, examples
and release metadata. Existing worktrees and uncommitted deliveries are preserved.

## Accepted behavior and evidence

Schema-3 scenes preserve explicit canonical SI metadata, bounded stable IDs,
strict duplicate/unknown-key rejection, authoring settings and legacy experiment
migration. Physical activation is distinct from structural draft validation.
The dedicated first-order kick/drift/projection/impulse method rejects unresolved
geometry or residual budgets without accepting a partial macro step. Runtime
owns accepted state, indexed timestamps, bounded recording/commands/snapshots.

The editor creates points/disks, spring/rod/thread/hinge links and constant forces;
its inspector, multiselection, drag, compound delete and bounded undo/redo act on
initial conditions. Measurement tools report authored m/rad coordinates. The run
view reads observed velocity, continuous acceleration/force with explicit vector
scales, simulated channel plots and coalesced trails. Last-step impulse N*s /
N*m*s and numerical projection m/rad diagnostics are separate from the retained
state/continuous CSV. Opening a new scene retires the previous run and recording.
Inactive routes continue polling background file/runtime results.

Independent science checks are in `v03-physics-review.md` (force/Jacobian signs,
dimensions, impulse references and reviewer-authored regression tests) and
`v03-documents-review.md` (strict SI/migration/I/O). Final integration reviewer
`scene_acceptance_review` checked worker transactions, geometry instruments,
immutable rendering and export. Four findings were corrected: stale prior-run
export after open, missing observed force vectors, incompatible CSV metadata,
and silent clamping of a valid loaded dt. Source follow-up and hashes are in
`v03-integration-review.md`; implementer tests are not independent verification.

## Native acceptance

Tested debug executable on the documented Linux ARM64/Wayland host with actual
virtual-pointer/keyboard inputs and system file dialogs. At 737 logical pixels:
created a point, dragged it as one undo edit, restored/reapplied via Undo/Redo,
selected multiple bodies, inspected a 1.000000 m ruler and a 0.755297 rad angle.
At 1488 logical pixels: deleted the temporary point, changed disk mass to 2 kg in
the SI inspector and applied it, saved schema-3 via the system dialog, activated,
ran and paused the spring, exported through the system dialog and reopened the
saved document. Reopening disabled prior-run export and returned to initial
conditions. A second native save matched all 7132 bytes of the first.

The full recording has 132 accepted samples / 4884 rows, t=0..1.31 s,
dt=0.01 s / four substeps. Every value is finite and simulated; metadata and
embedded authored document match the saved scene/settings. Independent Python
arithmetic used y_eq=-mg/k, omega=sqrt(k/m), y=y_eq*(1-cos(omega*t)),
vy=y_eq*omega*sin(omega*t), with m=2 kg, k=20 N/m, g=9.81 m/s². Maximum errors:
0.003881605 m and 0.000039568 m/s; observed Fy agrees with -mg-k*y to 1e-10 N.
This is finite-horizon evidence of the documented first-order method, not a
universal accuracy/conservation guarantee. Summary, authored scene and screenshot
identities are retained under `.planning/evidence/v03/`; large CSV stays at
`/tmp/physica-v03-native.csv` with its digest recorded in the summary.

Earlier transient-pointer captures had unreliable inputs and are not acceptance
evidence. Final editor-drag/undo/redo/ruler/protractor/inspector, scene-saved/run/
reopened captures were replaced using a persistent pointer and inspected.

## Executed checks and remaining release work

- Formatting / whitespace: PASS.
- Workspace debug tests: PASS, 231; shipped-scene document/reference/export test:
  PASS, one additional fixture (spring and unequal disk impact), total 232.
- Workspace all-target Clippy: PASS on final 0.3.0 source, including examples.
- Independent reviewer regressions and actual-adapter spring/pendulum/contact,
  activation/failure-preservation, editor and project boundary tests: PASS within
  the workspace gates. Shipped impact reference is (-0.68, 0.12) m/s for
  mA=2, mB=3 kg, incoming (+1,-1) m/s and restitution 0.4.
- Optimized workspace tests: PASS, 232. Optimized executable build and native
  impact smoke: PASS. At t=0.01 s the rendered body impulses are (-3.36,0) and
  (+3.36,0) N*s, with residual 2.22e-16 m/s and explicitly labelled numerical
  projection, matching the independent isolated-row reference. Final binary SHA:
  `5cda329f952f9d837b4e5256f053eb13aef57ea3e6f4982aeb7afd07b3c8660f`.
- Core/persistence commit: c19f903. Post-integration targeted core/project/physics/
  integrator/runtime package tests PASS. Dynamics/runtime commit: 2fd9450. Post-integration workspace tests PASS, 232.
  UI/docs/version source integration accepted; package/tag/publication/remote-
  download verification: PENDING.

This planar milestone adds no distinct experiment identities or labs to the v1
inventory: 10/40 experiments, 0/10 labs. Only disks collide, with no walls/ground,
3D solids, CCD, arbitrary scale/stiffness or conservation guarantee. Hard
constraint corrections can change energy/angular momentum; fixed supports can
exchange momentum. See `docs/SANDBOX.md` and source equations/limits. Existing
0.2 ODE solver choices are never offered for constrained/contact scenes.

## Final optimized recovery smoke

On the final optimized binary, opening a malformed scene mass quantity with
unit m was rejected with a canonical kg/dimension error. The accepted disk run
stayed paused at t=0.01 s / 2 samples with its ±3.36 N*s diagnostics. A subsequent
step advanced it to t=0.02 s / 3 samples. Opening the system chooser and cancelling
retained that accepted run. Captures `release-invalid-open.png` and
`release-open-cancelled.png` record both states. The final 19-file independent
manifest matches current source; historical manifests remain labelled as such.
