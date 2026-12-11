# Proposed bounded planar scene stepping capability

Owner/author: independent `/root/science_followup`, 2026-12-11. Status:
**APPROVED by Agent00, 2026-12-11.** Exact source API is core scene_dynamics.rs.
Depends on approved `scene-authoring.md` and integrated core authoring types.
Only this proposal is changed. No production source, builds or new dependency.
This is one small fixed-step capability, not a generic solver/plugin framework.

## Decision requested

Approve the core records/trait below and `scene-sequential-impulse` version 1:
explicit force kick, trial drift, bounded nonlinear position projection, then
bounded sequential velocity impulses at the projected geometry. This order is
chosen explicitly so restitution is not applied twice at two geometries. The
trial drift precedes impact response; impact time is not localized. It is a
first-order split method with numerical position corrections, not a symplectic,
energy-preserving, CCD or arbitrary-stiffness solver. Contacts/constraints are
never offered the existing ODE methods.

Classical owns mass properties, continuous forces, local-to-world transforms,
spring laws, gaps/Jacobians, candidate disk pairs, physical activation checks,
observables and motion-safety checks. Integrators owns all velocity/position
updates, sweeps, impulse clamps, stopping criteria and diagnostics, depending
only on core. Runtime owns accepted state and transactions. No Rapier dependency.

## Core records and units

Use explicit planar records rather than a new flat ODE state. Compiled body
order is ascending `EntityId`; every evaluation/returned state has exactly that
order and count. Fixed bodies remain in the array, points have no rotation.
ID-to-index maps are private model data. Illustrative signatures (names may be
adjusted once by Agent00 before approval):

```rust
struct SceneBodyState2d {
    id: EntityId,
    position_m: [f64; 2], angle_rad: f64,
    velocity_m_s: [f64; 2], angular_velocity_rad_s: f64,
}
struct SceneState2d { bodies: Vec<SceneBodyState2d> }
struct SceneMass2d {
    inverse_mass_kg: f64,          // kg^-1; zero iff fixed
    inverse_inertia_kg_m2: f64,    // (kg*m^2)^-1; zero for point/fixed
}
struct SceneWrench2d { force_n: [f64; 2], torque_n_m: f64 }
struct SceneJacobianBody2d {
    body_index: usize,
    linear: [f64; 2],             // dimensionless
    angular_m: f64,               // metres; multiplies omega in rad/s
}
struct SceneJacobian2d { a: SceneJacobianBody2d,
                         b: Option<SceneJacobianBody2d> }
// A world anchor contributes no body term. Terms refer to distinct bodies.
struct SceneRowId2d { first: EntityId, second: Option<EntityId>, axis: u8 }
// Link rows: first=link ID, second=None, axis=0 or hinge component 0/1.
// Contact: first=min body ID, second=Some(max body ID), axis=0.
struct SceneConstraintRow2d {
    id: SceneRowId2d,
    gap_m: f64,
    jacobian: SceneJacobian2d,
    kind: SceneConstraintKind2d,
}
enum SceneConstraintKind2d {
    Bilateral,
    Thread,                       // unilateral, e=0, no friction
    DiskContact {
        tangent: SceneJacobian2d, // velocity row only; same endpoint order
        restitution: f64, friction: f64,
    },
}
trait SceneDynamics2d: Send + Sync {
    fn masses(&self) -> &[SceneMass2d];
    fn initial_state(&self) -> Result<SceneState2d>;
    fn validate_activation(&self, state: &SceneState2d,
                           settings: &SceneSolverSettings2d) -> Result<()>;
    fn forces(&self, time_s: f64, state: &SceneState2d)
        -> Result<Vec<SceneWrench2d>>;
    fn rows(&self, state: &SceneState2d)
        -> Result<Vec<SceneConstraintRow2d>>;
    fn validate_motion(&self, from: &SceneState2d, trial: &SceneState2d,
                       projected: &SceneState2d,
                       position_tolerance_m: f64) -> Result<()>;
}
```

One `rows` call returns *all* hard link rows and all collidable disk pairs,
including positive contact gaps; at most `2*16 + 16*15/2 = 152` scalar normal/
bilateral rows. A contact tangent is attached to its normal row, not an
independent contact. Deterministic row order is link-ID/axis then body-ID pair;
points never become colliders. No arbitrary row filtering callback or engine
handle belongs in this contract. Each row has at most two distinct body terms.
Static/static rows must not reach the solver; physical compilation rejects
unsupported fixed/fixed hard links and ignores fixed/fixed contact pairs.

