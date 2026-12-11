# Independent milestone 0.5 contract review

Owner `/root/v04_freeze_review`, 2026-12-11, independent from proposal/model
implementation. Owned path: this report only. Reviewed
`.planning/contracts/waves-optics-em-proposal.md` at SHA-256
`a8e9bba04de8f332f29de9d1328010d7388a9f30df13c91cbabc9212fa92e002`,
core model/solver contracts, runtime lifecycle and public integrator paths.
No production edits, Cargo execution or experiment acceptance occurred.

## Decision for integration owner

The twelve proposed experiments have consistent core equations, SI dimensions,
frame/sign choices and useful separate reference targets. The narrow
method-of-lines and static capabilities fit current crate ownership without new
persistence schema or cyclic dependencies. **Resolve R1 and R2 below before
approving dependent implementation.** R3–R5 are explicit numerical/reference
choices and acceptance requirements; they do not require a larger architecture.
Root retains the decision and must commit its accepted contract before dependent
work. This proposal/review contributes zero accepted experiment inventory entries.

## Required contract clarifications

**R1 — static capability must apply at every stepping boundary.** The proposal
requires Runtime Start/Step rejection but does not explicitly require public
`Stepper` rejection. Existing RK4 accepts an empty state and can call a static
model's empty derivative, so runtime checks alone do not enforce the stated
absence of meaningless integration. Require every public method, including
`AdaptiveRk45::advance_with_diagnostics`, to reject `EvolutionKind::Static`
before derivative work. Static implementations should return a clear error if
`derivative` is called directly. Require static metadata state and initial state
to be empty and reject contradictory mechanical capability.

Static candidate construction must bypass numerical method applicability and
stepper construction; current `new_with_solver` calls `make_stepper` first and
current `solver_is_supported` returns true for RK4/adaptive independent of model
kind. The accepted contract should say `solver_is_supported` is false for all
methods on Static while candidate construction still succeeds without a stepper.
An `Option<Box<dyn Stepper>>` is a routine private representation; no new public
session abstraction is needed. Preserve documented dormant SolverConfig fields
and validate their finite/range/size requirements. The simplest current-schema
policy keeps `SolverConfig::validate(0)` for static state, accepting None or an
empty per-component vector and rejecting nonempty component tolerances; document
this rather than silently dropping values. Project validation already receives
empty state metadata and can enforce that policy without constructing a model.

Acceptance: initial/static reset/parameter/configuration yields exactly one t0
sample, no solver derivative work, static run metadata uses static-evaluation v1,
all direct steppers reject and failed candidate updates preserve the old session.
The existing `update_parameters` path also needs candidate max-step/evolution
checks, since it does not delegate to `new_with_solver`.

**R2 — physical amplitude/intensity domains must be explicit.** The acoustic
smallness criterion `P1+P2 <= .01*rho*c²` only bounds perturbation size when both
P1 and P2 are nonnegative amplitudes. Require `P1,P2 >= 0`, finite, and retain
this sum bound; alternatively use the sum of absolute values if signed amplitude
parameters are deliberate. Signed values otherwise can cancel in the admission
check while producing arbitrarily large pressure. Require optical `I0 >= 0`
explicitly, as a finite nonnegative specified on-axis intensity. Source/index/
length/impedance parameter bounds remain strictly positive where their formulas
divide by those quantities. Test negative amplitude/intensity rejection and zero
source/intensity as valid finite constant-map cases.

## Numerical/reference choices to record

