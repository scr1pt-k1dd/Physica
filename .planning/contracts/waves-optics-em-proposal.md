# Milestone 0.5 waves, optics and electrodynamics — proposal

Owner: `/root/v05_contract`, 2026-12-11. This file is a proposal for Agent00;
production implementation is not authorized by this document. No source, manifest,
lockfile, runtime schema or approved contract is changed here. Dependencies:
V1-GATE-04; tasks V1-WAVE-05, V1-OPTICS-05, V1-EM-05, V1-FIELDVIEW-05; the twelve
existing milestone-0.5 records in v1_inventory.json. Existing 0.4 work is preserved.

## Scope and ownership

Twelve distinct experiments are mandatory: three waves, four optics and five EM.
None is counted accepted until independent science review and a complete native
edit/project/worker/view/plot/CSV journey exists. Static spatial experiments use
actual fields/ray geometry, not a renamed dynamics preset. All readings are
simulated, all floating-point state/parameters/observations use finite f64 SI.

Proposed implementer allocation after approval:

- Wave owner: isolated worktree; classical `waves.rs`, `waves/` submodules,
  docs/experiments/waves.md, wave tests and v05-waves implementation report.
- Optics/EM owner: isolated worktree; classical `optics.rs`, `electrodynamics.rs`
  and corresponding submodules, docs/experiments/optics.md and
  electrodynamics.md, scoped tests and implementation report. This can be split
  into two sequential owners if one review slot is needed.
- Agent00: shared core hooks below, serialized integrator/runtime integration,
  lib exports, catalogue/project recognition, field/ray/string viewport,
  workflow tests, user guide, planning/inventory/version/package/publication.
- Independent reviewer: equations/dimensions/limits, separate fixtures, review
  report and final source hashes. Implementer tests are not independent review.

Public family pattern matches 0.4: `WaveExperiment::{String,DispersiveChain,
Interference}`, `OpticsExperiment::{SingleSlit,DoubleSlit,RayInterface,ThinLens}`,
`ElectromagneticExperiment::{Charges,Dipole,Cyclotron,CrossedFields,Rlc}`;
`ALL`, `id()`, `title()` and `FamilyModel::new(kind)`. Each implements the domain
interface with immutable parameters and transactional `with_parameters`. Root owns
final lib.rs exports. IDs below are proposed exact stable strings, model version 1.
No new dependency is required. One Cargo process at a time, -j 2, root grants slot.

## Two shared decisions requiring integration-owner approval

1. Add a default model hook `maximum_step_s() -> Result<Option<f64>>`, default
   None, to the core domain interface. It expresses a conservative admitted
   **internal** step interval for this spatial discretization, not an accuracy
   guarantee. String/lattice return the finite positive limit derived below.
   Every public integrator checks it before derivative work; runtime additionally
   checks the authored macro dt at candidate construction and parameter/solver
   reconfiguration. For this bounded first implementation, reject a macro dt
   larger than the limit for adaptive RK too: its internal steps cannot exceed
   the admitted macro interval. This conservative output restriction is disclosed,
   with no claim that adaptive output spacing itself is a CFL condition. Reject
   invalid/zero/nonfinite hook values. No silently reduced user dt. Tests cover
   public stepping and transactional worker reconfiguration at/above the bound.
   A future ability to decouple a coarse output grid from smaller accepted
   internal steps is outside this milestone and is not needed for the defaults.
2. Add a default `evolution_kind() -> EvolutionKind`, where
   `EvolutionKind::{Differential,Static}` is core-owned and defaults Differential.
   Optics and fixed-charge maps return Static, require an empty physical state,
   and evaluate one immutable sample at t=0 after construction/reconfiguration.
   They have no dummy phase, scan position, fake mechanical coordinate or
   meaningless numerical integration. Runtime Start/Step rejects with a clear
   static-evaluation message; reset/reconfigure reevaluates t=0 transactionally.
   UI disables dynamic controls/solver edits and explains that authored changes
   trigger the calculation. Existing authored project solver fields stay
   backwards compatible and dormant for static models; run metadata identifies
   `solver_id="static-evaluation"`, version `1`, and explicitly documents that
   its retained SolverConfig is dormant authoring compatibility metadata, not a
   numerical method that was executed. Dynamic metadata semantics are unchanged.
   Alternatively a later typed static session can replace this capability; that
   larger abstraction is unnecessary for five concrete static experiments now.