The core trait's method bodies are supplied by classical. Core never evaluates
physical equations. Settings use the approved positive bounded integer substeps,
velocity/position iterations, metre position tolerance, m/s velocity tolerance
and nonnegative m/s restitution cutoff. Propose limits: substeps <=1024 and each
iteration count <=256; root may lower them before approval. A tick still has
bounded worst-case work. Do not persist implementation caches or multipliers.

Inverse mass has units kg^-1, inverse inertia kg^-1*m^-2. With generalized
velocity `u=(vx,vy,omega)` and Jacobian row `J`, `J*u` is m/s. Its effective
inverse mass `k=J*M^-1*J^T` is kg^-1. A velocity multiplier lambda is N*s, yielding
linear impulse `J_linear*lambda` and angular impulse `J_angular*lambda` in N*m*s.
Position correction multiplier has units kg*m, yielding metres/radians through
M^-1*J^T. Angle is dimensionless SI with explicit rad unit. Every intermediate,
row, sum, reciprocal, target and candidate value must be finite; k must be
strictly positive for a row that needs solving. No division by an arbitrary
hidden epsilon or silently skipped singular active row.

## Geometry and sign conventions

All scalar gaps have units metres. For every unilateral row, **C>=0 is feasible,
J*u=Cdot, lambda>=0, and u+=M^-1*J^T*lambda**. This convention fixes force signs.
Let body-local anchor offsets transformed into world vectors be ra, rb; world
anchor positions are A=qA+ra and B=qB+rb. Let d=B-A, l=|d|, n=d/l.
For any direction n, the relative-anchor row has A terms `(-n,-cross(ra,n))`
and B terms `(n,cross(rb,n))`; omit a world endpoint. A row's angular coefficient
therefore has metre units. Contact normals point from the lower-ID body A to B.

- Rod: bilateral C=l-L and the relative-anchor row above. Both positive and
  negative multipliers are allowed; no compression clamp.
- Thread: unilateral C=L-l and the *negative* relative-anchor row. Positive
  lambda pulls anchors together and cannot push a slack thread apart. Thread
  impacts are perfectly inelastic in the constrained normal coordinate (e=0).
- Hinge: two bilateral gaps Bx-Ax and By-Ay, with relative-anchor rows for ex
  and ey. Rotation stays free; off-centre anchors correctly couple angular
  velocity. Record either both residual components or their explicit norm.
- Disk contact: C=|qB-qA|-(rA+rB), normal row with contact arms +rA*n and -rB*n.
  The normal angular coefficients are zero for disks. Tangent t=(-ny,nx) uses
  those same surface arms; it includes spin and relative sliding. Positive
  normal impulse separates disks. Coulomb tangent impulse may have either sign.

Coincident centres of contacting disks have undefined normals and reject;
positive-length rod/thread coincidence and positive-rest spring coincidence
need a specified policy (default reject when a direction is required). Hinge
coincidence is its valid target and does not need a normalized distance.
Zero-rest coincident springs may use the well-defined force on B
`F_B=-k*d-c*vrel` (and `F_A=-F_B`), with documented isotropic damping at coincidence; do not normalize a zero
vector. For nonzero length, a different axial-damping convention must be
explicitly documented, including its coincidence limit.

Uniform disk I=m*r^2/2; point inverse inertia zero. Forces include m*g, authored
constant world forces and spring forces, with torque cross(r,F). Fixed bodies
have zero update; forces/reactions on supports do not prove isolated momentum
conservation. No extra damping or material combine policy: initial scene-wide
friction/restitution apply to every disk pair.

## Activation and one substep

Activation requires a nonempty scene with at least one dynamic body, structural
validation, finite positive representable dynamic mass/inertia and inverses,
finite transforms/forces/rows/observations, supported numeric scales and actual
observation budget. Initial bilateral position residual <=position tolerance
and |J*u|<=velocity tolerance. Initial unilateral C>=-position tolerance.
An approaching touching disk or taut outward-moving thread is a legitimate
impact initial condition: do **not** impose J*u>=0 before the first impulse.
Slack thread velocity is unrestricted. No silent authored pose/velocity repair.

For macro tick dt with N fixed substeps, h=dt/N; evaluate substep time from t0
plus the integer macro/substep index, checking representable advancement. A
returned macro timestamp is t0+tick*dt. Within each substep:

1. Copy the accepted candidate. Evaluate forces at the current pose/velocity
   and time; kick u*=u+h*M^-1*wrench. Fixed/point restrictions stay exact.
