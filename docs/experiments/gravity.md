# Gravity experiments — simulated SI data

Owner: gravity implementation; model source is `physica-classical/src/gravity.rs`.
Four stable model IDs/version 1 appear below. Every parameter stores an explicit
canonical SI unit and seven-base-dimension vector. Default G is
6.67430×10⁻¹¹ m³/(kg·s²); editable G represents a declared Newtonian coupling,
never an implicit normalization of time, mass or distance.

All systems are planar, with x/y a right-handed plane and +z out of the page.
Their z position/velocity/acceleration channels equal zero. No relativity,
finite-size bodies, collisions, merging, dissipation or softened potential is
included. A **positive stopping separation** is checked at every derivative and
observation evaluation. An evaluated distance at or below this threshold rejects
the candidate; this is not exact event localization or continuous collision
detection. A coarse solver can skip an encounter, so resolve the close-approach
timescale and compare refined steps. Metadata bounds keep input finite but do
not establish a useful accuracy range for every accepted combination.

## Two-body Kepler orbit — classical.kepler-orbit

The state is `[x,y,vx,vy]`, where r=r₂−r₁ and v=v₂−v₁. The origin follows a
stationary center of mass. Let M=m₁+m₂ and μ=GM (m³/s²). Evolution is

ṙ=v, v̇=−μr/|r|³.

Observed physical positions are r₁=−m₂r/M and r₂=m₁r/M, and velocities and
accelerations use the same factors. Consequently the plotted body coordinates
are barycentric, not the relative state. The reduced mass is mᵣ=m₁m₂/M;
kinetic energy is mᵣ|v|²/2 and potential energy is −Gm₁m₂/|r| in J.
Angular momentum is mᵣ(r×v)z in kg·m²/s. Both bodies respond to the force;
there is no infinitely massive fixed center approximation.

Specific energy ε=|v|²/2−μ/r has units m²/s². Authored initial conditions must
have ε<−10⁻¹⁰μ/r, nonzero resolved angular momentum h=(r×v)z and periapsis
rₚ=h²/[μ(1+e)] above the stopping distance. The eccentricity vector is
`((v²−μ/r)r−(r·v)v)/μ`. Its magnitude is e<1. Radial, parabolic and poorly
resolved near-parabolic orbits are excluded explicitly. Semimajor axis
`a=−μ/(2ε)` gives the osculating period `2π√(a³/μ)` in seconds. This channel
is recomputed from the numerical state; it is a diagnostic, not a period event
measurement or conservation guarantee.

The analytical comparison uses the **authored initial orbit**, fixed at t=0.
Let p be the periapsis unit vector and q the in-plane perpendicular chosen in
the direction of the signed angular momentum. Solve the monotonic elliptic
Kepler equation `E−e sin E=M₀+nt`, with `n=√(μ/a³)`, by bounded bisection;
then `r=a(cos E−e)p+a√(1−e²)sin E q`, with its differentiated velocity.
This handles general initial anomaly, rotation and clockwise motion. Circular
orbits use the initial radius direction when eccentricity is exactly zero.
Reference body channels apply the same barycentric factors as the numerical
body channels. Floating-point references are finite precision.

## Hyperbolic scattering — classical.gravity-scattering

This uses the same physical two-body interaction kernel with an explicitly
**unbound** authored orbit, not a new force law. Its experiment measures
asymptotic scattering quantities and compares against the hyperbolic trajectory.
It requires ε>10⁻¹⁰μ/r, e>1 and nonradial rₚ beyond the stopping separation.
The hyperbola has `a=μ/(2ε)>0`, `v∞=√(2ε)`, impact parameter
`b=|h|/v∞`, and positive deflection magnitude `δ=2 asin(1/e)` rad. The sign
of h still determines orientation. These quantities follow from instantaneous
orbital elements; finite-step drift in them measures a numerical discrepancy.
They are asymptotic values, not the angle between velocities at finite endpoints.
An incoming or outgoing initial condition is supported.

With hyperbolic anomaly H, the authored reference solves
`e sinh H−H=M₀+nt` by bounded bisection. It uses
`r=a(e−cosh H)p+a√(e²−1)sinh H q` and the differentiated velocity,
`Ḣ=n/(e cosh H−1)`. The reference returns an error when its finite evaluation
domain cannot represent the anomaly; overflow is never accepted as data.
Default trajectory passes periapsis near the origin; use dt≈0.005 s over 20–30 s
for an initial comparison, then refine for the desired observable tolerance.

## Three interacting bodies — classical.three-body-gravity