The `OdeModel` source documentation currently excludes PDE/discrete/stochastic
systems masquerading as ODEs. Root must explicitly clarify the narrow admitted
case before implementing waves: a documented **method-of-lines finite-dimensional
ODE approximation** to a PDE is an ODE with fixed spatial metadata, not an exact
PDE solver. A physical mass-spring chain has continuous-time ODE evolution even
though space is a lattice. Static capability likewise needs honest trait docs.
There is no impulsive, stochastic or hidden mutable model capability here.

No persisted project schema change, new field DTO, circular dependency, GPU
compute, plugin mechanism or UI physics calculation is needed. The two additive
core hooks and their dependent integration wait for Agent00's explicit decision.

## Observation and field contract

Reuse `ObservationSample` and `Observable`; retain the runtime caps of 256 values,
16 KiB aggregate text, 4096 state variables, 64 MiB recording and project/CSV size
bounds. A fixed small grid has a measured product need and fits the existing
representation. It is not a general field-storage abstraction.

- Every observed coordinate is supplied by the model in m. UI never computes
  nodes, ray bends, wave phase, field strength, intensity or physical geometry
  from authored parameters. Runtime snapshots remain immutable.
- Bounded regular 2D grid: `field_rows`, `field_columns` are exact positive integer
  dimensionless (`1`) observations; row-major index i is stable for each model
  version. `field_i_x`, `field_i_y` carry m. Scalar maps add `field_i_value`;
  vector maps add `field_i_vector_x/y` with one common physical unit/dimension.
  Optional `field_i_valid` is exactly 0 or 1, dimensionless. The model validates
  grid shape and emits complete finite rows. Fixed topology and canonical
  dimensions do not change during a run; reconfiguration starts a new generation.
- Scalar heatmap: at most 7×7 nodes (149 channels including shape, before a few
  summary/probe values). Vector-plus-potential field: at most 5×5 nodes with
  x/y/value/vector_x/vector_y/valid (152 channels including shape). Prefer 5×5
  for the evolving interference demonstration to leave room for probe/reference
  values. Grid dimensions are fixed model-version constants, not state-changing
  parameter edits. View center/span may be bounded authored SI parameters.
- Invalid Coulomb exclusion cells have valid=0 and finite placeholder zeros;
  the zero is explicitly not a physical reading. UI masks them, and CSV retains
  the validity channel. No NaN/infinity in a sample. A probe in an exclusion disk
  rejects candidate parameters instead of producing a fictitious reading.
- UI validates uniqueness, simulated provenance, finite coordinates, expected
  dimensions/units, exact grid integers and bounds before allocating. Missing,
  mixed or malformed grids display an unavailable message. It does not infer
  a dimension from a model title or a unit from a numeric range.
- Heatmap interpolation is labelled a display interpolation between sampled
  values; no resolution claim follows from pixel count. Colorbar gives actual
  scalar units and numeric range. Electric arrows have V/m legend and explicit
  display scale m/(V/m); normalization is a selectable display operation and
  labelled. Scalar auto-range must handle a constant map and zeros without
  division by zero. Zoom/pan/color controls affect presentation only.
- One-dimensional wave arrays: fixed `wave_i_x` (m), `wave_i_y` (m), optionally
  `wave_i_velocity` (m/s); integer `wave_nodes` (1). Draw string/chain segments
  only between supplied points. Their coordinates are physical sample geometry,
  not the generic particle trajectory. Probe and energy channels remain available
  to the ordinary time plot. Periodic-chain wrap is explicitly a boundary
  convention; do not draw the last-to-first line as a physical end spring unless
  the source supplies that geometry.
