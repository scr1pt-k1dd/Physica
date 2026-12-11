# V1-MECH-02 implementation report

Owner: Agent03 (mechanics implementation), 2026-12-11. Integration owner: Agent00.
Paths: `crates/physica-classical/`, `docs/experiments/mechanics.md`, this report.
Dependencies: existing `OdeModel`, metadata/SI observations, numerical capability
from V1-NUM-02. Shared core contracts are owned by integration, not this task.

## Implemented scope

Eight distinct ODE models: uniform-gravity projectile, linear and quadratic
drag, a downhill-sliding frictional incline, ideal Atwood machine, nonlinear
double pendulum, coupled Hooke oscillators and finite-duration elastic contact.
Each has typed SI parameters and state metadata, documented equations/signs,
source references, assumptions, finite boundaries and simulated observations.
Cartesian positions/velocities/accelerations and mechanical energies are model
outputs; the renderer owns no physical computation. Atwood adds tension,
contact adds momentum and contact force, double pendulum adds angular channels.

The explicit mechanical layout is `[q..., v...]`. Verlet/leapfrog eligibility
is limited to projectile, Atwood, coupled springs and finite elastic compliance;
velocity dependence excludes both drag models, the restricted friction branch
and double-pendulum angles. This declares applicability, not symplecticity.

Projectile, linear drag, incline and Atwood also expose analytical position and
velocity observations anchored to authored initial conditions at `t=0` for
`t >= 0`. Linear drag uses `expm1` and a small-rate expansion to resolve the
zero-drag limit without cancellation. Output remains canonical SI and finite.

## Scope limits

The incline supports only downhill motion with `sin(alpha) >= mu*cos(alpha)`;
stopping/stiction/reversal requires an event or inclusion solver and is rejected.
The limiting-slope regression uses the same subtraction ordering in parameter
validation and acceleration, preventing a rounded negative acceleration.

Contact is a continuous finite-compliance force ODE, not an impulse-based rigid
contact solver or Hertz material calibration. Centers must remain ordered.
Large steps can skip contact; timestep resolution is documented relative to
`sqrt(k*(1/m1+1/m2))`. No arbitrary-step conservation guarantee is made.
Atwood and projectile have no endpoint/ground event. Coupled-spring rest offsets
are schematic. Double-pendulum trajectory accuracy is checked over finite time.

## Verification

Implementer tests include exact projectile/Atwood/incline trajectories and work,
linear-drag exponential refinement, quadratic-drag vertical tanh reference,
coupled normal modes, double-pendulum mass-matrix residual/rod lengths/finite-time
refinement/energy, unequal-mass contact velocities/momentum/energy, typed malformed
inputs, derivative transactionality and overflowing finite intermediates.
New reference channels are checked at initial time and against numerical
trajectories, including tiny and zero linear drag. Eligibility tests check all
eight model capabilities.

`rustfmt --edition 2024` for the owned Rust files and `git diff --check` pass.
The integration owner ran targeted Cargo checks in the integration checkout
with the shared mechanical capability: classical **54 tests** (including the
16 new mechanics cases), runtime **9**, and project **27** all pass. The four
owned source/document files match that tested checkout byte-for-byte by SHA-256.
No concurrent Cargo build was started by this agent.

The independent scientific reviewer checked equations, SI dimensions,
capabilities and analytical helper arithmetic and found no science blocker in
that scope. The reviewer also supplied a separately derived 52-digit
double-pendulum mass-matrix reference with finite-time refinement; integration
owns its final checker/report. Full workspace gates and native scenario
acceptance remain integration gates, not inferred from implementer tests.