2. Trial drift q*=q+h*u*, including angle. Build trial rows. No accepted state
   or recording has changed. This is explicit spring integration; excessively
   stiff spring/damping timesteps are outside the accepted reference envelope.
3. Position-project q* with fixed finite iteration budget. Rebuild rows at each
   sweep/current geometry. For bilateral row, apply alpha=-C/k. For unilateral
   row apply alpha=max(0,-C/k) only when C<0. Change pose by M^-1*J^T*alpha;
   leave u* unchanged (split projection). Rebuild and measure final residuals.
   Stop when all bilateral |C| and unilateral max(0,-C) meet tolerance. Exhausted
   budgets fail, without returning a partially corrected state.
4. Call classical `validate_motion(from,trial,projected,tol)`. It must reject
   unsupported displacement/scale, nonfinite transforms, reversed/crossed
   geometry and excessive projection. Specifically detect any disk pair whose
   relative trial centre segment passes inside rA+rB-tol while both endpoint
   configurations are separated: this is unresolved pass-through, not a missed
   collision to publish. Also reject reversal through coincident disk centres.
   For links reject a normalized-direction reversal through zero separation.
   These checks are safety guards, not CCD. Root must approve documented
   projection/displacement bounds based on the spike; no unbounded correction.
5. At final projected geometry rebuild rows/J. Activate a unilateral row iff
   C<=position tolerance; all bilateral rows remain active. For each active
   disk normal freeze pre-impulse vpre=J*u*. Target b=-e*vpre when vpre is
   strictly below -cutoff, otherwise b=0. Thread b=0; bilateral b=0. Store b
   once for this substep; never recompute it from each partially solved velocity.
   A separating normal has b=0 and lambda=0 unless coupling requires correction.
6. Start u=u*, accumulated normal/bilateral impulses at zero (no warm start).
   In deterministic projected Gauss-Seidel sweeps compute delta=(b-J*u)/k,
   lambda_new=lambda+delta for bilateral or max(0,lambda+delta) for unilateral,
   and update u+=M^-1*J^T*(lambda_new-lambda). After each disk normal update,
   solve its tangent toward zero relative tangent speed with accumulation
   clamped to [-mu*lambda_normal,+mu*lambda_normal]. The tangent effective mass
   includes rotational terms. Never clamp a bilateral lambda or use tangent
   lambda as an independent compressive impulse.
7. Recompute residuals after each complete sweep. Bilateral |J*u| must meet
   velocity tolerance. For unilateral w=J*u-b, require w>=-tol and: if lambda>0,
   |w|<=tol; if lambda==0, no upper bound on separating speed. Tangent residual
   is projected: with bounds [-mu*lambdaN,+mu*lambdaN], interior lambdaT needs
   |vt|<=tol; lower-bound lambdaT permits vt>=-tol; upper-bound permits vt<=tol.
   When mu*lambdaN==0, friction impulse zero is always feasible and imposes no
   vt constraint. Recompute all residuals after other rows' updates.
8. Exhausted velocity budgets or any nonfinite state/diagnostic fail. Check
   final positions again, including rows rebuilt at final geometry; pose has
   not changed during the velocity solve. Accept this internal substep only
   after every bound passes. Return the macro result only if all N pass.

Slack-to-taut threads are handled when trial drift reaches/overshoots L; the
projection brings anchors to L and normal impulse removes outward anchor speed.
A substep ending slightly within the tolerance shell may activate early; its
error is bounded by the explicit shell and must refine with h/tolerance. Disk
bounces similarly occur at substep end. Record geometric corrections and test
impact position/timing error against smaller h. This is not exact event time.
Repeated gravity kick at rest may otherwise create bounce; the persisted cutoff
specifies which incoming speeds are inelastic. A zero cutoff preserves requested
low-speed restitution but can lead to numerical jitter; report the actual value.

## Results, diagnostics and transaction

`SceneStepResult2d` returns a new SceneState2d plus diagnostics. Minimum diagnostic
fields: substeps, position/velocity sweeps, row/contact counts, maximum bilateral
position/velocity residual, maximum penetration/thread violation, projected
friction residual, maximum and cumulative pose correction (metres, angular
correction separately rad), and stable-row normal/tangent impulses per accepted
substep. Bounds: <=152 normal rows/substep, <=120 tangents, <=1024 substeps;
prefer accumulating per-stable-row impulse sums across the macro tick rather
than retaining an unbounded substep log. Provide enough contact/link impulse
mapping for classical to compute body interval-average net impulse vectors.