- Ray geometry uses `ray_KIND_start_x/y`, `ray_KIND_end_x/y` in m plus
  `ray_KIND_valid` in 1, KIND incident/reflected/transmitted and lens rays as
  documented below. Directions and finite segment endpoints come from physics.
  Source identifies virtual back-projection; UI may draw it dashed. No UI Snell
  or lens equation. Particle coordinates keep the existing `position_x/y/z`,
  `velocity_x/y/z`, `acceleration_x/y/z`, optional `force_x/y/z` conventions.
- Use short labels so actual total text remains <=16 KiB. All `reference_*`
  channels are explicitly analytical/reference comparisons and keep physical
  dimensions. Reference channels are calculated from authored initial data,
  never fitted to current numerical state.

## Waves

### classical.string-wave — fixed-end string continuum approximation

Underlying equation mu*y_tt=T*y_xx, x in [0,L], y(0,t)=y(L,t)=0. mu is kg/m,
T is N; c=sqrt(T/mu), m/s. Use 33 fixed nodes, 31 interior unknowns, dx=L/32;
state `[y_1..y_31,v_1..v_31]`, units m and m/s. Evolution is the centered
method-of-lines ODE yddot_i=c²(y_(i-1)-2y_i+y_(i+1))/dx²; endpoints are exactly
fixed boundary data. Declare 31-DOF velocity-independent mechanical capability.
Initial y_i=A*sin(n*pi*x_i/L), initial v_i=0, exact integer n in 1..8. Require
positive finite L,T,mu and |A|*n*pi/L<=0.1 (linear small-slope domain).

Maximum step is 0.9*dx/c. Eigenfrequencies of this semidiscrete problem are
omega_n,h=2c/dx*sin(n*pi/(2*32)); highest frequency <2c/dx, so the admitted
bound has h*omega_max<1.8. It is within the imaginary-axis stability interval
of RK4 and the h*omega<2 interval of the admitted mechanical methods. This does
not establish exact energy or accuracy. Publish probe displacement, midpoint
velocity, semidiscrete kinetic+elastic energy J, continuum omega_n=n*pi*c/L,
and discrete omega_n,h, all clearly labelled. A midpoint node is a poor probe for
even modes; use a fixed noncentral probe node or expose both center and quarter.

Default L=1 m, T=1 N, mu=1 kg/m, A=.02 m, n=1, dt=.002 s, 1000 steps (2 s).
Tests: boundary zeros, exact semidiscrete single-mode motion, temporal RK4
refinement and independent spatial 17/33/65-node fixture approaching continuum
frequency. The production schema stays fixed at 33 nodes; fixture resolution
need not be exposed as a mutable model parameter.

### classical.dispersive-chain — physical periodic lattice

32 identical masses m at equilibrium sites x_j=j*a, j=0..31; periodic indices.
Small transverse displacement q_j obeys m*qddot_j=K(q_(j-1)-2q_j+q_(j+1)).
Here a (m), m (kg) and K (N/m) describe actual discrete hardware, not a numerical
continuum mesh. State `[q_0..q_31,v_0..v_31]`; mechanical capability is 32 DOF,
velocity independent. Initial superposition of two integer lattice modes
n1,n2 in 1..15 with separately editable bounded amplitudes demonstrates distinct
phase/group behavior; require the authored modal envelope
2*(|A1|*sin(pi*n1/32)+|A2|*sin(pi*n2/32))<=.1*a, which bounds neighboring
slope in the exact two-mode linear trajectory, and validate finite state domains. Expose q_j through wave node geometry.

Dispersion omega(k)=2sqrt(K/m)|sin(ka/2)|, k_n=2*pi*n/(32*a). Group speed on
0<ka<pi is a*sqrt(K/m)*cos(ka/2), m/s. Admit max step .9*sqrt(m/K), because
omega_max=2sqrt(K/m). Publish omega_n1/n2, group speeds, probe and discrete
energy sum(m*v_j²/2+K*(q_(j+1)-q_j)²/2) in J. Compare both superposed modes
against independent discrete Fourier eigenmodes. A periodic zero mode is valid
but is excluded from authored mode indexes for this demonstration.