State ordering is
`[x₁,y₁,x₂,y₂,x₃,y₃,vx₁,vy₁,vx₂,vy₂,vx₃,vy₃]`.
Each pair is evaluated once, with reciprocal physical forces:

ṙᵢ=vᵢ, v̇ᵢ=Σⱼ≠ᵢ Gmⱼ(rⱼ−rᵢ)/|rⱼ−rᵢ|³.

Observations include all three bodies, total kinetic energy, pair potential
`−Σᵢ<ⱼ Gmᵢmⱼ/rᵢⱼ`, total energy in J, total angular momentum about the fixed
inertial origin, total linear momentum in kg·m/s and center of mass in m.
Center of mass need not be at rest for arbitrary editable initial velocities.
Reciprocal pair forces imply the continuous equations conserve total momentum,
angular momentum and energy, but generic explicit numerical steps do not
preserve these exactly. Drift and finite-time convergence must be checked.
Long chaotic trajectories need not coincide after refinement.

The default is an equal-mass equilateral central configuration rotating about
its barycenter: radius R=5 m, pair separation d=√3R and angular speed
`n=√(3Gm/d³)`. This provides a separate exact finite-time reference test; it
is an unstable symmetric configuration, not a long-duration stability claim.
Default step 0.01 s over roughly one 36 s rotation is a useful starting point.

## Physical circular restricted three-body — classical.restricted-three-body

The primary masses m₁,m₂ travel on a prescribed circular separation a. In the
counterclockwise frame rotating with `n=√(G(m₁+m₂)/a³)`, they are stationary
at `x₁=−ηa`, `x₂=(1−η)a`, with η=m₂/(m₁+m₂). The state
`[x,y,vx,vy]` belongs to a passive test particle. Its inertial mass scales
energy diagnostics but never changes the trajectories or the primaries. This
restriction is a modeling assumption even when a large diagnostic test mass
is entered; no backreaction is computed.

Let rᵢ=√((x−xᵢ)²+y²). The rotating-frame equations are

ẍ=+2n ẏ+n²x−Σᵢ Gmᵢ(x−xᵢ)/rᵢ³,
ÿ=−2n ẋ+n²y−Σᵢ Gmᵢy/rᵢ³.

The signs are counterclockwise n>0 and Coriolis acceleration −2Ω×v.
The centrifugal term is +n²(x,y). The dimensionful Jacobi diagnostic is

`C=n²(x²+y²)+2ΣGmᵢ/rᵢ−vx²−vy²` (m²/s²).

The effective energy is `−m_test C/2` J; its potential is
`−m_test(ΣGmᵢ/rᵢ+n²r²/2)`. This is a rotating effective energy, **not** the
inertial kinetic-plus-gravitational energy of three reciprocal bodies.
Observed body 1 is the test particle, body 2 is primary m₁, body 3 is primary
m₂. The primaries' observed velocities/accelerations are zero **in the rotating
frame**. Triangular equilibria lie at
`x=(1/2−η)a`, `y=±√3 a/2`; equilibrium existence does not imply stability
for every mass ratio. The default η=0.1 is outside the usual stable L4/L5 range.
The default test particle starts slightly away from L4 to show motion. There
is no guaranteed bounded orbit for an arbitrary configuration.

## Solver compatibility and numerical evidence

All state variables use SI q followed by corresponding velocities. Kepler,
scattering and inertial three-body accelerations are velocity independent and
explicitly opt into the standard mechanical solver capability. CR3BP's Coriolis
term is velocity dependent: standard velocity Verlet and leapfrog are rejected.
RK4 and adaptive RK are available; none of these facts establishes exact energy
preservation or symplecticity. Timesteps, tolerances and accepted/rejected
adaptive diagnostics remain runtime responsibilities.

Implementation tests check a circular orbital period and fourth-order RK4
refinement; arbitrary ellipse/hyperbola orientation and initial anomaly against
the authored reference; signed scattering asymptotes; reciprocal unequal-mass
forces and the equilateral exact rotation; L4 equilibrium in SI; Coriolis signs
and finite-time Jacobi refinement; finite/domain/shape rejection and immutable
parameters after rejected configuration. These are implementer-authored tests;
independent scientific review and the integrated native workflow are separate
acceptance gates. Current executed scope appears in
`.planning/reports/v04-gravity.md`.

References: OpenStax University Physics Vol. 1 §13.5 (Kepler laws);
Bryan Weber, *Orbital Mechanics & Astrodynamics*, “Circular Restricted Three-Body
Problem” and “Hyperbolic Trajectories (e>1)”. The source metadata links those
pages. The default numerical G follows the 2018 CODATA recommendation; adjusting
it changes the declared model coupling, not the unit system.