Impulse sums have units N*s. Dividing by macro dt produces mean impulse force,
not instantaneous external force or acceleration. At t0 interval values are
unavailable. Angular impulses have N*m*s. Projection corrections are numerical
stabilization and are not hidden physical impulses; report them separately.
No absolute energy/momentum guarantee follows from passing residual tolerances.

Integrator functions take immutable input state/model and return Result; no
hidden mutable solver cache. Runtime swaps macro candidate and appends its
validated observation only after the whole macro tick succeeds. Failure retains
last state, time, recording, generation and snapshot, with contextual row/body
IDs and failed phase. Failed activation similarly preserves the active run.
Numerical settings and solver ID/version enter run metadata; same-build replay
is scoped to deterministic IDs/order/settings, never cross-platform proof.

## Required independent fixtures before acceptance

1. Free point under constant force/gravity: kick-drift gives exact velocity
   increment, first-order position error proportional to h; no second-order
   trajectory claim. Disk offset force torque sign and I=m*r^2/2 reference.
2. Two unequal disks, frictionless 1D impact: compare post-impact velocities to
   [mA*uA+mB*uB-mB*e*(uA-uB)]/(mA+mB) and
   [mA*uA+mB*uB+mA*e*(uA-uB)]/(mA+mB). Test e=1 and 0,
   low speed above/below cutoff, zero-cutoff low-speed bounce, separating
   contact, initial approaching contact and finite-time position refinement.
3. Oblique disk friction: vt includes spin, friction opposes slip, tangent
   impulse lies within mu*lambdaN; check angular/linear momentum for an isolated
   pair in a scoped fixture, with projection work explicitly accounted for.
4. Rod under tension and compression, anchored pendulum finite-horizon solution
   and timestep refinement; hinge at nonzero local offsets and anchor velocity
   residual; fixed supports excluded from isolated momentum assertions.
5. Thread initially slack, slack-to-taut, taut/outward impact, taut/inward slack
   release; lambda>=0 always and no compressive impulse. Independent scalar
   impulse reference and position/velocity residuals, then timestep refinement.
6. Small/large iteration budgets, coupled/redundant/infeasible rows, all-fixed
   rows, malformed indices/order, overflow/underflow, direction singularity,
   high-speed pass-through and exhausted budgets fail transactionally. Redundant
   constraints may converge; infeasible or unsupported singular systems fail.
7. Spring mode/frequency and damping/refinement against analytic references;
   document accepted h*omega regime and physical versus numerical damping.
8. Complete macro-step failure on a later substep preserves earlier accepted
   recording. Generated data and references are labelled simulated. An
   independent reviewer checks equations/units/references before milestone gate.

References for the specified maps and limitations: Catto, “Iterative Dynamics
with Temporal Coherence” (GDC 2005), sequential impulses/projected iteration;
Baraff, “Fast Contact Force Computation for Nonpenetrating Rigid Bodies”
(SIGGRAPH 1994), unilateral/friction complementarity; Hairer, Lubich & Wanner,
Geometric Numerical Integration, 2nd ed. (2006), first-order kick/drift splitting.
Those references motivate the equations; they do not validate this proposed
implementation or its yet-unmeasured numeric envelopes.

## Approved initial support envelope

Root chooses explicit conservative activation guards: masses 1e-6..=1e6 kg,
positive disk/link geometry 1e-6..=1e6 m, absolute positions <=1e6 m,
linear component speeds and angular speed <=1e6 SI. Physical compiler derives
finite inertia/inverses and force sums. Per-body trial drift and position
projection displacement must each be <=one quarter the smallest positive
authored radius/link length (geometry-free points use 1m); angular drift and
projection <=0.25rad. These are numerical support guards, not accuracy budgets.
The safety check and refinement fixtures must execute before acceptance.
Zero-rest springs use isotropic vector damping at coincidence, axial away
from coincidence; positive-rest springs and distance rows reject coincidence.
The nonlinear coincidence branch is documented rather than called smooth.

`SceneStepDiagnostics2d` additionally returns per-ID-body accumulated linear
and angular constraint impulses so physical interval averages can be formed
without applying the final Jacobian retrospectively to earlier substeps.
No project/UI dependency enters core or integrators.

Root runtime integration decision: the scene-session factory compiles the concrete
classical adapter. Runtime may depend on classical (already a dev dependency);
classical remains independent of runtime and integrators remain core-only.
No cycle or engine/renderer dependency is introduced. Runtime owns compile/swap
for authoring commands, so UI never constructs or evolves physical state.