Default a=.1 m,m=1 kg,K=1 N/m,n1=3,n2=9,A1=.002 m,A2=.001 m,
dt=.02 s,1000 steps (20 s). String and lattice are distinct target physics:
continuum convergence is required for the former; physical lattice dispersion
at fixed a is required for the latter, not a renamed string preset.

### classical.wave-interference — two coherent acoustic plane-wave sources

Use lossless linear acoustics with density rho (kg/m³), c (m/s), angular
frequency omega (rad/s) and two equal-and-opposite propagation angles +/-alpha
from +x, |alpha|<=pi/3. The pressure waves are
p1=P1*cos(k*(cos(alpha)*x+sin(alpha)*y)-phase),
p2=P2*cos(k*(cos(alpha)*x-sin(alpha)*y)-phase+delta), k=omega/c.
State `[phase]` in rad, phase'=omega; this is a genuine harmonic source phase,
not a dummy evolving coordinate for a static plot. No mechanical capability.
The time-averaged **x-directed acoustic energy flux** is
I_x=cos(alpha)/(2*rho*c)*(P1²+P2²+2P1P2*cos(2k*sin(alpha)*y-delta)), W/m².
For these symmetric directions, v_x=cos(alpha)*(p1+p2)/(rho*c), so this flux
identity follows from <p*v_x>; do not label the scalar total vector magnitude.

5×5 map emits I_x and supplied x/y coordinates, probe emits instantaneous
pressure Pa and analytical reference pressure using authored initial phase plus
omega*t. Editable P1/P2/delta/alpha show constructive/destructive fringes; rho,c,
omega positive finite, P1+P2<=.01*rho*c² enforces the declared small acoustic
perturbation scale. Default rho=1.2,c=343,omega=2*pi*100,alpha=.2,P1=P2=1 Pa,
delta=0, spatial span 10 m,dt=.0002 s,1000 steps (.2 s). Publish fringe spacing
pi/(k*|sin alpha|) only when sin alpha is nonzero; at alpha=0 explicitly mark
spacing unavailable rather than emit infinity. Test equal-source cancellation,
unequal-source contrast and independent time integration of p*v_x.

## Optics: static evaluation, zero-dimensional physical state

All four publish one t0 simulated observation and actual source-computed geometry
or profiles. Project save/reopen and CSV still apply; dormant solver settings do
not turn a static experiment into a numerical trajectory. All initial geometry
and measurements are editable authored parameters. Units for angle are rad,
indices/magnification dimensionless (`1`), intensity W/m².

### optics.single-slit

Monochromatic scalar Fraunhofer diffraction of a uniformly illuminated width a:
I(theta)=I0*sinc(beta)², beta=pi*a*sin(theta)/lambda; sinc(0)=1 by a stable
series/branch, not 0/0. Screen y at distance D has theta=atan2(y,D) computed in
physics. 49-point profile or 7×7 map, coordinate supplied in m. I0 is the
specified on-axis screen intensity W/m², not total power. Positive a,lambda,D;
require D>=10*a²/lambda as an explicit conservative far-field admission rule,
and a>=5*lambda for the adopted scalar aperture approximation. Bounds are
adopted teaching-domain criteria, not universal wave-optics accuracy proofs.
Default lambda=500e-9 m,a=50e-6 m,D=1 m,I0=1 W/m²,screen half-width=.03 m.
Test center, first minima sin(theta)=lambda/a, symmetry and far-field rejection.

### optics.double-slit

