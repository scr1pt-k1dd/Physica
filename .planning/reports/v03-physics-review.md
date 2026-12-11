# Independent planar physics and dedicated stepper source review

Reviewer/owner: `/root/science_followup`, independent from physical/numerical
implementers. Date: 2026-12-11. Scope: compiled points/disks, forces, geometric
constraint rows, observations/safety guards and the copied dedicated integrator.
Owned paths: this report and independently authored
`crates/physica-classical/tests/scene_review_regressions.rs`. Dependencies:
approved authoring/stepping contract and source hashes below. No Cargo build,
native execution, implementation commit or production source edit by reviewer.

## Result and corrected findings

No unresolved source/science blocker found after two concrete safety/finite
findings were corrected by the integration owner. The result is scoped to the
identified source. Actual test execution, convergence fixtures through the real
physical adapter, runtime transaction/recording/native acceptance and milestone
closure remain with integration. Existing implementer tests are source evidence,
not independently authored verification. Three additional reviewer tests are
ready for root's serialized execution; no passing status is inferred here.

1. Previously only from→trial geometry was swept. Trial→projected translation
   could pass through a disk while both endpoints were separated and the net
   correction obeyed its cap. Independent counterexample: radii 1 m, fixed disk
   at (0,0), dynamic disk (-0.1,1.999)→(0.1,1.999) m. Both endpoint gaps are
   +0.0014996877341753 m, yet the segment has gap -0.001 m. Correction 0.2 m is
   below 0.25 m. Root now applies the same disk/link sweep checks to both drift
   and projection segments. Independent regression asserts rejection and also
   accepts a nearby fully separated 2.01 m-high segment to avoid an overbroad
   prohibition.
2. Finite-only local/world anchor/application offsets admitted unsupported
   enormous geometry. With near-parallel anchors around (1e308,1e308), finite
   individual angular Jacobians ~1.414e308 and omega=1.3 could yield +inf-inf
   in J*u. Comparing abs(NaN)>tolerance is false. Root now bounds local/world
   offsets and transformed anchor positions to the stated +/-1e6 m domain,
   explicitly finite-checks activation row speed, and checks tangent Jacobian
   terms too. Independent regression constructs the formerly finite structural
   draft and checks physical compilation rejects the unsupported anchor before
   it can hide a nonfinite residual. Huge tolerances do not legitimize NaN.

## Independent equation and dimension checks

For d=B-A, n=d/|d|, extension x=|d|-L and relative anchor speed vrel, force on A
is [k*x+c*(vrel.n)]n and force on B its negative. Spring potential k*x²/2 has
J units. Combining kinetic work with its derivative gives physical damping
rate -c*(vrel.n)²<=0 away from coincidence, including angular work at offset
anchors. The zero-rest coincident branch is isotropic F_A=c*vrel, giving
-c*|vrel|² dissipation at that branch. Its changed directional limit is expressly
documented; it is not a smooth-force claim. Positive-rest coincidence rejects.
Gravity is m*g and U=-m*g.q, with +y upward. Authored local offset force torque
is cross(R(theta)*r,F), positive CCW. Disk inverse inertia 2/(m*r²) is correct.

Anchor position R(theta)r+q and velocity v+omega*(-ry,rx) are consistent.
Differentiating d along direction n gives A terms (-n,-cross(ra,n)) and B terms
(n,cross(rb,n)). Production matches this for distance rods and hinge Cartesian
components. Thread negates gap and row: C=L-|d|>=0, so positive impulse shortens
anchor separation and cannot compress a slack thread. A world anchor contributes
no velocity/body term; fixed body inverse masses are zero. Coincident hinges
remain valid while distance rows requiring a direction reject coincidence.

Disk normals point from lower-ID A to B with C=centre_distance-rA-rB>=0.
Normal rotational coefficients vanish. Tangent t=(-ny,nx) uses surface offsets
+rA*n and -rB*n, hence both angular coefficients equal -radius. Independent
reviewer test derives surface speeds directly: for rA=rB=1, vyA=2, vyB=5,
omegaA=0.4, omegaB=0.7, relative tangent speed is
(5-0.7)-(2+0.4)=1.9 m/s. This differs from simply subtracting centre velocities
and checks both spin signs without using production helper formulas.

Kinetic energies m|v|²/2 and I*omega²/2, momentum m*v, and angular momentum
cross(q,m*v)+I*omega have correct SI units. Fixed-body gravitational potential
is an arbitrary constant offset in time, not evolving kinetic energy.
Continuous force/acceleration observations contain gravity/applied/spring terms;
constraint/contact impulses are separate and no total-energy conservation claim
is made under arbitrary applied loading, damping, impact or projection. Hinge
recorded residual is its explicit metre separation norm, with per-axis rows.
The maximum 14*16+16+8=248 observation channels respect the current 256 cap.
All observations are finite and labelled simulated.

