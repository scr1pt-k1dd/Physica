# V1-ROT-04 rotation implementation

Owner: rotation agent, isolated `/home/convulsive/Documents/Physica-rotation`,
branch `task/v04-rotation`, 2026-12-11. Dependencies: approved
`.planning/contracts/spatial-models.md`, unchanged core ODE/capability contracts.
Owned paths: classical `rotation.rs` and `rotation/tests.rs`, experiment guide,
this report. Isolated lib.rs export is for checks; root owns final shared export.
No runtime, project, UI, manifest or dependency source changed.

## Implemented behavior

Four distinct SI ODEs: rigid-body no-slip rolling with a validated static-friction
domain; linear torsion rotor with observed marker; quaternion asymmetric Euler
top; fixed-pivot heavy top with full body-frame gravity torque. Principal
inertias are physical: positive plus triangle inequalities; heavy-top pivot
moments are checked after undoing the CM parallel-axis shift. Scalar models
advertise velocity-independent mechanical capability; mixed quaternion state
does not advertise mechanical layout.

All models publish world positions/velocities/accelerations, principal axes and
inertias, six world inertia-tensor components, energy, angular momentum and
torque with unit/dimension metadata. Rolling and torsion analytical comparison
channels use authored t=0 initial conditions. Torsion spatial channels explicitly
follow a rotor marker rather than translating CM. Rolling spin moment is about
CM; heavy-top angular momentum/tensor are about the fixed pivot.

Quaternion state evolves unprojected. Geometry and gravity torque use a normalized
copy within abs(norm-1)<=1e-3; greater departure rejects the state (including an
integrator stage). Actual norm is an observation. This is not a norm-preserving
method claim. Method/frame/force signs, source references, assumptions, finite
boundaries and physical scale limits are in source and
`docs/experiments/rotation.md`.

## Executed checks

- Formatting and whitespace: PASS.
- `cargo test -p physica-classical --locked -j 2 rotation:: -- --nocapture`:
  PASS, 9 new targeted tests (56 preexisting unit tests filtered).
- `cargo clippy -p physica-classical --all-targets --locked -j 2 -- -D warnings`:
  PASS after correcting ordinary style findings; no lint suppression.
- Cargo used the exclusive root-granted slot and shared target; slot released.

Tests cover independent reviewer-generated exact rolling, torsion, symmetric
free-top and tilted steady-heavy-top fixtures; torsion/heavy fourth-order
refinement; finite-time asymmetric-top energy/world-momentum and attitude checks;
no-slip/parallel-axis/inertia domains; invalid state/time/output, overflow and
unsupported mechanical method rejection. Implementer-authored tests are not
independent verification. The separate science reviewer checked equations/signs, physical domains and
R diag(I) R^T tensor summation, units/reference points, without a remaining
scoped blocker. Independent tensor fixture/production assertions and final
source-hash report remain with the integration owner.

## Remaining integration gates

Root must add shared exports/catalogue, parameter/worker/project dispatch,
observation-only spatial and existing 2D views, all native save/reopen/full CSV
journeys and workspace gates. No new experiment is counted accepted by this
source-only handoff; no publication, universal conservation or long-horizon
trajectory claim is made.

## Default heavy-top 10 s output-grid follow-up

Root's full workflow found that 10001 retained observations at dt=.001 exceed
the existing 64 MiB recording budget at step 9271. Root chose dt=.002 and 5000
steps, preserving the complete 10 s horizon with fewer stored output samples.
No model equation, norm guard, assertion or runtime memory cap was relaxed.

The supplemental owned test advances default HeavyTop at .002/.001/.0005 s and
compares all 5000 shared endpoints through 10 s. The .0005 result is a numerical
reference; this implementer-authored convergence check is not independent science
verification. The earlier exact steady-heavy-top fixture remains independently
derived. Executed command:
`cargo test -p physica-classical --locked -j 2 default_heavy_top_ten_seconds -- --nocapture`
PASS, using the exclusive root-granted Cargo slot, then released.

| Maximum over 0–10 s | dt=.002 result |
| --- | ---: |
| Quaternion component error vs .0005 | 4.245342918e-7 |
| Body angular-rate component error vs .0005 | 1.402105674e-6 rad/s |
| CM coordinate error vs .0005 | 1.636562330e-7 m |
| Absolute unprojected norm drift | 2.690784595e-9 |
| Total mechanical-energy drift | 7.407271241e-8 J |
| World vertical-angular-momentum drift | 2.433447488e-8 kg*m²/s |

At dt=.001 the maximum quaternion component error against .0005 is
2.509789796e-8, giving a refinement ratio 16.915. Assertions retain explicit
finite-time budgets and require >12 refinement; no broad precision guarantee
follows. All relevant RK4 stage norms stayed inside the existing 1e-3 domain.
The test adds no runtime/retained-memory implementation dependency; root owns
full recording/export acceptance of the revised catalogue preset.