Two equal finite slits width a, center separation d>a, fully coherent:
I(theta)=I0*sinc(pi*a*sin(theta)/lambda)²*cos(pi*d*sin(theta)/lambda)²,
where I0 is the **combined on-axis intensity**, not one-slit intensity. Allow
coherence gamma in [0,1] only if implemented with the correctly normalized form
I=I0*sinc(beta)²*(1+gamma*cos(2delta))/(1+gamma), delta=pi*d*sin(theta)/lambda;
gamma=1 recovers the stated equation. A phase offset needs a separately defined
normalization; omit it from the minimum model to avoid hidden changes to I0.
Require D>=10*(d+a)²/lambda and a>=5lambda. Default lambda=500e-9,a=20e-6,
d=100e-6 m,D=1 m,I0=1 W/m²,gamma=1,screen half-width=.03 m.
Test finite-envelope minima, fringe spacing near axis, gamma=0 envelope and
nonnegative intensity. This includes aperture diffraction, distinct from the
acoustic two-plane-wave flux experiment.

### optics.ray-interface

Planar interface y=0, n1 medium y<0, n2 medium y>0, incident ray travels toward
+x,+y with angle theta_i from +y normal, theta_i in [0,pi/2). Reflection angle
is theta_i. Snell n1*sin(theta_i)=n2*sin(theta_t); when ratio>1, transmission
is unavailable and total internal reflection is explicitly flagged. At critical
ratio=1, theta_t=pi/2 is a finite tangential limit, not an error. Use tolerance
only for roundoff at a documented comparison boundary, never clamp a truly
supercritical ray into transmission. Emit incident/reflected/transmitted segment
endpoints and validity plus angles. No Fresnel power fraction is claimed by a
ray-direction-only model. Default n1=1,n2=1.5,theta_i=pi/6,ray length=1 m.
Test vacuum-to-glass, reversible Snell, critical limit, TIR and nonfinite bounds.

### optics.thin-lens

Lens plane x=0, object at x=-u,y=h, u>0, signed f!=0; image v=f*u/(u-f),
magnification M=-v/u. v>0 real image, v<0 virtual. Declare thin, paraxial,
monochromatic geometry, with |h|/u<=.1 and supplied ray heights/slopes within
an explicitly bounded small-angle domain. Emit source-computed principal ray
segments (center ray; initially parallel ray; optional focal ray), image marker,
image_finite and real/virtual flags. At u=f>0, emit image_finite=0 and parallel
outgoing rays; omit image-distance/magnification channels because there is no
finite image, rather than write huge numbers or infinite sentinels. For near-focal
finite cases whose geometry overflows bounded presentation domain, reject with
context; do not silently cap a computed image. Default u=.3 m,f=.1 m,h=.01 m;
v=.15 m,M=-.5. Test converging real/virtual, diverging lens, exact focal and
paraxial-domain rejection. Back-projections are explicitly virtual geometry.

## Electrodynamics

### em.electrostatic-charges — static Coulomb field and potential

Two authored fixed charges q1,q2 (C) at (-d/2,0),(+d/2,0), d>0 m, vacuum k_e
in N*m²/C². E(r)=k_e*sum(qi*(r-ri)/|r-ri|³), V(r)=k_e*sum(qi/|r-ri|).
E units V/m (=N/C), potential V. 5×5 vector/potential map with exclusion radius
r_min>0 around each point charge; mask excluded cells, reject an excluded probe.
No softened charge, no hidden finite-size model. Zero net charge is admissible;
zero individual charges contribute exactly zero without singular evaluation.
Default q1=1e-9,q2=-1e-9 C,d=.4 m,k_e=8.9875517923e9 N*m²/C²,r_min=.01 m,
view half-span=1 m. Test single-charge limit, equal-charge symmetry, dipole far
field scaling and independently differentiated -grad V≈E away from exclusions.

### em.electric-dipole — nonlinear rigid dipole in uniform E