**R3 — max-step stability scope.** The proposed .9 dx/c and .9 sqrt(m/K)
limits imply h*omega_max < 1.8 (<=1.8 for the even periodic chain's Nyquist mode).
This is safely inside RK4 and the stated mechanical oscillator intervals.
It is **not** a universal stability interval for the fifth-order Dormand–Prince
step. Independent exact-rational expansion of the existing DP5 tableau yields
`R(z)=1+z+z²/2+z³/6+z⁴/24+z⁵/120+z⁶/600`;
`|R(1.8 i)|=1.0140993949352113 > 1`, while
`|R(.8 i)|=.9999759779071872`. Typical strict error control reduces adaptive
steps, but the shared bound alone does not establish adaptive imaginary-axis
stability. Either retain .9 with stability claims explicitly limited to
RK4/mechanical methods and test adaptive behavior independently, or choose a
common conservative .4 dx/c / .4 sqrt(m/K) bound if a shared DP5 stability margin
is intended. Root should choose deliberately; neither value establishes accuracy.

The conservative adaptive macro-output restriction is architecturally acceptable
when disclosed as an admission policy, not as a claim that output spacing is
intrinsically a PDE CFL condition. Bound checks must happen before derivative
work in every direct public entry and transactionally during all model/dt/solver
updates. Invalid hook values reject. A strict comparison of represented
`next_time-start_time` can fail authored dt exactly at the bound: for .9/32,
tick10 represents h=.02812500000000001 versus bound=.028125. Record a floating-
point comparison policy or explicit authored margin and test a full run near the
bound, not only a construction at t0. No silent user-dt reduction.

**R4 — lattice initial state/reference is underspecified.** The spatial mode
indexes/amplitudes are given but the exact initial q_j,v_j and fixed phases are
not. Specify them before independent fixtures. For a traveling-wave demonstration,
one suitable choice is `q_j=sum A_n*cos(2*pi*n*j/32)` and
`v_j=sum A_n*omega_n*sin(2*pi*n*j/32)`, corresponding to
`q_j(t)=sum A_n*cos(2*pi*n*j/32-omega_n*t)`. Zero initial velocity instead creates
a standing-mode superposition and is also mathematically valid, but should not
be described as a transported packet. The given neighboring-slope envelope bound
is valid for either declared choice. Report analytic per-mode group speeds as
derivatives of the lattice dispersion; two widely separated modes do not make
their envelope speed equal to each per-mode derivative.

**R5 — verified acoustic citation available.** Rather than freezing an unverified
Kinsler edition/page, use David H. Staelin, *Electromagnetics and Applications*,
section 13.1, “Acoustic Waves”:
https://phys.libretexts.org/Bookshelves/Electricity_and_Magnetism/Electromagnetics_and_Applications_(Staelin)/13%3A_Acoustics/13.01%3A_Acoustic_Waves .
Reviewer retrieved HTTP 200 and verified equations **13.1.22–23** for plane-wave
particle velocity/impedance `rho*c`, equation **13.1.27** for mean intensity and
the accompanying explicit instantaneous-intensity `p(t)*u(t)` statement.
Section/equation identifiers are sufficient for this public electronic text;
no unsupported print-page claim is necessary. OpenStax University Physics vol.1
section 17.3, “Sound Intensity”, was also retrieved successfully and supports
`I=P_peak²/(2*rho*c)`.

## Equation and unit audit

- Fixed-end string: the centered Dirichlet eigenvector is sin(n*pi*j/32),
  eigenfrequency `2c/dx*sin(n*pi/64)`. Lumped semidiscrete energy is
  `mu*dx*sum(v_i²)/2 + T*sum((y_(i+1)-y_i)²)/(2dx)` in J,
  including the two fixed-end links. Distinguish this discrete energy from a
  continuum quadrature and exact conservation from numerical error.
- Periodic chain: omega_n=2sqrt(K/m)*sin(pi*n/32), positive for n=1..15;
  group derivative `a*sqrt(K/m)*cos(pi*n/32)` is m/s. Sum 32 springs once each
  in the periodic energy. This physical lattice differs from continuum
  discretization and requires no continuum-convergence claim at fixed a.
- Acoustic interference: with both x direction cosines equal cos(alpha),
  `u_x=cos(alpha)*(p1+p2)/(rho*c)`. Averaging p*u_x produces exactly the
  proposed cross term and phase sign. Unequal amplitudes also give mean
  transverse flux `sin(alpha)*(P1²-P2²)/(2rho*c)`; the proposed x-component
  scalar must retain that label and must not be renamed total flux magnitude.
- Diffraction: single-slit sinc² and normalized finite-double-slit envelope
  are dimensionless multipliers of nonnegative W/m² I0. The coherence factor
  normalization preserves the declared on-axis I0. Far-field and scalar-aperture
  bounds are disclosed admission assumptions, not certified error estimates.
  Stable central sinc evaluation and nonnegative intensity are required.
- Rays/lens: proposed Snell geometry and signed thin-lens equation are correct.
  Tangential critical transmission, TIR invalid flag and a true u=f image at
  infinity must remain distinct. Virtual back-projection geometry is labelled;
  missing finite image channels at exact focus are acceptable in a static
  generation, with no false large-number sentinel. Small-angle bounds must
  include supplied ray slopes, not just object h/u.
- Coulomb: the proposed field/potential formulas and V/m dimensions are correct.
  Nonzero charge exclusion cells mask with a validity channel; a masked finite
  zero is not a measured zero. A zero charge term must not evaluate 0/0 at its
  nominal location. Probe singularities reject the candidate transactionally.
- Dipole: for theta measured counterclockwise from +E, torque is -pE sin(theta),
  potential -pE cos(theta). C*m times V/m is J; length describes charge markers,
  not an approximation of two interacting point charges in the uniform field.
- Lorentz: positive qBz gives clockwise rotation and center/radius signs as
  proposed; E cross B drift is -Ex/Bz in y independent of charge sign. Include
  both signs in references. Semi-implicit Euler's old-velocity magnetic kick
  has speed growth for every nonzero h; it is a convergent first-order option
  only over a specified finite horizon, not an energy/stability-preserving
  magnetic method. No blanket invariant claim should follow from capability.
- RLC: the state derivative, energy/work identity and complex steady-state
  charge amplitude have correct signs and SI dimensions. The sinusoidal fixture
  must be nonresonant; at R=0 and Omega²=1/(LC), the stated steady-state phasor
  denominator vanishes and no bounded sinusoidal steady state exists. Test that
  case with a separate transient/resonant solution if admitted, or select a
  finite nonresonant fixture. This does not require rejecting a physically valid
  resonantly driven initial-value problem.

## Independently evaluated reference arithmetic

Standard-library arithmetic only, with no production physics helper imports:

- Acoustic rho=1.2,c=343,omega=2*pi*100,alpha=.3,P1=1.2,P2=.7,delta=.8,
  x=.4,y=-.6: midpoint quadrature of p*u_x over 20,000 phase points gives
  .002475485950556563 W/m²; analytic expression .0024754859505565605;
  absolute difference 2.6020852139652106e-18 W/m².
- String L=c=1, first mode: 16/32/64 intervals give frequencies
  3.1365484905459393 / 3.140331156954753 / 3.141277250932773 rad/s.
  Errors to pi refine by 3.9985544976845833 and 3.999638579326308.
- RLC L=1,C=.25,R=.4,V0=1,Omega=1,t=.37: separate phasor gives
  charge .32113845083014064 C and current -.07772001721096858 A;
  the independently substituted ODE residual is zero at f64 precision.

These checks substantiate reference choices only. Exact production source,
malformed-input/lifecycle behavior, numerical convergence, real memory budgets,
plots/views/files/exports and native interactions still require implementation
and separate final acceptance.

## Integration-owner decisions received during review

Root chose to require direct static-step rejection and bypass numeric method
admission for static runtime, retaining SolverConfig validation at dimension zero;
nonnegative acoustic amplitudes; traveling chain Fourier initial data; and a
common .4 spatial/lattice step bound. These choices resolve R1/R2 and the main
R3/R4 decisions when copied into the accepted contract. The verified Staelin
section/equation citation is available for the final text.

Root initially proposed a 16-ulp allowance relative to the bound. Additional
independent arithmetic shows this is insufficient for cancellation in the current
integer-timestamp difference: bound=.4/32=.0125, tick40 gives
h=.012500000000000067, 38 ulps(bound) above the limit; among the first5000 ticks
excess reaches1638 ulps at tick1281. Timestamp-aware rounding allowance with a
small cap relative to the admitted bound, or a deliberate authored margin, needs
to be part of the final policy. Root was notified before shared implementation.
This is a boundary implementation requirement, not a different physical CFL law.
