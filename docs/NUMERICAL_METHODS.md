# Numerical methods policy

## First ODE slice

Use classical explicit RK4 with fixed step for the first smooth, non-stiff pendulum experiment. This choice is instructional and easy to compare against analytical solutions; it is not an adaptive, symplectic, stiff, event-aware, or universal solver. Calculate time from `t0 + step_index * dt`. Reject non-positive/non-finite step size, invalid state, invalid derivative and non-finite output.

The first pendulum is `dtheta/dt = omega`, `domega/dt = -(g/L) sin(theta)`. Energy diagnostic is `E = 0.5*m*L^2*omega^2 + m*g*L*(1-cos(theta))`. Its small-angle analytical period `2π√(L/g)` is an approximation; finite-amplitude reference uses the elliptic-integral expression documented with the experiment.

## Method families

- General smooth non-stiff ODE: RK methods; adaptive control requires explicit scaled error tolerances and rejected-step diagnostics.
- Conservative separable Hamiltonian system: consider velocity/Störmer-Verlet only when `H(q,p)=T(p)+V(q)` and method assumptions hold. It does not exactly preserve original energy at every step.
- Stiff ODE/DAE: separate solver research/spike; do not claim suitability of explicit RK4.
- PDE: separate spatial discretization, boundary-condition schema, stability/CFL analysis, and mesh refinement.
- Contact/impulse systems: separate contact engine adapter; Rapier is a real-time rigid-body/contact library, not a scientific general ODE method.
- Stochastic processes: explicit RNG, seed, distribution and coupling across refinements; weak/strong convergence are distinct claims.

## Implemented mechanical capability and methods (0.2)

`OdeModel::mechanical_system()` is an explicit, optional declaration. It gives
the number of degrees of freedom and whether acceleration is independent of
velocity. Its full state must be ordered `[q0, ..., q(n-1), v0, ..., v(n-1)]`,
with `q'=v`; every component retains its declared canonical SI unit. A method
never guesses this layout from an even number of state components. The default
capability is absent, preserving existing general ODE implementations. A false
declaration is a model defect; declaring a capability is not scientific review.
The mechanical methods also check that each velocity's SI dimension equals
its paired coordinate's dimension divided by time before taking a step.

| Method | Update and requirement | Accuracy and limitations |
| --- | --- | --- |
| `SemiImplicitEuler` | `v1=v0+h*a(t0,q0,v0)`, `q1=q0+h*v1`; declared mechanical system | First order; permits velocity-dependent forces but makes no symplectic claim for damping or arbitrary forces |
| `VelocityVerlet` | Kick `vhalf=v0+h*a(t0,q0)/2`, drift `q1=q0+h*vhalf`, kick `v1=vhalf+h*a(t1,q1)/2` | Second order for smooth velocity-independent acceleration; no collision/event handling |
| `Leapfrog` | Drift `qhalf=q0+h*v0/2`, kick `v1=v0+h*a(t0+h/2,qhalf)`, drift `q1=qhalf+h*v1/2` | Second-order synchronized DKD variant; state stores full-time q/v and needs no hidden staggered velocity |

Verlet and leapfrog reject a model declaring velocity-dependent acceleration.
Thus standard double-pendulum angle coordinates, viscous damping, and Lorentz
magnetic acceleration cannot silently use these algorithms. Time-dependent
forces use the documented stage times; general time dependence does not imply
energy conservation. Symplecticity statements require the additional
conservative separable Hamiltonian assumptions, which this capability alone
does not establish. Neither method exactly conserves the original energy.

## Adaptive Dormand–Prince 5(4)

`AdaptiveRk45` implements the seven-stage embedded Dormand–Prince 5(4) tableau
([Dormand and Prince, 1980](https://doi.org/10.1016/0771-050X(80)90013-3)). The
fifth-order candidate is accepted when the infinity norm of
`e_i / (atol_i + rtol*max(abs(y_i),abs(ynew_i)))` is at most one. The local
controller scales the next trial by `clamp(0.9*error^(-1/5), 0.1, 5)` (factor
five for zero estimated error). No FSAL reuse, dense interpolation, event
localization, stiffness detection, or global-error bound is supplied.

One `advance(t, y, dt)` covers the requested output interval ending at the
representable `t+dt`, using accepted internal substeps and a clipped final
substep. It returns the integrated endpoint, not an interpolated value.
Consequently a runtime can keep uniform output sampling computed from its
integer output index, even though internal solver times are adaptive. Rejected
trials never publish partial caller state. Internal rounding of time still
exists; unrepresentable/nonfinite times are rejected rather than reported as
progress.

`AdaptiveConfig` supplies dimensionless `rtol`, scalar SI `atol`, optional
`component_atol` in state metadata order, positive `min_step_s`, and bounded
trial/rejection counts. Defaults are rtol `1e-7`, atol `1e-9` per component,
minimum internal step `1e-12 s`, 10,000 trials and 100 rejections per output
interval. These defaults are convenience settings, not universal scientific
accuracy guarantees. Mixed angular/translational/thermal state scales should
use component tolerances in their own canonical units. A final remainder or an
entire requested interval may be shorter than the configured minimum step;
if such a trial fails tolerance, it errors rather than accepting excess error.

`advance_with_diagnostics` returns accepted/rejected internal counts and the
largest normalized error among accepted substeps. Derivative evaluations equal
seven times the number of trials. `StepDiagnostics::estimated_local_error` is
this **dimensionless normalized** maximum for RK45; it is not a raw absolute
error combining incompatible physical dimensions. Fixed methods return None.
Trial/rejection budget exhaustion, inability to meet tolerance at minimum step,
nonfinite arithmetic, and model-domain errors are explicit failures. The solver
does not claim safe handling of discontinuities or stiff problems.

### Targeted verification

The method test suite compares fixed-endpoint harmonic solutions under step
refinement (first order for semi-implicit Euler; second order for Verlet/DKD),
checks constant and time-dependent acceleration against polynomials, and checks
bounded, nonzero oscillator energy error for the documented `h=0.1`, `t<=1000 s`
case. Adaptive tests compare exponential solutions and tighter tolerances,
verify accepted/rejected/evaluation counts and exact interval semantics, and
exercise invalid configuration, capability rejection, nonfinite values,
minimum-step failure and budgets. These are implementation-authored tests;
independent scientific review remains an integration gate.

## Verification gates

For each observable, define the acceptable error from use-case requirements and the contributing error budget. Do not invent a universal tolerance. Verify equations and units independently; compare against analytical/reference cases; demonstrate convergence by refining relevant discretization variables where applicable; test invariants only under documented assumptions. If no defensible error budget/reference exists, mark `NOT ASSESSED`, not `PASS`.

Chaotic trajectory validation uses finite horizon, convergence and/or statistics; long-horizon pointwise equality is not required. Record solver, model, step/tolerances, random seed/RNG, output sampling, build version and platform assumptions with results.

References: [SciPy `solve_ivp` method/tolerance concepts](https://docs.scipy.org/doc/scipy/reference/generated/scipy.integrate.solve_ivp.html), [Hairer geometric integration notes](https://www.unige.ch/~hairer/poly_geoint/week2.pdf), [NASA-STD-7009B](https://standards.nasa.gov/standard/nasa/nasa-std-7009), [NASA grid convergence](https://www.grc.nasa.gov/www/wind/valid/tutorial/spatconv.html), [Rust f64 guarantees](https://doc.rust-lang.org/std/primitive.f64.html).