A fixed-center rotor has dipole p (C*m), inertia I (kg*m²), angle theta from
+Ex, and angular rate omega (rad/s), +z counterclockwise. Uniform E=(E,0,0)
V/m; theta''=-(p*E/I)*sin(theta), tau_z=-p*E*sin(theta) N*m.
State `[theta,omega]`, 1-DOF velocity-independent mechanical capability. Rotor
energy I*omega²/2-pE*cos(theta), J; small-angle frequency sqrt(pE/I), rad/s,
is labelled approximate. p,I positive finite; E>=0. A separate positive dipole
length ell supplies ±charge marker geometry at ±ell/2*(cos theta,sin theta),
with q=p/ell; no physical marker geometry inferred in UI. Uniform E vector grid
can be 3×3 to limit recording cost. Default p=1e-6 C*m,E=1 V/m,I=1e-6 kg*m²,
ell=.1 m,theta0=.5 rad,omega0=0,dt=.01 s,1000 steps (10 s). Test torque sign,
energy derivative identity, small-angle finite-amplitude error and separate
nonlinear reference/refinement, not equality to the torsion oscillator.

### em.cyclotron — pure magnetic Lorentz motion

State `[x,y,vx,vy]`, SI m,m/s; B=(0,0,Bz), E=0, q signed nonzero C,m>0 kg.
a=(qBz/m)*(vy,-vx). Positive qBz rotates clockwise viewed from +z. Mechanical
capability 2 DOF, velocity_independent=false, so no Verlet/leapfrog admission.
Publish kinetic energy J, speed m/s, signed gyrofrequency qBz/m rad/s, positive
radius m*|v|/|qBz| m, exact position/velocity channels and supplied vectors.
Require |qBz| finite and nonzero for this experiment's finite gyro-observables;
use both charge/field signs in tests. Neglect radiation, collisions and relativity;
|v0|<=.01*c_light is the explicit nonrelativistic teaching domain. Do not claim
RK4 preserves speed/energy exactly. Default q=1e-6 C,m=1e-6 kg,Bz=1 T,
vx0=1,vy0=0 m/s,x0=y0=0,dt=.01 s,1000 steps (10 s). Test q(v cross B) dot v=0,
correct circle center/radius, signed phase and finite-time convergence.

### em.crossed-fields — E cross B drift

Same state/frame, E=(Ex,0,0),B=(0,0,Bz!=0):
a=(q/m)*(Ex+Bz*vy,-Bz*vx). Drift vd=(0,-Ex/Bz,0) m/s. Exact velocity is
vd+clockwise_rotation(qBz*t/m)*(v0-vd); exact position follows integration.
Publish drift_y, kinetic energy, electric potential energy -q*Ex*x and their
sum in J with the declared potential zero. Bound |vd|+|v0-vd|<=.01*c_light;
require q nonzero, m>0 and finite nonzero Bz. Mechanical capability has
velocity_independent=false. Default same as cyclotron plus Ex=.2 V/m,
dt=.01 s,1000 steps. Test drift solution for v0=vd has zero acceleration,
independent closed-form trochoid for general v0 and E work/kinetic derivative.
This experiment adds electric work and field drift, not a magnetic preset rename.

### em.rlc — driven series circuit

State `[charge,current]` in C,A; charge'=current,
current'=(V0*cos(Omega*t)-R*current-charge/C)/L. L>0 H,C>0 F,R>=0 Ohm,
V0>=0 V,Omega>=0 rad/s. Positive current charges the positive-reference capacitor;
passive R drop is R*current. Energy L*current²/2+charge²/(2C), J;
dE/dt=V(t)*current-R*current² W. Publish voltage-source, resistor/inductor/
capacitor voltages V, current A, charge C, electrical energy J, dissipation/source
power W. Forcing uses simulation t with stable authored initial phase=0.