Structural authoring validation remains separate from compiled activation.
Body mass, positive geometry, centre/speed and anchor limits are explicit;
fixed poses/velocities and point zero rotation cannot evolve. Initial bilateral
position AND anchor-velocity residuals are checked, but unilateral approaching
contact/taut outward thread is correctly accepted as a legitimate impact.
At least one dynamic body is required. Fixed/fixed hard constraints reject;
fixed/fixed collider pairs are ignored. Step displacement/projection and angular
correction are bounded; swept checks reject unresolved pass-through and direction
reversal. These guards are conservative domain restrictions, not CCD or accuracy
budgets. Current global length scale starts at 1 m and takes minima, making the
cap stricter than quarter-length for all-geometry-above-1 m scenes; this is a
nonblocking conservative support choice and should stay documented.

## Independent stepper reasoning

The implementation follows approved kick→trial drift→position projection→final
geometry velocity impulses. Force/torque kicks use inverse mass/inertia; fixed
records remain unchanged. Nonlinear projection rebuilds rows after each changed
row and uses alpha=-C/k for bilateral/violated unilateral rows, with
k=J*M^-1*J^T>0. Position correction multiplier has units kg*m, unlike velocity
lambda in N*s. All finite/domain/index/effective-mass checks precede indexing
and division, rows have stable bounded identities, and failed candidate work
cannot mutate the immutable caller state.

Velocity targets are frozen before partial impulses from the kicked velocity
at the final geometry. Disk target is -e*vpre only for vpre<-cutoff, otherwise
zero. Sequential accumulated multipliers are unrestricted for bilateral rows,
clamped nonnegative for normal/thread rows. Tangent accumulation is clamped to
[-mu*lambdaN,+mu*lambdaN] and includes disk spin in effective mass. Residual
checks have the correct complementarity signs: w=J*u-target>=-tol; positive
normal lambda also needs |w|<=tol; a zero-lambda separating row is free.
At lower tangent bound vt>=-tol, upper vt<=tol, interior |vt|<=tol. Zero bound
imposes no impossible no-slip constraint. Rechecking after full sweeps detects
coupled-row disturbances; exhausted budgets fail without weakening tolerances.

Independent exact rational calculation for a single isolated frictionless row:
mA=2 kg, mB=3 kg, initial (uA,uB)=(1,-1) m/s gives k=5/6 kg^-1 and
lambda=12(1+e)/5 N*s. Thus vA=(-1-6e)/5, vB=(-1+4e)/5, momentum=-1 kg*m/s
and vB-vA=2e. A standard-library Fraction computation independently produced:
e=0 -> (-1/5,-1/5), e=2/5 -> (-17/25,3/25), e=1 -> (-7/5,3/5).
For the implementer oblique fixture, kT=5/2 kg^-1, mu=1/5, e=0 gives saturated
lambdaT=12/25 N*s and final slip -14/5 m/s, satisfying the upper-bound sign.
These arithmetic checks substantiate the scoped reference fixtures; they do
not establish every multi-contact convergence case or long-time conservation.

Per-body linear/angular impulse accumulation occurs using each substep's actual
Jacobian, rather than applying a final Jacobian to an earlier aggregate.
Projection corrections remain separate numerical diagnostics. Whole-macro
return occurs only after all internal substeps and finite residual checks.
Time evaluations come from macro time plus integer substep fractions; runtime
must still supply macro time from its fixed-index clock. The method is first
order, resolves impulses late, can change energy/angular momentum through
projection, and has explicit stiffness/scale limits. All stronger claims remain
excluded by source docs and this review.

## Remaining integration evidence

Root should run both original packages and the independent three-test file in
the exclusive Cargo slot, then finite-horizon pendulum/spring/impact refinement
using actual compiled physical rows (the numerical test fixture uses simplified
analytical rows). Runtime must prove failed activation/later-substep failures
preserve accepted time, state and recording. Native author/edit/run/save/reopen
and observation/impulse labelling are outside this source check. Cross-platform
bitwise replay and arbitrary-scene energy/momentum guarantees are not claimed.

## Source identity

```text
425c419df42396b34823501786011d01b072a5bd1a7c254cee691702e3e634b0  crates/physica-core/src/scene_dynamics.rs
066864f6cc2ec8013dda0283f5e34f0ca3c0fdfc94d02c1dfeb8f3daa3edc0c9  crates/physica-classical/src/scene.rs
c77a2af813be0c4b8b49355d105667fd685efd61debf160e537789ad1c5b5024  crates/physica-classical/tests/scene_physics.rs
f6239c002fd8e45ff879eb966b9c1e6dac5768ab81ad0328a039b6c8b71dbe93  crates/physica-classical/tests/scene_review_regressions.rs
7410b00a7de606e50598b187b01ae9c5e24929088ec8d54077addd0f991c5676  crates/physica-integrators/src/scene.rs
1b5a84e8b65a0b0a3f51acb17c86245f78829bf0bd6092b6bb3fd33ba25812c5  crates/physica-integrators/tests/scene_stepper.rs
90567385e65ba8a7c78744907b727ae48961054dee3b7e31ccfaaf74548bef20  .planning/contracts/scene-stepping.md
```