For the minimum implementation return None for mechanical capability, retaining
RK4 and adaptive RK while avoiding an accidental mechanics interpretation of a
circuit. A future generalized-coordinate capability can admit charge/current
(q'=v) deliberately; do not infer it from state length. Default L=1 H,C=.25 F,R=.4
Ohm,V0=1 V,Omega=1 rad/s,q0=0 C,I0=0 A,dt=.01 s,1000 steps (10 s).
Independent sinusoidal fixture initializes exactly on the steady state using
complex Q=V0/(1/C-L*Omega²+i*R*Omega), q=Re(Q*exp(iOmega*t)),
I=Re(iOmega*Q*exp(iOmega*t)). Also test undriven under/critical/overdamped
branches and R=0 LC reference; do not divide by an overdamped/critical formula
without branch handling. Generic ODE solver accuracy remains tested, not promised.

## Dimensions and sources

Seven-base exponent order is L,M,T,I,Theta,N,J_luminous as core defines.
In addition to existing mechanics units, use these exact canonical expressions:

| Quantity | Unit | Dimension exponents |
| --- | --- | --- |
| Linear density | kg/m | [-1,1,0,0,0,0,0] |
| Acoustic pressure | Pa | [-1,1,-2,0,0,0,0] |
| Density | kg/m^3 | [-3,1,0,0,0,0,0] |
| Intensity/normal energy flux | W/m^2 | [0,1,-3,0,0,0,0] |
| Charge | C | [0,0,1,1,0,0,0] |
| Electric dipole moment | C*m | [1,0,1,1,0,0,0] |
| Electric potential | V | [2,1,-3,-1,0,0,0] |
| Electric field | V/m | [1,1,-3,-1,0,0,0] |
| Coulomb constant | N*m^2/C^2 | [3,1,-4,-2,0,0,0] |
| Magnetic induction | T | [0,1,-2,-1,0,0,0] |
| Inductance | H | [2,1,-2,-2,0,0,0] |
| Capacitance | F | [-2,-1,4,2,0,0,0] |
| Resistance | Ohm | [2,1,-3,-2,0,0,0] |

The 0.4 bounded SI parser already supports these atoms, products and integer
powers; source tests must verify each actual new metadata spelling/dimension.
Use source references per family, with equation labels and assumptions in source
and docs, not only a generic bibliography:

- OpenStax University Physics vol.1, sections 16.3 Wave Speed on a Stretched
  String, 16.4 Energy and Power of a Wave, 16.5 Interference of Waves, 16.6
  Standing Waves and Resonance; plus the centered method-of-lines eigenvalue
  derivation and physical-chain Fourier dispersion derivation written in docs.
- OpenStax University Physics vol.3, sections 1.2 Law of Reflection, 1.3
  Refraction, 1.4 Total Internal Reflection, 2.4 Thin Lenses, 3.3 Young's
  Double Slit Experiment, 4.1 Single-Slit Diffraction. Disclose the stated scalar,
  coherence, Fraunhofer and paraxial approximations explicitly.
- OpenStax University Physics vol.2, sections 5.3 Coulomb's Law, 5.7 Electric
  Dipoles, 7.3 Electric Potential and Potential Difference, 11.3 Motion of a
  Charged Particle in a Magnetic Field, 15.2 Simple AC Circuits, 15.3 RLC Series
  Circuits with AC. Use the standard acoustic identities p=rho*c*v_parallel
  and energy flux p*v to derive the exact symmetric-plane-wave x-flux above.
  Add a named acoustics text/reference for those identities (e.g. Kinsler et al.,
  Fundamentals of Acoustics, plane waves/intensity), with chapter/page verified
  by the science reviewer before freezing the final citations.

## Recording and execution budgets

No budget increases. Proposed dynamic horizons are at most 1000 accepted macro
steps, hence at most 1001 retained samples. Even the <=192-channel grid families
must measure actual observation allocation and text cost: target <=48 KiB/sample
and <=48 MiB retained, leaving margin under 64 MiB. Scalar arrays and short labels
should be considerably smaller; these are planning budgets, not executed results.
Tests run every complete default and one nontrivial edited project through worker,
save/reopen, retained samples and compact CSV; assert exact sample/channel counts,
finite values and run-wide JSON, not just nonempty output. At most 256 channels,
actual text <=16 KiB and compact CSV <=256 MiB remain hard errors. Static models
have exactly one sample and no pretend repeated time series.

Use actual parameter ranges to reject overflow/invalid domains at construction,
with finite-derivative/observation checks at boundaries. Solver stability and
accuracy tests are separate: CFL admission is not an error estimate. Display
preview may skip snapshots; retained recording must not silently downsample.
If proposed defaults fail memory/accuracy gates, root changes a documented dt/
horizon/field density with fresh convergence/reference evidence, never drops
samples or weakens assertions solely to obtain a pass.

## Acceptance sequence and report

1. Root accepts/revises shared hooks and exact IDs/observations; commit contract.
2. Isolated owners implement model families/docs/tests; targeted checks serialize.
   Reviewer checks independent equations, dimensions, physical ranges and exact
   references in parallel, then supplies separate fixtures/source audit.
3. Root integrates exports, static and step-bound lifecycle, project/catalogue,
   field/wave/ray view and full worker/CSV tests. Test malformed masks/grids,
   duplicate channels, units, zero color range, focal/TIR and singular limits.
4. Execute fmt, targeted family tests, all workspace tests and Clippy; independent
   review reconciles exact final blobs. Native each experiment: editable values,
   notes/limits, correct view with units, plot/probe, save/reopen and CSV. Check
   static edit recalculation, numerical step rejection and responsive bounded
   field controls, narrow/wide layouts. Record actual screenshots/parsed exports.
5. Update STATE/tasks/inventory/reports/NIGHTLY_REPORT only for executed evidence;
   version/changelog, optimized tests/build/native binary, immutable tag/prerelease,
   binary+archive hashes, remote download verification. Then proceed to 0.6.

Proposal validation performed: read task registry and all twelve inventory
entries; inspected existing core model/observation/solver/dimension interfaces,
current runtime stepping/transaction/recording limits, SI parser and catalogue/
scientific view. No Cargo or production edits occurred. Equations/defaults above
are proposed implementation targets and await independent scientific review;
this proposal itself establishes no accepted experiment or passing test.

## Integration-owner decision — approved with corrections, 2026-12-11

Agent00 approves the two additive core hooks and bounded scalar-observation
representation after the independent v05-contract-review.md. This section
supersedes the proposal's pending language and conflicting details above.
Dependent production work may start in isolated owned paths after 0.4 is frozen.

- Every public numerical stepping path rejects Static before any derivative
  evaluation. Runtime static candidates bypass numerical method compatibility
  and stepper creation, require empty state metadata/state, validate dormant
  SolverConfig at dimension zero, and retain one simulated t0 observation.
  Runtime/UI clearly distinguish static evaluation from differential evolution.
- Wave amplitudes P1/P2 are nonnegative. Chain initial data are the traveling
  Fourier superposition q_j=sum A_k*cos(2*pi*n_k*j/32),
  v_j=sum A_k*omega_k*sin(2*pi*n_k*j/32); each component travels in the positive
  j direction, with the declared signed discrete wave number and group speed.
- Use conservative common maximum steps .4*dx/c and .4*sqrt(m/K). Document
  method-specific stability arguments and adaptive error control separately;
  the cap is admission, not a global accuracy/conservation guarantee.
- Check authored dt against the cap at candidate admission. Public stepping
  allows only timestamp-roundoff excess: 16*f64::EPSILON*max(abs(t),h,limit),
  capped at 1e-8*limit. If excess is larger, reject; never silently reduce dt.
  Validate finite positive limit/h and test repeated integer-grid differences
  at a cap, beyond-cap failure, and failure preservation. The explicit 1e-8 cap
  prevents large-time cancellation from permitting materially oversized steps.
- Use the independently verified Staelin, Electromagnetics and Applications,
  section 13.1 Acoustic Waves (LibreTexts), equations 13.1.22–23/13.1.27 for
  acoustic velocity/pressure/mean flux, alongside sources listed above. Cite
  exact consulted sources in implementation docs; no invented edition/page.

Root owns all shared hooks, exports, solver/runtime/project/catalogue/UI changes.
Wave and optics/EM owners implement only scoped model modules/docs/tests/reports.
Independent science review remains mandatory before integration acceptance.
